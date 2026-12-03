use super::{
    ArtifactExposure, ArtifactReachability, ArtifactUnit, ArtifactUnitKind, NativeTestIdentity,
    SourceSpan, disambiguate_duplicate_native_tests,
};
use anyhow::{Context, Result, bail};
use mitase_spec_model::{ExactSelector, RepoPath};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub const INVENTORY_SNAPSHOT_SCHEMA: &str = "mitase/test-inventory/v2";
pub const MAX_EXTERNAL_TEST_INVENTORY_BYTES: usize = 32 * 1024 * 1024;

const MAX_TESTS: usize = 500_000;

/// A bounded, read-only snapshot supplied by a repository's existing runner
/// or CI. It contains declarations and selection facts, never test results or
/// authored specification relations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalTestInventory {
    pub schema: String,
    pub snapshots: Vec<InventorySnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventorySnapshot {
    /// The immutable repository revision from which the runner collected the
    /// inventory. Current files are also hashed before records are accepted.
    pub revision: String,
    pub profile: String,
    pub fingerprint: String,
    pub collections: Vec<ExternalTestCollection>,
    #[serde(default)]
    pub checkers: Vec<ExternalCheckerCollection>,
}

/// Exact CI check registrations whose implementation entrypoint was resolved
/// by an external repository tool. Mitase validates identities and snapshot
/// hashes; it never runs the task or checker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalCheckerCollection {
    pub provider: String,
    pub provider_version: String,
    pub inputs: Vec<InventoryFileDigest>,
    pub checkers: Vec<ExternalCheckerRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalCheckerRecord {
    pub manifest: RepoPath,
    /// Exact task/check name, for example `check:wasm:composition-parity`.
    pub name: String,
    pub entrypoint: ExternalCheckerEntrypoint,
    pub location: InventoryTestLocation,
    pub applicability: InventoryTestApplicability,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalCheckerEntrypoint {
    pub adapter: String,
    pub path: RepoPath,
    pub selector: ExactSelector,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalTestCollection {
    pub provider: String,
    pub provider_version: String,
    /// Runner configuration whose discovery this collection describes.
    pub scope: RepoPath,
    /// `None` means the repository root.
    pub root: Option<RepoPath>,
    /// Whether the records describe every runner project or a selected subset.
    pub selection: InventorySelection,
    /// `complete` means every source file admitted by this provider under
    /// `root` is represented in `source_files` and the runner listing is
    /// complete for the recorded selection. Partial collections never make
    /// an active proof owner.
    pub completeness: InventoryCompleteness,
    pub source_files: Vec<InventoryFileDigest>,
    pub inputs: Vec<InventoryFileDigest>,
    pub tests: Vec<ExternalTestRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InventoryCompleteness {
    Complete,
    Partial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InventorySelection {
    Full,
    Selected,
}

/// A configured dynamic runner scope discovered from repository files.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExternalInventoryScope {
    pub provider: String,
    pub scope: RepoPath,
    pub root: Option<RepoPath>,
}

/// Derived state for one configured runner scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InventoryScopeStatus {
    Complete,
    SelectedOnly,
    Partial,
    Missing,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryScopeAssessment {
    pub provider: String,
    pub scope: RepoPath,
    pub root: Option<RepoPath>,
    pub status: InventoryScopeStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryFileDigest {
    pub path: RepoPath,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalTestRecord {
    pub path: RepoPath,
    pub name: String,
    #[serde(default)]
    pub suite: Vec<String>,
    #[serde(default)]
    pub project: Option<RepoPath>,
    #[serde(default)]
    pub harness: Option<String>,
    pub location: InventoryTestLocation,
    pub applicability: InventoryTestApplicability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InventoryTestApplicability {
    Active,
    Inactive,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryTestLocation {
    pub start_line: usize,
    pub end_line: usize,
}

impl ExternalTestInventory {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_EXTERNAL_TEST_INVENTORY_BYTES {
            bail!("external test inventory exceeds {MAX_EXTERNAL_TEST_INVENTORY_BYTES} bytes");
        }
        let value: serde_json::Value =
            serde_json::from_slice(bytes).context("parse external test inventory")?;
        if value.get("schema").and_then(serde_json::Value::as_str)
            != Some(INVENTORY_SNAPSHOT_SCHEMA)
        {
            bail!("external test inventory schema must be {INVENTORY_SNAPSHOT_SCHEMA}");
        }
        let inventory: Self =
            serde_json::from_value(value).context("parse external test inventory")?;
        inventory.validate()?;
        Ok(inventory)
    }

    fn validate(&self) -> Result<()> {
        if self.schema != INVENTORY_SNAPSHOT_SCHEMA {
            bail!("external test inventory schema must be {INVENTORY_SNAPSHOT_SCHEMA}");
        }
        if self.snapshots.is_empty() {
            bail!("external test inventory has no snapshots");
        }
        for snapshot in &self.snapshots {
            validate_revision(&snapshot.revision)?;
            let files = snapshot_input_map(snapshot)?;
            let files = files
                .into_iter()
                .map(|(path, sha256)| InventoryFileDigest { path, sha256 })
                .collect::<Vec<_>>();
            if inventory_snapshot_fingerprint(&files)? != snapshot.fingerprint {
                bail!("external test inventory snapshot fingerprint does not match its inputs");
            }
            if snapshot.profile.trim().is_empty() {
                bail!("external test inventory profile must not be empty");
            }
            let test_count = snapshot
                .collections
                .iter()
                .map(|collection| collection.tests.len())
                .sum::<usize>();
            if test_count > MAX_TESTS {
                bail!("external test inventory exceeds {MAX_TESTS} test declarations");
            }
            for collection in &snapshot.collections {
                validate_collection(collection)?;
            }
            for collection in &snapshot.checkers {
                validate_checker_collection(collection)?;
            }
        }
        Ok(())
    }

    /// Select and verify one snapshot. `source_files` is the set already
    /// admitted by the configured inventory providers for this repository
    /// snapshot. File digests bind runner facts to the checked-out contents;
    /// a complete collection trusts the external provider's declaration that
    /// it listed every applicable test from the declared test source files.
    pub fn resolve(
        &self,
        root: &Path,
        profile: &str,
        expected_revision: Option<&str>,
        source_files: &BTreeSet<RepoPath>,
        required_scopes: &[ExternalInventoryScope],
        is_excluded: impl Fn(&RepoPath) -> bool,
    ) -> Result<ResolvedExternalInventory> {
        self.validate()?;
        let mut matching = Vec::new();
        let mut matching_profile = false;
        for snapshot in &self.snapshots {
            if snapshot.profile != profile {
                continue;
            }
            matching_profile = true;
            if expected_revision.is_some_and(|revision| revision != snapshot.revision) {
                continue;
            }
            if snapshot_matches(root, snapshot, source_files, &is_excluded)? {
                matching.push(snapshot);
            }
        }
        if matching.is_empty() {
            if !matching_profile {
                bail!("external test inventory has no snapshot for profile {profile}");
            }
            if let Some(revision) = expected_revision {
                bail!("external test inventory has no current snapshot for revision {revision}");
            }
            bail!(
                "external test inventory is stale or does not cover the current source inventory"
            );
        }
        let selected = matching[0];
        if matching
            .iter()
            .skip(1)
            .any(|candidate| *candidate != selected)
        {
            bail!(
                "external test inventory has multiple snapshots for the current repository state"
            );
        }

        let registered_checker_runs = registered_checker_runs(root, selected)?;

        let mut units = Vec::new();
        let mut checker_evidence = Vec::new();
        let mut scopes = Vec::new();
        for collection in &selected.collections {
            for record in &collection.tests {
                units.push(record_to_unit(root, collection, record)?);
            }
        }
        disambiguate_duplicate_native_tests(&mut units);
        let mut identities = BTreeSet::new();
        for unit in &units {
            if !identities.insert(unit.identity.clone()) {
                bail!("external test inventory repeats identity {}", unit.identity);
            }
        }
        for required in required_scopes {
            let matching_collections = selected
                .collections
                .iter()
                .filter(|collection| {
                    collection.provider == required.provider
                        && collection.scope == required.scope
                        && scope_root_contains(required.root.as_ref(), collection.root.as_ref())
                })
                .collect::<Vec<_>>();
            let status = if matching_collections.is_empty() {
                InventoryScopeStatus::Missing
            } else if matching_collections
                .iter()
                .any(|collection| collection.completeness == InventoryCompleteness::Partial)
            {
                InventoryScopeStatus::Partial
            } else if matching_collections.iter().any(|collection| {
                collection.root == required.root && collection.selection == InventorySelection::Full
            }) {
                InventoryScopeStatus::Complete
            } else {
                InventoryScopeStatus::SelectedOnly
            };
            scopes.push(InventoryScopeAssessment {
                provider: required.provider.clone(),
                scope: required.scope.clone(),
                root: required.root.clone(),
                status,
            });
        }
        for collection in &selected.collections {
            if !required_scopes.iter().any(|required| {
                collection.provider == required.provider
                    && collection.scope == required.scope
                    && scope_root_contains(required.root.as_ref(), collection.root.as_ref())
            }) {
                scopes.push(InventoryScopeAssessment {
                    provider: collection.provider.clone(),
                    scope: collection.scope.clone(),
                    root: collection.root.clone(),
                    status: InventoryScopeStatus::Unknown,
                });
            }
        }
        for collection in &selected.checkers {
            for checker in &collection.checkers {
                let unit = checker_to_unit(collection, checker, root)?;
                if !identities.insert(unit.identity.clone()) {
                    bail!("external inventory repeats identity {}", unit.identity);
                }
                checker_evidence.push(ResolvedCheckerEvidence {
                    identity: unit.identity.clone(),
                    manifest: checker.manifest.clone(),
                    task: checker.name.clone(),
                    entrypoint: checker.entrypoint.clone(),
                    task_registration: CheckerTaskRegistration::MiseManifest,
                    entrypoint_relation: registered_checker_runs
                        .get(&checker.name)
                        .and_then(Option::as_deref)
                        .filter(|run| direct_deno_script(run, &checker.entrypoint.path))
                        .map(|_| CheckerEntrypointRelation::ManifestDirectScript)
                        .unwrap_or(CheckerEntrypointRelation::ExternalCollector),
                });
                units.push(unit);
            }
        }
        units.sort_by(|left, right| {
            (left.path.to_string_lossy(), left.identity.as_str())
                .cmp(&(right.path.to_string_lossy(), right.identity.as_str()))
        });
        scopes.sort();
        scopes.dedup();
        Ok(ResolvedExternalInventory {
            revision: selected.revision.clone(),
            units,
            scopes,
            checker_evidence,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedExternalInventory {
    pub revision: String,
    pub units: Vec<ArtifactUnit>,
    pub scopes: Vec<InventoryScopeAssessment>,
    pub checker_evidence: Vec<ResolvedCheckerEvidence>,
}

/// The exact registered checker task and its collector-reported source
/// entrypoint remain paired after resolution. Task registration is confirmed
/// from `mise.toml`; the task-to-entrypoint relation is an external
/// collector assertion because Mise tasks may use wrappers or compose tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedCheckerEvidence {
    pub identity: String,
    pub manifest: RepoPath,
    pub task: String,
    pub entrypoint: ExternalCheckerEntrypoint,
    /// This task name was found in the checked Mise manifest.
    pub task_registration: CheckerTaskRegistration,
    /// Provenance for the task's relation to the entrypoint file.
    pub entrypoint_relation: CheckerEntrypointRelation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckerTaskRegistration {
    MiseManifest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckerEntrypointRelation {
    /// The task is a literal, shell-free `deno run` of this exact file.
    ManifestDirectScript,
    /// The relationship was supplied by the revision-bound external collector.
    ExternalCollector,
}

fn validate_revision(revision: &str) -> Result<()> {
    if !matches!(revision.len(), 40 | 64) || !revision.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        bail!("external test inventory revision must be a full hexadecimal object id");
    }
    Ok(())
}

fn validate_collection(collection: &ExternalTestCollection) -> Result<()> {
    if collection.provider.trim().is_empty() || collection.provider_version.trim().is_empty() {
        bail!("external test inventory provider and version must not be empty");
    }
    if collection
        .root
        .as_ref()
        .is_some_and(|root| root.as_path().is_absolute())
    {
        bail!("external test inventory root must be repository-relative");
    }
    validate_file_digests(&collection.source_files, "source_files")?;
    validate_file_digests(&collection.inputs, "inputs")?;
    if collection.inputs.is_empty() {
        bail!("external test inventory collection must declare runner configuration inputs");
    }
    if !collection
        .inputs
        .iter()
        .any(|input| input.path == collection.scope)
    {
        bail!("external test inventory collection scope must be included in its inputs");
    }
    if collection.source_files.iter().any(|file| {
        collection
            .root
            .as_ref()
            .is_some_and(|root| !file.path.as_path().starts_with(root.as_path()))
    }) {
        bail!("external test inventory source_files must be inside collection root");
    }
    let sources = collection
        .source_files
        .iter()
        .map(|file| file.path.clone())
        .collect::<BTreeSet<_>>();
    let mut identities = BTreeSet::new();
    for test in &collection.tests {
        if !sources.contains(&test.path) {
            bail!(
                "external test {} is outside collection source_files",
                test.path.to_string_lossy()
            );
        }
        if collection
            .root
            .as_ref()
            .is_some_and(|root| !test.path.as_path().starts_with(root.as_path()))
        {
            bail!(
                "external test {} is outside collection root",
                test.path.to_string_lossy()
            );
        }
        if test.name.trim().is_empty() || test.suite.iter().any(|part| part.trim().is_empty()) {
            bail!("external test identity must not contain empty names");
        }
        if test.location.start_line == 0 || test.location.end_line < test.location.start_line {
            bail!("external test source location is invalid");
        }
        if let Some(project) = &test.project
            && !collection.inputs.iter().any(|input| &input.path == project)
        {
            bail!("external test project metadata must be included in inventory inputs");
        }
        let key = (
            test.path.clone(),
            test.name.clone(),
            test.suite.clone(),
            test.project.clone(),
            test.harness.clone(),
            test.location.start_line,
            test.location.end_line,
        );
        if !identities.insert(key) {
            bail!("external test collection contains duplicate native identities");
        }
    }
    Ok(())
}

fn validate_checker_collection(collection: &ExternalCheckerCollection) -> Result<()> {
    if collection.provider != "mise" {
        bail!("external checker provider must be mise");
    }
    if collection.provider_version.trim().is_empty() {
        bail!("external checker provider version must not be empty");
    }
    validate_file_digests(&collection.inputs, "checker inputs")?;
    let inputs = collection
        .inputs
        .iter()
        .map(|input| input.path.clone())
        .collect::<BTreeSet<_>>();
    let mut identities = BTreeSet::new();
    for checker in &collection.checkers {
        if checker.manifest != RepoPath::new("mise.toml").unwrap() {
            bail!("external checker manifest must be the repository mise.toml");
        }
        if !inputs.contains(&checker.manifest) || !inputs.contains(&checker.entrypoint.path) {
            bail!("external checker manifest and entrypoint must be included in checker inputs");
        }
        if checker.name.trim().is_empty() || checker.name.chars().any(char::is_whitespace) {
            bail!("external checker name must be a non-empty exact task identity");
        }
        if !matches!(checker.entrypoint.selector, ExactSelector::Symbol { .. }) {
            bail!("external checker entrypoint must use an exact symbol selector");
        }
        if !matches!(checker.location.start_line, 1..)
            || checker.location.end_line < checker.location.start_line
        {
            bail!("external checker source location is invalid");
        }
        let key = (checker.manifest.clone(), checker.name.clone());
        if !identities.insert(key) {
            bail!("external checker collection contains duplicate task identities");
        }
    }
    Ok(())
}

fn registered_checker_runs(
    root: &Path,
    snapshot: &InventorySnapshot,
) -> Result<BTreeMap<String, Option<String>>> {
    if !snapshot
        .checkers
        .iter()
        .any(|collection| !collection.checkers.is_empty())
    {
        return Ok(BTreeMap::new());
    }

    let manifest =
        fs::read_to_string(root.join("mise.toml")).context("read checker manifest mise.toml")?;
    let document: toml::Value =
        toml::from_str(&manifest).context("parse checker manifest mise.toml")?;
    let tasks = document
        .get("tasks")
        .and_then(toml::Value::as_table)
        .context("checker manifest must define a [tasks] table")?;
    let mut registered = BTreeMap::new();
    for checker in snapshot
        .checkers
        .iter()
        .flat_map(|collection| &collection.checkers)
    {
        let Some(task) = tasks.get(&checker.name) else {
            bail!(
                "external checker task {:?} is not registered in mise.toml",
                checker.name
            );
        };
        let run = task
            .as_str()
            .or_else(|| task.get("run").and_then(toml::Value::as_str))
            .map(str::to_owned);
        registered.insert(checker.name.clone(), run);
    }
    Ok(registered)
}

/// Recognize only a shell-free `deno run` command with one literal source
/// file that exactly matches the collector's entrypoint path. Wrappers,
/// composed tasks, quoted commands, shell syntax, and other launchers remain
/// collector evidence; this deliberately does not interpret command syntax.
fn direct_deno_script(run: &str, entrypoint: &RepoPath) -> bool {
    if run.is_empty()
        || run
            .chars()
            .any(|character| ";&|$<>`'\"\\(){}*?\n\r".contains(character))
    {
        return false;
    }
    let mut words = run.split_ascii_whitespace();
    if words.next() != Some("deno") || words.next() != Some("run") {
        return false;
    }
    let scripts = words
        .filter(|word| {
            !word.starts_with('-')
                && [".ts", ".tsx", ".js", ".jsx", ".mts", ".cts", ".mjs", ".cjs"]
                    .iter()
                    .any(|extension| word.ends_with(extension))
        })
        .collect::<Vec<_>>();
    if let [script] = scripts.as_slice() {
        let script = script.strip_prefix("./").unwrap_or(script);
        script == entrypoint.to_string_lossy()
    } else {
        false
    }
}

fn validate_file_digests(files: &[InventoryFileDigest], field: &str) -> Result<()> {
    let mut seen = BTreeSet::new();
    for file in files {
        if file.path.as_path().is_absolute() {
            bail!("external test inventory {field} path must be repository-relative");
        }
        if !seen.insert(file.path.clone()) {
            bail!("external test inventory {field} contains duplicate paths");
        }
        if !valid_sha256(&file.sha256) {
            bail!("external test inventory {field} contains an invalid SHA-256 digest");
        }
    }
    Ok(())
}

fn valid_sha256(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn snapshot_matches(
    root: &Path,
    snapshot: &InventorySnapshot,
    admitted_sources: &BTreeSet<RepoPath>,
    is_excluded: &impl Fn(&RepoPath) -> bool,
) -> Result<bool> {
    let canonical_root = root
        .canonicalize()
        .context("canonicalize repository root for external test inventory")?;
    for collection in &snapshot.collections {
        let declared_sources = collection
            .source_files
            .iter()
            .map(|file| file.path.clone())
            .collect::<BTreeSet<_>>();
        // `source_files` is the runner's exact collection, not every JS/TS
        // source in the project. A complete runner collection may exclude
        // ordinary application modules, so compare membership per declared
        // test source instead of equating it to the language inventory.
        if declared_sources
            .iter()
            .any(|path| !admitted_sources.contains(path))
        {
            return Ok(false);
        }
        if declared_sources.iter().any(is_excluded) {
            bail!("external test inventory includes an excluded source path");
        }
        for file in collection.source_files.iter().chain(&collection.inputs) {
            if is_excluded(&file.path) {
                bail!("external test inventory includes an excluded input path");
            }
            let absolute_path = root.join(file.path.as_path());
            let canonical_file = match absolute_path.canonicalize() {
                Ok(path) => path,
                Err(_) => return Ok(false),
            };
            if !canonical_file.starts_with(&canonical_root) {
                bail!("external test inventory input escapes the repository through a symlink");
            }
            let bytes = match fs::read(&canonical_file) {
                Ok(bytes) => bytes,
                Err(_) => return Ok(false),
            };
            if sha256(&bytes) != file.sha256 {
                return Ok(false);
            }
        }
    }
    for collection in &snapshot.checkers {
        for file in &collection.inputs {
            if is_excluded(&file.path) {
                bail!("external checker inventory includes an excluded input path");
            }
            let absolute_path = root.join(file.path.as_path());
            let canonical_file = match absolute_path.canonicalize() {
                Ok(path) => path,
                Err(_) => return Ok(false),
            };
            if !canonical_file.starts_with(&canonical_root) {
                bail!("external checker input escapes the repository through a symlink");
            }
            let bytes = match fs::read(&canonical_file) {
                Ok(bytes) => bytes,
                Err(_) => return Ok(false),
            };
            if sha256(&bytes) != file.sha256 {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn record_to_unit(
    root: &Path,
    collection: &ExternalTestCollection,
    record: &ExternalTestRecord,
) -> Result<ArtifactUnit> {
    let adapter = source_adapter(&record.path)?;
    let path = root.join(record.path.as_path());
    let bytes = fs::read(&path).with_context(|| {
        format!(
            "read external test source {}",
            record.path.to_string_lossy()
        )
    })?;
    let source = std::str::from_utf8(&bytes).with_context(|| {
        format!(
            "external test source {} is not UTF-8",
            record.path.to_string_lossy()
        )
    })?;
    let (byte_start, byte_end) = line_range(source, record.location)?;
    let excerpt = source
        .get(byte_start..byte_end)
        .context("external test source location is not on UTF-8 boundaries")?;
    let native_test = NativeTestIdentity {
        provider: collection.provider.clone(),
        name: record.name.clone(),
        suite: record.suite.clone(),
        project: record.project.clone(),
        harness: record.harness.clone(),
    };
    let identity_json = serde_json::to_string(&native_test)?;
    let identity = format!(
        "{adapter}:{}::test::{identity_json}",
        record.path.to_string_lossy()
    );
    let reachability = match (record.applicability, collection.completeness) {
        (InventoryTestApplicability::Inactive, _) => ArtifactReachability::Inactive,
        (InventoryTestApplicability::Active, InventoryCompleteness::Complete) => {
            ArtifactReachability::Active
        }
        _ => ArtifactReachability::Conditional {
            profile: format!("{}:{}", snapshot_scope_label(collection), "applicability"),
        },
    };
    Ok(ArtifactUnit {
        adapter: adapter.into(),
        path: record.path.clone(),
        identity,
        kind: ArtifactUnitKind::Symbol,
        exposure: ArtifactExposure::Test,
        reachability,
        span: SourceSpan {
            byte_start,
            byte_end,
            line_start: record.location.start_line,
            line_end: record.location.end_line,
        },
        digest: sha256(excerpt.as_bytes()),
        structural_digest: sha256(record.name.as_bytes()),
        native_test: Some(native_test),
        native_test_applicability: Some(record.applicability),
    })
}

fn checker_to_unit(
    collection: &ExternalCheckerCollection,
    checker: &ExternalCheckerRecord,
    root: &Path,
) -> Result<ArtifactUnit> {
    let bytes = fs::read(root.join(checker.manifest.as_path())).with_context(|| {
        format!(
            "read external checker manifest {}",
            checker.manifest.to_string_lossy()
        )
    })?;
    let source = std::str::from_utf8(&bytes).context("mise.toml is not UTF-8")?;
    let (byte_start, byte_end) = line_range(source, checker.location)?;
    let excerpt = source
        .get(byte_start..byte_end)
        .context("external checker location is not on UTF-8 boundaries")?;
    let reachability = match checker.applicability {
        InventoryTestApplicability::Active => ArtifactReachability::Active,
        InventoryTestApplicability::Inactive => ArtifactReachability::Inactive,
        InventoryTestApplicability::Unknown => ArtifactReachability::Conditional {
            profile: format!("{}:{}", collection.provider, checker.name),
        },
    };
    Ok(ArtifactUnit {
        adapter: "declared".into(),
        path: checker.manifest.clone(),
        identity: format!(
            "declared:{}::check::{}",
            checker.manifest.to_string_lossy(),
            checker.name
        ),
        kind: ArtifactUnitKind::Checker,
        exposure: ArtifactExposure::Support,
        reachability,
        span: SourceSpan {
            byte_start,
            byte_end,
            line_start: checker.location.start_line,
            line_end: checker.location.end_line,
        },
        digest: sha256(excerpt.as_bytes()),
        structural_digest: sha256(checker.name.as_bytes()),
        native_test: None,
        native_test_applicability: None,
    })
}

fn snapshot_scope_label(collection: &ExternalTestCollection) -> String {
    format!(
        "{} under {}",
        collection.provider,
        collection
            .root
            .as_ref()
            .map_or_else(|| ".".into(), |root| root.to_string_lossy())
    )
}

fn scope_root_contains(scope_root: Option<&RepoPath>, collection_root: Option<&RepoPath>) -> bool {
    match (scope_root, collection_root) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(scope), Some(collection)) => collection.as_path().starts_with(scope.as_path()),
    }
}

fn source_adapter(path: &RepoPath) -> Result<&'static str> {
    match path
        .as_path()
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("js" | "jsx" | "mjs" | "cjs") => Ok("javascript"),
        Some("ts" | "tsx" | "mts" | "cts") => Ok("typescript"),
        _ => bail!("external native test source has an unsupported language extension"),
    }
}

fn line_range(source: &str, location: InventoryTestLocation) -> Result<(usize, usize)> {
    let mut start = None;
    let mut end = None;
    let mut offset = 0;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        let line_number = index + 1;
        if line_number == location.start_line {
            start = Some(offset);
        }
        if line_number == location.end_line {
            end = Some(offset + line.trim_end_matches(['\r', '\n']).len());
            break;
        }
        offset += line.len();
    }
    match (start, end) {
        (Some(start), Some(end)) if end >= start => Ok((start, end)),
        _ => bail!("external test source location is outside the source file"),
    }
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    mitase_spec_model::format_sha256(digest)
}

/// Compute the source/configuration fingerprint used in inventory fixtures
/// and external collectors. Paths must be unique and already normalized.
pub fn inventory_snapshot_fingerprint(files: &[InventoryFileDigest]) -> Result<String> {
    validate_file_digests(files, "fingerprint inputs")?;
    let mut ordered = files.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| left.path.cmp(&right.path));
    let mut hasher = Sha256::new();
    for file in ordered {
        let path = file.path.to_string_lossy();
        hasher.update((path.len() as u64).to_be_bytes());
        hasher.update(path.as_bytes());
        hasher.update(file.sha256.as_bytes());
    }
    Ok(mitase_spec_model::format_sha256(hasher.finalize()))
}

/// Bind an external collection input to the exact bytes in a repository
/// snapshot.
pub fn inventory_file_digest(path: RepoPath, bytes: &[u8]) -> InventoryFileDigest {
    InventoryFileDigest {
        path,
        sha256: sha256(bytes),
    }
}

fn snapshot_input_map(snapshot: &InventorySnapshot) -> Result<BTreeMap<RepoPath, String>> {
    let mut files = BTreeMap::new();
    for collection in &snapshot.collections {
        for file in collection.source_files.iter().chain(&collection.inputs) {
            if let Some(previous) = files.insert(file.path.clone(), file.sha256.clone())
                && previous != file.sha256
            {
                bail!(
                    "external test inventory records conflicting digests for {}",
                    file.path.to_string_lossy()
                );
            }
        }
    }
    for collection in &snapshot.checkers {
        for file in &collection.inputs {
            if let Some(previous) = files.insert(file.path.clone(), file.sha256.clone())
                && previous != file.sha256
            {
                bail!(
                    "external test inventory records conflicting digests for {}",
                    file.path.to_string_lossy()
                );
            }
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn direct_checker_script_recognition_uses_only_literal_single_file_calls() {
        let entrypoint = RepoPath::new("tools/check.ts").unwrap();
        assert!(direct_deno_script(
            "deno run -A tools/check.ts",
            &entrypoint
        ));
        assert!(direct_deno_script(
            "deno run --allow-all ./tools/check.ts",
            &entrypoint
        ));
        assert!(!direct_deno_script("deno task check", &entrypoint));
        assert!(!direct_deno_script(
            "deno run -A tools/wrapper.ts",
            &entrypoint
        ));
        assert!(!direct_deno_script(
            "deno run -A tools/check.ts && echo done",
            &entrypoint
        ));
        assert!(!direct_deno_script(
            "deno run -A 'tools/check.ts'",
            &entrypoint
        ));
    }

    fn file(path: &str, bytes: &[u8]) -> InventoryFileDigest {
        InventoryFileDigest {
            path: RepoPath::new(path).unwrap(),
            sha256: sha256(bytes),
        }
    }

    fn inventory(path: &str, source: &str) -> ExternalTestInventory {
        let source_file = file(path, source.as_bytes());
        let project_file = file("frontend/vitest.config.ts", b"export default {};\n");
        ExternalTestInventory {
            schema: INVENTORY_SNAPSHOT_SCHEMA.into(),
            snapshots: vec![InventorySnapshot {
                revision: "0123456789012345678901234567890123456789".into(),
                profile: "default".into(),
                fingerprint: inventory_snapshot_fingerprint(&[
                    source_file.clone(),
                    project_file.clone(),
                ])
                .unwrap(),
                checkers: vec![],
                collections: vec![ExternalTestCollection {
                    provider: "vitest".into(),
                    provider_version: "3.2.4".into(),
                    scope: project_file.path.clone(),
                    root: Some(RepoPath::new("frontend").unwrap()),
                    selection: InventorySelection::Full,
                    completeness: InventoryCompleteness::Complete,
                    source_files: vec![source_file],
                    inputs: vec![project_file],
                    tests: vec![ExternalTestRecord {
                        path: RepoPath::new(path).unwrap(),
                        name: "returns the saved value".into(),
                        suite: vec!["save".into()],
                        project: Some(RepoPath::new("frontend/vitest.config.ts").unwrap()),
                        harness: None,
                        location: InventoryTestLocation {
                            start_line: 1,
                            end_line: source.lines().count(),
                        },
                        applicability: InventoryTestApplicability::Active,
                    }],
                }],
            }],
        }
    }

    #[test]
    fn complete_external_collection_resolves_one_exact_active_identity() {
        let temp = tempdir().unwrap();
        let source =
            "describe('save', () => {\n  test('returns the saved value', () => {});\n});\n";
        fs::create_dir_all(temp.path().join("frontend")).unwrap();
        fs::write(temp.path().join("frontend/save.test.ts"), source).unwrap();
        fs::write(
            temp.path().join("frontend/vitest.config.ts"),
            b"export default {};\n",
        )
        .unwrap();
        let inventory = inventory("frontend/save.test.ts", source);
        let sources = BTreeSet::from([RepoPath::new("frontend/save.test.ts").unwrap()]);
        let resolved = inventory
            .resolve(temp.path(), "default", None, &sources, &[], |_| false)
            .unwrap();
        assert_eq!(resolved.units.len(), 1);
        let unit = &resolved.units[0];
        assert_eq!(unit.native_test.as_ref().unwrap().provider, "vitest");
        assert_eq!(unit.reachability, ArtifactReachability::Active);
        assert_eq!(unit.span.line_start, 1);
        assert_eq!(unit.span.line_end, 3);
    }

    #[test]
    fn repeated_native_labels_keep_stable_ordered_identities_and_exact_locations() {
        let temp = tempdir().unwrap();
        let source = concat!(
            "describe('save', () => {\n",
            "  it('returns the saved value', () => {});\n",
            "  it('returns the saved value', () => {});\n",
            "});\n",
        );
        fs::create_dir_all(temp.path().join("frontend")).unwrap();
        fs::write(temp.path().join("frontend/save.test.ts"), source).unwrap();
        fs::write(
            temp.path().join("frontend/vitest.config.ts"),
            b"export default {};\n",
        )
        .unwrap();
        let mut external_inventory = inventory("frontend/save.test.ts", source);
        let first = &mut external_inventory.snapshots[0].collections[0].tests[0];
        first.location = InventoryTestLocation {
            start_line: 2,
            end_line: 2,
        };
        let mut second = first.clone();
        second.location = InventoryTestLocation {
            start_line: 3,
            end_line: 3,
        };
        external_inventory.snapshots[0].collections[0]
            .tests
            .push(second);

        let sources = BTreeSet::from([RepoPath::new("frontend/save.test.ts").unwrap()]);
        let resolved = external_inventory
            .resolve(temp.path(), "default", None, &sources, &[], |_| false)
            .expect("different native declarations remain exact and distinct");
        assert_eq!(resolved.units.len(), 2);
        assert_ne!(resolved.units[0].identity, resolved.units[1].identity);
        assert_eq!(resolved.units[0].native_test, resolved.units[1].native_test);
        assert_ne!(
            resolved.units[0].span.line_start,
            resolved.units[1].span.line_start
        );

        let original_identities = resolved
            .units
            .iter()
            .map(|unit| unit.identity.clone())
            .collect::<BTreeSet<_>>();
        let shifted_source = format!("// line shift\n{source}");
        fs::write(temp.path().join("frontend/save.test.ts"), &shifted_source).unwrap();
        let mut shifted_inventory = inventory("frontend/save.test.ts", &shifted_source);
        let first = &mut shifted_inventory.snapshots[0].collections[0].tests[0];
        first.location = InventoryTestLocation {
            start_line: 3,
            end_line: 3,
        };
        let mut second = first.clone();
        second.location = InventoryTestLocation {
            start_line: 4,
            end_line: 4,
        };
        shifted_inventory.snapshots[0].collections[0]
            .tests
            .push(second);
        let shifted = shifted_inventory
            .resolve(temp.path(), "default", None, &sources, &[], |_| false)
            .expect("line movement preserves the declarations' relative order");
        let shifted_identities = shifted
            .units
            .iter()
            .map(|unit| unit.identity.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(original_identities, shifted_identities);

        external_inventory.snapshots[0].collections[0].tests[1].location =
            external_inventory.snapshots[0].collections[0].tests[0].location;
        assert!(external_inventory.validate().is_err());
        external_inventory.snapshots[0].collections[0].tests[1].location = InventoryTestLocation {
            start_line: 2,
            end_line: 3,
        };
        assert!(external_inventory.validate().is_ok());
        assert!(
            external_inventory
                .resolve(temp.path(), "default", None, &sources, &[], |_| false)
                .is_err()
        );
    }

    #[test]
    fn collection_requires_hashed_configuration_and_source_files_inside_its_root() {
        let source = "test('returns the saved value', () => {});\n";

        let mut without_configuration = inventory("frontend/save.test.ts", source);
        without_configuration.snapshots[0].collections[0]
            .inputs
            .clear();
        let input_files = snapshot_input_map(&without_configuration.snapshots[0]).unwrap();
        without_configuration.snapshots[0].fingerprint = inventory_snapshot_fingerprint(
            &input_files
                .into_iter()
                .map(|(path, sha256)| InventoryFileDigest { path, sha256 })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert!(without_configuration.validate().is_err());

        let mut outside_root = inventory("frontend/save.test.ts", source);
        let file = &mut outside_root.snapshots[0].collections[0].source_files[0];
        file.path = RepoPath::new("other/save.test.ts").unwrap();
        outside_root.snapshots[0].collections[0].tests[0].path =
            RepoPath::new("other/save.test.ts").unwrap();
        let input_files = snapshot_input_map(&outside_root.snapshots[0]).unwrap();
        outside_root.snapshots[0].fingerprint = inventory_snapshot_fingerprint(
            &input_files
                .into_iter()
                .map(|(path, sha256)| InventoryFileDigest { path, sha256 })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert!(outside_root.validate().is_err());
    }

    #[test]
    fn stale_source_or_incomplete_scope_cannot_become_an_active_owner() {
        let temp = tempdir().unwrap();
        let source = "test('returns the saved value', () => {});\n";
        fs::create_dir_all(temp.path().join("frontend")).unwrap();
        fs::write(temp.path().join("frontend/save.test.ts"), "changed\n").unwrap();
        fs::write(
            temp.path().join("frontend/vitest.config.ts"),
            b"export default {};\n",
        )
        .unwrap();
        let stale_inventory = inventory("frontend/save.test.ts", source);
        let sources = BTreeSet::from([RepoPath::new("frontend/save.test.ts").unwrap()]);
        let required = [ExternalInventoryScope {
            provider: "vitest".into(),
            scope: RepoPath::new("frontend/vitest.config.ts").unwrap(),
            root: Some(RepoPath::new("frontend").unwrap()),
        }];
        assert!(
            stale_inventory
                .resolve(temp.path(), "default", None, &sources, &required, |_| false)
                .is_err()
        );

        fs::write(temp.path().join("frontend/save.test.ts"), source).unwrap();
        let mut inventory = inventory("frontend/save.test.ts", source);
        inventory.snapshots[0].collections[0].completeness = InventoryCompleteness::Partial;
        let resolved = inventory
            .resolve(temp.path(), "default", None, &sources, &required, |_| false)
            .unwrap();
        assert!(!matches!(
            resolved.units[0].reachability,
            ArtifactReachability::Active
        ));
        assert_eq!(resolved.scopes.len(), 1);
        assert_eq!(resolved.scopes[0].status, InventoryScopeStatus::Partial);
    }

    #[test]
    fn missing_and_selected_collection_scopes_are_never_reported_complete() {
        let temp = tempdir().unwrap();
        let source = "test('returns the saved value', () => {});\n";
        fs::create_dir_all(temp.path().join("frontend")).unwrap();
        fs::write(temp.path().join("frontend/save.test.ts"), source).unwrap();
        fs::write(
            temp.path().join("frontend/vitest.config.ts"),
            "export default {};\n",
        )
        .unwrap();
        let scope = ExternalInventoryScope {
            provider: "vitest".into(),
            scope: RepoPath::new("frontend/vitest.config.ts").unwrap(),
            root: Some(RepoPath::new("frontend").unwrap()),
        };
        let sources = BTreeSet::from([RepoPath::new("frontend/save.test.ts").unwrap()]);
        let missing = ExternalTestInventory {
            schema: INVENTORY_SNAPSHOT_SCHEMA.into(),
            snapshots: vec![InventorySnapshot {
                revision: "0123456789012345678901234567890123456789".into(),
                profile: "default".into(),
                fingerprint: inventory_snapshot_fingerprint(&[]).unwrap(),
                collections: Vec::new(),
                checkers: Vec::new(),
            }],
        };
        let resolved = missing
            .resolve(
                temp.path(),
                "default",
                None,
                &sources,
                std::slice::from_ref(&scope),
                |_| false,
            )
            .unwrap();
        assert_eq!(resolved.scopes[0].status, InventoryScopeStatus::Missing);

        let mut selected = inventory("frontend/save.test.ts", source);
        selected.snapshots[0].collections[0].selection = InventorySelection::Selected;
        let resolved = selected
            .resolve(temp.path(), "default", None, &sources, &[scope], |_| false)
            .unwrap();
        assert_eq!(
            resolved.scopes[0].status,
            InventoryScopeStatus::SelectedOnly
        );
        assert_eq!(resolved.units[0].reachability, ArtifactReachability::Active);
    }

    #[test]
    fn one_inventory_file_selects_the_exact_base_or_head_revision() {
        let temp = tempdir().unwrap();
        let source = "test('returns the saved value', () => {});\n";
        fs::create_dir_all(temp.path().join("frontend")).unwrap();
        fs::write(temp.path().join("frontend/save.test.ts"), source).unwrap();
        fs::write(
            temp.path().join("frontend/vitest.config.ts"),
            "export default {};\n",
        )
        .unwrap();
        let mut inventory = inventory("frontend/save.test.ts", source);
        let mut head_snapshot = inventory.snapshots[0].clone();
        head_snapshot.revision = "abcdef0123456789abcdef0123456789abcdef01".into();
        inventory.snapshots.push(head_snapshot);
        let sources = BTreeSet::from([RepoPath::new("frontend/save.test.ts").unwrap()]);

        let base = inventory
            .resolve(
                temp.path(),
                "default",
                Some("0123456789012345678901234567890123456789"),
                &sources,
                &[],
                |_| false,
            )
            .unwrap();
        let head = inventory
            .resolve(
                temp.path(),
                "default",
                Some("abcdef0123456789abcdef0123456789abcdef01"),
                &sources,
                &[],
                |_| false,
            )
            .unwrap();

        assert_eq!(base.revision, "0123456789012345678901234567890123456789");
        assert_eq!(head.revision, "abcdef0123456789abcdef0123456789abcdef01");
        assert!(
            inventory
                .resolve(temp.path(), "default", None, &sources, &[], |_| false)
                .is_err()
        );
    }

    #[test]
    fn external_checker_requires_exact_task_and_source_snapshot_identity() {
        let temp = tempdir().unwrap();
        let manifest = concat!(
            "[tasks.\"check:wasm:composition-parity\"]\nrun = \"deno task parity\"\n",
            "[tasks.\"check:cli:compatibility\"]\nrun = \"deno task compatibility\"\n",
            "[tasks.\"check:direct-parity\"]\nrun = \"deno run -A tools/parity.ts\"\n",
        );
        let source = "export function verify_wasm_parity() { return true; }\n";
        fs::write(temp.path().join("mise.toml"), manifest).unwrap();
        fs::create_dir_all(temp.path().join("tools")).unwrap();
        fs::write(temp.path().join("tools/parity.ts"), source).unwrap();
        let manifest_digest = file("mise.toml", manifest.as_bytes());
        let source_digest = file("tools/parity.ts", source.as_bytes());
        let inventory = ExternalTestInventory {
            schema: INVENTORY_SNAPSHOT_SCHEMA.into(),
            snapshots: vec![InventorySnapshot {
                revision: "0123456789012345678901234567890123456789".into(),
                profile: "default".into(),
                fingerprint: inventory_snapshot_fingerprint(&[
                    manifest_digest.clone(),
                    source_digest.clone(),
                ])
                .unwrap(),
                collections: vec![],
                checkers: vec![ExternalCheckerCollection {
                    provider: "mise".into(),
                    provider_version: "2026.11".into(),
                    inputs: vec![manifest_digest, source_digest],
                    checkers: [
                        "check:wasm:composition-parity",
                        "check:cli:compatibility",
                        "check:direct-parity",
                    ]
                    .into_iter()
                    .map(|name| ExternalCheckerRecord {
                        manifest: RepoPath::new("mise.toml").unwrap(),
                        name: name.into(),
                        entrypoint: ExternalCheckerEntrypoint {
                            adapter: "typescript".into(),
                            path: RepoPath::new("tools/parity.ts").unwrap(),
                            selector: ExactSelector::Symbol {
                                name: "verify_wasm_parity".into(),
                            },
                        },
                        location: InventoryTestLocation {
                            start_line: 1,
                            end_line: 2,
                        },
                        applicability: InventoryTestApplicability::Active,
                    })
                    .collect(),
                }],
            }],
        };
        let resolved = inventory
            .resolve(temp.path(), "default", None, &BTreeSet::new(), &[], |_| {
                false
            })
            .unwrap();
        assert_eq!(resolved.units.len(), 3);
        assert!(
            resolved
                .units
                .iter()
                .all(|unit| unit.kind == ArtifactUnitKind::Checker)
        );
        assert_eq!(
            resolved
                .units
                .iter()
                .find(|unit| unit.identity.ends_with("check:wasm:composition-parity"))
                .unwrap()
                .identity,
            "declared:mise.toml::check::check:wasm:composition-parity"
        );
        assert_eq!(resolved.checker_evidence.len(), 3);
        let parity = resolved
            .checker_evidence
            .iter()
            .find(|checker| checker.task == "check:wasm:composition-parity")
            .unwrap();
        assert_eq!(
            parity.identity,
            "declared:mise.toml::check::check:wasm:composition-parity"
        );
        assert_eq!(
            parity.entrypoint.path,
            RepoPath::new("tools/parity.ts").unwrap()
        );
        assert_eq!(
            parity.entrypoint_relation,
            CheckerEntrypointRelation::ExternalCollector
        );
        assert_eq!(
            parity.task_registration,
            CheckerTaskRegistration::MiseManifest
        );
        let direct = resolved
            .checker_evidence
            .iter()
            .find(|checker| checker.task == "check:direct-parity")
            .unwrap();
        assert_eq!(
            direct.entrypoint_relation,
            CheckerEntrypointRelation::ManifestDirectScript
        );

        let missing_task = inventory.clone();
        let mut missing_task = missing_task;
        missing_task.snapshots[0].checkers[0].checkers[0].name = "check:missing".into();
        assert!(
            missing_task
                .resolve(temp.path(), "default", None, &BTreeSet::new(), &[], |_| {
                    false
                })
                .is_err()
        );
    }

    #[test]
    fn duplicate_identity_and_unknown_fields_are_rejected() {
        let source = "test('same', () => {});\n";
        let mut inventory = inventory("frontend/save.test.ts", source);
        let duplicate = inventory.snapshots[0].collections[0].tests[0].clone();
        inventory.snapshots[0].collections[0].tests.push(duplicate);
        assert!(ExternalTestInventory::parse(&serde_json::to_vec(&inventory).unwrap()).is_err());
        let legacy = ExternalTestInventory::parse(
            br#"{"schema":"mitase/test-inventory/v1","snapshots":[],"command":"deno test"}"#,
        )
        .unwrap_err();
        assert!(legacy.to_string().contains(INVENTORY_SNAPSHOT_SCHEMA));
    }

    #[test]
    fn snapshot_fingerprint_is_order_independent_and_path_sensitive() {
        let first = file("frontend/a.test.ts", b"a");
        let second = file("frontend/b.test.ts", b"b");
        assert_eq!(
            inventory_snapshot_fingerprint(&[first.clone(), second.clone()]).unwrap(),
            inventory_snapshot_fingerprint(&[second, first.clone()]).unwrap()
        );
        assert_ne!(
            inventory_snapshot_fingerprint(&[first.clone()]).unwrap(),
            inventory_snapshot_fingerprint(&[file("frontend/b.test.ts", b"a")]).unwrap()
        );
    }
}
