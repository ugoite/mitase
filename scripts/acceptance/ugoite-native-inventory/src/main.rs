use anyhow::{Context, Result, bail};
use mitase_inventory::{
    ArtifactUnit, ExternalInventoryScope, ExternalTestInventory, InventoryContext,
    InventoryRegistry, InventoryScopeStatus, NativeTestIdentity,
};
use mitase_project_model::InventoryProfile;
use mitase_spec_model::RepoPath;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const PACKAGE: &str = "ugoite-core";
const PROFILE: &str = "native-acceptance";
const NEXTTEST_DECLARATION_COUNT: usize = 55;

fn main() -> Result<()> {
    let args = Arguments::parse()?;
    let root = args
        .workspace
        .canonicalize()
        .context("canonicalize Ugoite workspace")?;
    let units = discover_rust_tests(&root)?;

    if let Some(output) = args.output {
        write_json(&output, &static_index(&units))?;
    } else if args.inventory.is_none() {
        println!("{}", serde_json::to_string_pretty(&static_index(&units))?);
    }

    if let Some(path) = args.inventory {
        verify_inventory(&root, &path, &units)?;
    }
    Ok(())
}

struct Arguments {
    workspace: PathBuf,
    output: Option<PathBuf>,
    inventory: Option<PathBuf>,
}

impl Arguments {
    fn parse() -> Result<Self> {
        let mut args = env::args_os().skip(1);
        let mut workspace = None;
        let mut output = None;
        let mut inventory = None;
        while let Some(option) = args.next() {
            let value = args
                .next()
                .with_context(|| format!("{option:?} needs a path argument"))?;
            match option.to_str() {
                Some("--workspace") => workspace = Some(PathBuf::from(value)),
                Some("--output") => output = Some(PathBuf::from(value)),
                Some("--inventory") => inventory = Some(PathBuf::from(value)),
                _ => bail!("unknown option {option:?}"),
            }
        }
        Ok(Self {
            workspace: workspace.context("--workspace is required")?,
            output,
            inventory,
        })
    }
}

fn discover_rust_tests(root: &Path) -> Result<Vec<ArtifactUnit>> {
    let output = Command::new("cargo")
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .current_dir(root)
        .output()
        .context("read Cargo target metadata without building or running tests")?;
    if !output.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).context("parse Cargo metadata")?;
    let package = metadata["packages"]
        .as_array()
        .context("Cargo metadata omitted packages")?
        .iter()
        .find(|package| package["name"].as_str() == Some(PACKAGE))
        .with_context(|| format!("Cargo package {PACKAGE} was not found"))?;
    let manifest = PathBuf::from(
        package["manifest_path"]
            .as_str()
            .context("Cargo package omitted manifest_path")?,
    );
    let manifest = RepoPath::from_path(
        manifest
            .strip_prefix(root)
            .context("Cargo package manifest is outside the Ugoite workspace")?,
    )
    .map_err(|error| anyhow::anyhow!("invalid Cargo manifest path: {error}"))?;

    let mut roots = Vec::new();
    let mut target_names = BTreeSet::new();
    for target in package["targets"]
        .as_array()
        .context("Cargo package omitted targets")?
    {
        if target["test"].as_bool() != Some(true) {
            continue;
        }
        let name = target["name"]
            .as_str()
            .context("Cargo target omitted name")?;
        let source = PathBuf::from(
            target["src_path"]
                .as_str()
                .context("Cargo target omitted src_path")?,
        );
        let relative = source
            .strip_prefix(root)
            .context("Cargo target source is outside the Ugoite workspace")?;
        roots.push(RepoPath::from_path(relative).map_err(|error| {
            anyhow::anyhow!("invalid Cargo target source path: {error}")
        })?);
        target_names.insert(name.to_owned());
    }
    if roots.is_empty() {
        bail!("Cargo package {PACKAGE} has no test-enabled targets");
    }

    let mut rust_settings = serde_yaml::Mapping::new();
    rust_settings.insert(
        serde_yaml::Value::String("mode".into()),
        serde_yaml::Value::String("test".into()),
    );
    rust_settings.insert(
        serde_yaml::Value::String("roots".into()),
        serde_yaml::Value::Sequence(
            roots
                .into_iter()
                .map(|root| serde_yaml::Value::String(root.to_string_lossy().into_owned()))
                .collect(),
        ),
    );
    let profile = InventoryProfile {
        id: PROFILE.into(),
        providers: BTreeMap::from([(
            "rust".into(),
            serde_yaml::Value::Mapping(rust_settings),
        )]),
    };
    let context = InventoryContext {
        workspace_root: root.to_path_buf(),
        profile: PROFILE.into(),
        settings: serde_yaml::Value::Null,
        excludes: Vec::new(),
        overlays: BTreeMap::new(),
    };
    let mut units = InventoryRegistry::discover(&context, &profile)?
        .units
        .into_iter()
        .filter(|unit| {
            unit.native_test.as_ref().is_some_and(|test| {
                test.provider == "rust"
                    && test.harness.as_deref().is_some_and(|harness| {
                        target_names.iter().any(|target| {
                            harness == format!("{}::{target}", manifest.to_string_lossy())
                        })
                    })
            })
        })
        .collect::<Vec<_>>();
    units.sort_by(|left, right| {
        (&left.path, &left.identity).cmp(&(&right.path, &right.identity))
    });
    if units.len() != NEXTTEST_DECLARATION_COUNT {
        bail!(
            "Mitase Rust inventory found {} native tests in {PACKAGE}, expected {NEXTTEST_DECLARATION_COUNT} from the pinned Nextest listing",
            units.len()
        );
    }
    Ok(units)
}

fn static_index(units: &[ArtifactUnit]) -> Value {
    Value::Array(units.iter().filter_map(static_record).collect())
}

fn static_record(unit: &ArtifactUnit) -> Option<Value> {
    let test: &NativeTestIdentity = unit.native_test.as_ref()?;
    Some(json!({
        "path": unit.path.to_string_lossy(),
        "identity": test,
        "start_line": unit.span.line_start,
        "end_line": unit.span.line_end,
        "reachability": unit.reachability,
    }))
}

fn verify_inventory(root: &Path, inventory_path: &Path, rust_units: &[ArtifactUnit]) -> Result<()> {
    let bytes = fs::read(inventory_path).context("read normalized external inventory")?;
    let inventory = ExternalTestInventory::parse(&bytes)
        .context("parse normalized external inventory with Mitase's contract")?;
    let revision = git_revision(root)?;
    let snapshot = inventory
        .snapshots
        .iter()
        .find(|snapshot| snapshot.profile == PROFILE && snapshot.revision == revision)
        .context("inventory lacks the pinned native-acceptance snapshot")?;
    let admitted_sources = snapshot
        .collections
        .iter()
        .flat_map(|collection| collection.source_files.iter().map(|file| file.path.clone()))
        .collect::<BTreeSet<_>>();
    let scopes = snapshot
        .collections
        .iter()
        .map(|collection| ExternalInventoryScope {
            provider: collection.provider.clone(),
            scope: collection.scope.clone(),
            root: collection.root.clone(),
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let resolved = inventory
        .resolve(root, PROFILE, Some(&revision), &admitted_sources, &scopes, |_| false)
        .context("resolve normalized evidence against the pinned repository bytes")?;
    let expected_count = snapshot
        .collections
        .iter()
        .map(|collection| collection.tests.len())
        .sum::<usize>();
    if resolved.units.len() != expected_count {
        bail!(
            "resolved {} inventory units, expected {expected_count}",
            resolved.units.len()
        );
    }

    if resolved.scopes.iter().any(|scope| {
        matches!(
            scope.status,
            InventoryScopeStatus::Missing
                | InventoryScopeStatus::Partial
                | InventoryScopeStatus::Unknown
        )
    }) {
        bail!("a native collection scope resolved as missing, partial, or unknown");
    }
    let selected_only = resolved
        .scopes
        .iter()
        .filter(|scope| scope.status == InventoryScopeStatus::SelectedOnly)
        .collect::<Vec<_>>();
    if selected_only.len() != 1
        || selected_only[0].provider != "deno"
        || selected_only[0].scope.to_string_lossy() != "deno.json"
        || selected_only[0]
            .root
            .as_ref()
            .map(RepoPath::to_string_lossy)
            .as_deref()
            != Some("tools")
        || resolved
            .scopes
            .iter()
            .filter(|scope| scope.status == InventoryScopeStatus::Complete)
            .count()
            != 3
    {
        bail!("only the selected Deno tools collection may be SelectedOnly");
    }
    println!(
        "resolved {} external declarations across {} runner scopes (three Complete, Deno tools SelectedOnly); {} Rust declarations remain owned by Mitase's native Rust Inventory at {}",
        resolved.units.len(),
        resolved.scopes.len(),
        rust_units.len(),
        revision
    );
    Ok(())
}

fn git_revision(root: &Path) -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .context("read pinned Ugoite revision")?;
    if !output.status.success() {
        bail!("git rev-parse failed in the Ugoite checkout");
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    fs::write(path, bytes).with_context(|| format!("write Rust inventory index to {}", path.display()))
}
