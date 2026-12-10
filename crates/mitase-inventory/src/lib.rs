#![forbid(unsafe_code)]

mod external;

pub use external::{
    CheckerEntrypointRelation, CheckerTaskRegistration, ExternalCheckerCollection,
    ExternalCheckerEntrypoint, ExternalCheckerRecord, ExternalInventoryScope,
    ExternalTestCollection, ExternalTestInventory, ExternalTestRecord, INVENTORY_SNAPSHOT_SCHEMA,
    InventoryCompleteness, InventoryFileDigest, InventoryScopeAssessment, InventoryScopeStatus,
    InventorySelection, InventorySnapshot, InventoryTestApplicability, InventoryTestLocation,
    MAX_EXTERNAL_TEST_INVENTORY_BYTES, ResolvedCheckerEvidence, ResolvedExternalInventory,
    inventory_file_digest, inventory_snapshot_fingerprint,
};

use anyhow::{Context, Result, bail};
use globset::GlobBuilder;
use mitase_project_model::InventoryProfile;
use mitase_spec_model::{RepoPath, format_sha256};
use proc_macro2::LineColumn;
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Meta, Token};
use tree_sitter::{Node, Parser as TsParser};

#[derive(Debug, Clone)]
pub struct InventoryContext {
    pub workspace_root: PathBuf,
    pub profile: String,
    pub settings: serde_yaml::Value,
    pub excludes: Vec<String>,
    /// Candidate file contents keyed by absolute or repository-relative path.
    /// Providers must read through this map so an overlay cannot be mixed with
    /// stale bytes from disk.
    pub overlays: BTreeMap<PathBuf, Vec<u8>>,
}

pub trait InventoryProvider: Send + Sync {
    fn discover(&self, context: &InventoryContext) -> Result<InventoryFragment>;
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct InventoryFragment {
    pub units: Vec<ArtifactUnit>,
    /// Static repository scopes whose exact native-test inventory is unknown.
    pub incomplete_scopes: Vec<InventoryScopeAssessment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactUnit {
    pub adapter: String,
    pub path: RepoPath,
    pub identity: String,
    pub kind: ArtifactUnitKind,
    pub exposure: ArtifactExposure,
    pub reachability: ArtifactReachability,
    pub span: SourceSpan,
    pub digest: String,
    /// Digest of the artifact shape with its declared name removed. Unlike
    /// `digest`, this stays stable across a pure rename and lets inventory
    /// comparison retain semantic identity without line-based heuristics.
    #[serde(default)]
    pub structural_digest: String,
    /// Structured native-test ownership identity when this unit is a test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_test: Option<NativeTestIdentity>,
    /// Applicability declared by the native runner's collection result.
    /// Collection completeness is assessed separately at the runner scope.
    #[serde(default, skip_serializing)]
    pub native_test_applicability: Option<InventoryTestApplicability>,
}

/// Find configured dynamic runners whose test discovery requires an external
/// runner inventory. Static providers continue to own other scopes.
pub fn required_external_inventory_scopes(
    context: &InventoryContext,
    profile: &InventoryProfile,
    units: &[ArtifactUnit],
) -> Result<Vec<ExternalInventoryScope>> {
    let mut scopes = BTreeSet::new();
    for unit in units {
        if unit.kind != ArtifactUnitKind::File {
            continue;
        }
        let Some(name) = unit
            .path
            .as_path()
            .file_name()
            .and_then(|name| name.to_str())
        else {
            continue;
        };
        let provider =
            if name.starts_with("vitest.config.") || name.starts_with("vitest.workspace.") {
                "vitest"
            } else if name.starts_with("playwright.config.") {
                "playwright"
            } else {
                continue;
            };
        let root = unit
            .path
            .as_path()
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .and_then(|parent| RepoPath::new(parent.to_path_buf()).ok());
        scopes.insert(ExternalInventoryScope {
            provider: provider.into(),
            scope: unit.path.clone(),
            root,
        });
    }

    let mut excludes = context.excludes.clone();
    excludes.extend(
        profile
            .providers
            .values()
            .filter_map(|value| value.get("exclude"))
            .filter_map(serde_yaml::Value::as_sequence)
            .flat_map(|values| values.iter().filter_map(serde_yaml::Value::as_str))
            .map(str::to_owned),
    );
    let mut manifests = Vec::new();
    collect_named_files(
        &context.workspace_root,
        &context.workspace_root,
        &["deno.json", "deno.jsonc"],
        &excludes,
        &mut manifests,
    )?;
    manifests.sort();
    for manifest in manifests {
        let bytes = read_bytes(context, &manifest)?;
        let source = std::str::from_utf8(&bytes).context("Deno configuration is not UTF-8")?;
        let value = parse_deno_jsonc(source)
            .with_context(|| format!("parse Deno configuration {}", manifest.display()))?;
        let Some(tasks) = value.get("tasks").and_then(serde_json::Value::as_object) else {
            continue;
        };
        let relative_manifest = manifest
            .strip_prefix(&context.workspace_root)
            .context("Deno configuration escaped workspace")?;
        let scope = RepoPath::from_path(relative_manifest)
            .map_err(|error| anyhow::anyhow!("Deno configuration path: {error}"))?;
        let manifest_root = relative_manifest.parent().unwrap_or_else(|| Path::new(""));
        let mut roots = BTreeSet::new();
        for task in tasks.values() {
            roots.extend(deno_test_task_roots_from_value(task, manifest_root));
        }
        for root in roots {
            scopes.insert(ExternalInventoryScope {
                provider: "deno".into(),
                scope: scope.clone(),
                root: (!root.as_os_str().is_empty())
                    .then(|| RepoPath::from_path(root).ok())
                    .flatten(),
            });
        }
    }
    Ok(scopes.into_iter().collect())
}

fn deno_test_task_roots(task: &str, manifest_root: &Path) -> BTreeSet<PathBuf> {
    let mut roots = BTreeSet::new();
    let Some(commands) = split_safe_shell_and(task) else {
        if may_invoke_direct_deno_test(task) {
            roots.insert(manifest_root.to_path_buf());
        }
        return roots;
    };
    for command in commands {
        let Some(tokens) = direct_runner_tokens(command) else {
            if may_invoke_direct_deno_test(command) {
                roots.insert(manifest_root.to_path_buf());
            }
            continue;
        };
        collect_deno_test_root(&tokens, manifest_root, &mut roots);
    }
    roots
}

fn deno_test_task_roots_from_value(
    task: &serde_json::Value,
    manifest_root: &Path,
) -> BTreeSet<PathBuf> {
    if let Some(script) = task.as_str() {
        return deno_test_task_roots(script, manifest_root);
    }
    let Some(object) = task.as_object() else {
        return BTreeSet::new();
    };
    let Some(command) = object.get("command").and_then(serde_json::Value::as_str) else {
        return BTreeSet::new();
    };
    let Some(mut tokens) = direct_runner_tokens(command) else {
        if may_invoke_direct_deno_test(command) {
            return BTreeSet::from([manifest_root.to_path_buf()]);
        }
        return BTreeSet::new();
    };
    if let Some(arguments) = object.get("args") {
        let Some(arguments) = arguments.as_array() else {
            if is_deno_test_command(&tokens) {
                return BTreeSet::from([manifest_root.to_path_buf()]);
            }
            return BTreeSet::new();
        };
        let Some(arguments) = arguments
            .iter()
            .map(serde_json::Value::as_str)
            .collect::<Option<Vec<_>>>()
        else {
            if is_deno_test_command(&tokens) {
                return BTreeSet::from([manifest_root.to_path_buf()]);
            }
            return BTreeSet::new();
        };
        tokens.extend(arguments.into_iter().map(str::to_owned));
    }
    let mut roots = BTreeSet::new();
    collect_deno_test_root(&tokens, manifest_root, &mut roots);
    roots
}

/// Recognize a literal `deno test` command prefix without interpreting shell
/// expansion or task semantics. If later syntax prevents safe argument
/// resolution, the caller requires the entire manifest root.
fn may_invoke_direct_deno_test(command: &str) -> bool {
    command.split(['&', '|', ';', '\n', '\r']).any(|segment| {
        let tokens = segment
            .split_ascii_whitespace()
            .map(|token| token.trim_matches(|character| character == '\'' || character == '"'))
            .collect::<Vec<_>>();
        let mut index = usize::from(tokens.first() == Some(&"env"));
        while tokens
            .get(index)
            .is_some_and(|token| token.contains('=') && !token.starts_with('-'))
        {
            index += 1;
        }
        tokens.get(index) == Some(&"deno") && tokens.get(index + 1) == Some(&"test")
    })
}

fn is_deno_test_command(tokens: &[String]) -> bool {
    tokens.len() >= 2 && tokens[0] == "deno" && tokens[1] == "test"
}

fn collect_deno_test_root(tokens: &[String], manifest_root: &Path, roots: &mut BTreeSet<PathBuf>) {
    if !is_deno_test_command(tokens) {
        return;
    }
    let mut targets = Vec::new();
    let mut index = 2;
    let mut unsupported_option = false;
    while index < tokens.len() {
        let token = tokens[index].as_str();
        if matches!(token, "-A" | "--allow-all" | "--no-check") {
            index += 1;
        } else if token == "--config" {
            if index + 1 >= tokens.len() {
                unsupported_option = true;
                break;
            }
            index += 2;
        } else if token.starts_with('-') {
            // An unfamiliar runner option can change discovery. Require
            // completeness for the full configuration root in that case.
            unsupported_option = true;
            break;
        } else {
            targets.push(token);
            index += 1;
        }
    }
    if unsupported_option || targets.is_empty() {
        roots.insert(manifest_root.to_path_buf());
        return;
    }
    if targets
        .iter()
        .any(|target| target.contains('$') || target.starts_with('~'))
    {
        roots.insert(manifest_root.to_path_buf());
        return;
    }
    let target_roots = targets
        .iter()
        .map(|target| deno_target_root(manifest_root, target))
        .collect::<Vec<_>>();
    roots.insert(common_path_prefix(&target_roots));
}

fn deno_target_root(manifest_root: &Path, target: &str) -> PathBuf {
    // An absolute target cannot be safely interpreted as workspace-relative.
    // Conservatively require collection for the manifest's full scope rather
    // than silently narrowing it to a misleading relative prefix.
    if Path::new(target).is_absolute() {
        return manifest_root.to_path_buf();
    }
    let target = target.trim_start_matches("./");
    let mut prefix = PathBuf::new();
    let mut parts = target.split('/').peekable();
    while let Some(part) = parts.next() {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".."
            || part
                .chars()
                .any(|character| matches!(character, '*' | '?' | '['))
        {
            break;
        }
        prefix.push(part);
        if parts.peek().is_none()
            && (manifest_root.join(&prefix).is_file() || Path::new(part).extension().is_some())
        {
            prefix.pop();
        }
    }
    if prefix.as_os_str().is_empty() {
        manifest_root.to_path_buf()
    } else {
        manifest_root.join(prefix)
    }
}

fn common_path_prefix(paths: &[PathBuf]) -> PathBuf {
    let Some(first) = paths.first() else {
        return PathBuf::new();
    };
    let mut prefix = first.clone();
    for path in paths.iter().skip(1) {
        while !path.starts_with(&prefix) {
            if !prefix.pop() {
                return PathBuf::new();
            }
        }
    }
    prefix
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTestIdentity {
    pub provider: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suite: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<RepoPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactUnitKind {
    File,
    Symbol,
    Checker,
    Marker,
    Operation,
    Heading,
    SchemaNode,
    Generated,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactExposure {
    Public,
    Workspace,
    Private,
    Test,
    Generated,
    Support,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ArtifactReachability {
    Active,
    Conditional { profile: String },
    Inactive,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub byte_start: usize,
    pub byte_end: usize,
    pub line_start: usize,
    pub line_end: usize,
}

/// An execution-free identity and source range for one native test.
///
/// Inventory exposes these identities so a verification target can name an
/// existing test without requiring the repository to reshape its test code.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TestResolution {
    pub identity: String,
    pub suite: Vec<String>,
    pub provider: String,
    pub project: Option<RepoPath>,
    pub harness: Option<String>,
    pub byte_start: usize,
    pub byte_end: usize,
    pub line_start: usize,
    pub line_end: usize,
}

/// Discover native test identities for a supported source adapter.
#[cfg(test)]
fn discover_tests(adapter: &str, source: &str) -> Result<Vec<TestResolution>> {
    match adapter {
        "rust" => discover_rust_tests(source),
        "typescript" | "javascript" => discover_javascript_tests(adapter, source),
        _ => bail!("adapter {adapter} does not support test selectors"),
    }
}

/// Discover native tests with the grammar selected by the source path.
#[cfg(test)]
fn discover_tests_in_path(
    adapter: &str,
    path: &RepoPath,
    source: &str,
) -> Result<Vec<TestResolution>> {
    match adapter {
        "rust" => discover_rust_tests(source),
        "typescript" | "javascript" => discover_javascript_tests_for_path(adapter, path, source),
        _ => bail!("adapter {adapter} does not support test selectors"),
    }
}

/// Resolve one unique native test identity without executing the test.
#[cfg(test)]
fn resolve_test(adapter: &str, source: &str, name: &str) -> Result<TestResolution> {
    resolve_test_from_tests(&discover_tests(adapter, source)?, name)
}

/// Resolve a unique identity from one source discovery without reparsing.
#[cfg(test)]
fn resolve_test_from_tests(tests: &[TestResolution], name: &str) -> Result<TestResolution> {
    resolve_test_from_tests_with_qualifiers(tests, name, &Default::default())
}

#[cfg(test)]
fn resolve_test_from_tests_with_qualifiers(
    tests: &[TestResolution],
    name: &str,
    qualifiers: &mitase_spec_model::TestQualifiers,
) -> Result<TestResolution> {
    if name.trim().is_empty() {
        bail!("test selector must not be empty");
    }
    let name_matches = tests
        .iter()
        .filter(|test| test.identity == name)
        .collect::<Vec<_>>();
    let mut matches = name_matches;
    if let Some(line) = qualifiers.line {
        let before = matches.len();
        matches.retain(|test| test.line_start == line);
        if matches.is_empty() {
            bail!("test {name} not found at line {line}");
        }
        if before == 1 && matches.len() == before {
            bail!("line qualifier is unnecessary for test {name}");
        }
    }
    if !qualifiers.suite.is_empty() {
        let before = matches.len();
        matches.retain(|test| test.suite == qualifiers.suite);
        if matches.is_empty() {
            bail!("test {name} not found");
        }
        if matches.len() == before {
            bail!("suite qualifier is unnecessary for test {name}");
        }
    }
    if let Some(project) = &qualifiers.project {
        let before = matches.len();
        matches.retain(|test| test.project.as_ref() == Some(project));
        if matches.is_empty() {
            bail!("test {name} not found");
        }
        if matches.len() == before {
            bail!("project qualifier is unnecessary for test {name}");
        }
    }
    if let Some(harness) = &qualifiers.harness {
        let before = matches.len();
        matches.retain(|test| test.harness.as_ref() == Some(harness));
        if matches.is_empty() {
            bail!("test {name} not found");
        }
        if matches.len() == before {
            bail!("harness qualifier is unnecessary for test {name}");
        }
    }
    match matches.as_slice() {
        [] => bail!("test {name} not found"),
        [test] => Ok((*test).clone()),
        _ => bail!("test {name} is ambiguous"),
    }
}

#[cfg(test)]
fn has_test_attribute(attributes: &[syn::Attribute]) -> bool {
    attributes
        .iter()
        .any(|attribute| is_known_rust_test_attribute(attribute.path()))
}

/// Whether a test is definitely ignored under the inspected cfg context.
/// `None` means a cfg_attr condition depends on a cfg Mitase cannot establish;
/// callers must retain the test as conditional evidence rather than count it
/// as an active owner.
fn ignore_attribute_status(
    attributes: &[syn::Attribute],
    cfg: Option<&CfgContext>,
) -> Option<bool> {
    let mut unknown = false;
    for attribute in attributes {
        if attribute.path().is_ident("ignore") {
            return Some(true);
        }
        if !attribute.path().is_ident("cfg_attr") {
            continue;
        }
        let Meta::List(list) = &attribute.meta else {
            unknown = true;
            continue;
        };
        let nested = Punctuated::<Meta, Token![,]>::parse_terminated
            .parse2(list.tokens.clone())
            .unwrap_or_default();
        let mut nested = nested.iter();
        let Some(condition) = nested.next() else {
            unknown = true;
            continue;
        };
        let conditional_attributes = nested.collect::<Vec<_>>();
        match cfg.and_then(|cfg| cfg_eval_known(condition, cfg)) {
            Some(false) => {}
            Some(true) => {
                for meta in conditional_attributes {
                    match meta_ignore_status(meta, cfg) {
                        Some(true) => return Some(true),
                        Some(false) => {}
                        None => unknown = true,
                    }
                }
            }
            None => {
                if conditional_attributes.iter().copied().any(meta_may_ignore) {
                    unknown = true;
                }
            }
        }
    }
    if unknown { None } else { Some(false) }
}

fn meta_may_ignore(meta: &Meta) -> bool {
    if meta.path().is_ident("ignore") {
        return true;
    }
    if !meta.path().is_ident("cfg_attr") {
        return false;
    }
    let Meta::List(list) = meta else {
        return false;
    };
    Punctuated::<Meta, Token![,]>::parse_terminated
        .parse2(list.tokens.clone())
        .unwrap_or_default()
        .iter()
        .any(meta_may_ignore)
}

fn meta_ignore_status(meta: &Meta, cfg: Option<&CfgContext>) -> Option<bool> {
    if meta.path().is_ident("ignore") {
        return Some(true);
    }
    let Meta::List(list) = meta else {
        return Some(false);
    };
    if !list.path.is_ident("cfg_attr") {
        return Some(false);
    }
    let nested = Punctuated::<Meta, Token![,]>::parse_terminated
        .parse2(list.tokens.clone())
        .unwrap_or_default();
    let mut nested = nested.iter();
    let condition = nested.next()?;
    let conditional_attributes = nested.collect::<Vec<_>>();
    match cfg.and_then(|cfg| cfg_eval_known(condition, cfg)) {
        Some(false) => Some(false),
        Some(true) => {
            let mut unknown = false;
            for nested in conditional_attributes {
                match meta_ignore_status(nested, cfg) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => unknown = true,
                }
            }
            if unknown { None } else { Some(false) }
        }
        None if conditional_attributes.iter().copied().any(meta_may_ignore) => None,
        None => Some(false),
    }
}

fn test_reachability(
    active: Option<bool>,
    ignored: Option<bool>,
    profile: &str,
    attributes: &[String],
) -> ArtifactReachability {
    match (active, ignored) {
        (Some(false), _) | (_, Some(true)) => ArtifactReachability::Inactive,
        (Some(true), Some(false)) => ArtifactReachability::Active,
        _ => ArtifactReachability::Conditional {
            profile: if attributes.is_empty() {
                profile.to_owned()
            } else {
                attributes.join(",")
            },
        },
    }
}

#[cfg(test)]
fn discover_rust_tests(source: &str) -> Result<Vec<TestResolution>> {
    let syntax = syn::parse_file(source)?;
    let offsets = line_offsets(source);
    struct Visitor<'a> {
        source: &'a str,
        offsets: Vec<usize>,
        modules: Vec<String>,
        tests: Vec<TestResolution>,
    }

    impl<'ast> Visit<'ast> for Visitor<'_> {
        fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
            self.modules.push(item.ident.to_string());
            syn::visit::visit_item_mod(self, item);
            self.modules.pop();
        }

        fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
            if !has_test_attribute(&item.attrs)
                || ignore_attribute_status(&item.attrs, None) == Some(true)
            {
                return;
            }
            let start = item.span().start();
            let end = item.span().end();
            let byte_start = line_column_to_byte(self.source, &self.offsets, start);
            let byte_end = line_column_to_byte(self.source, &self.offsets, end);
            let identity = self
                .modules
                .iter()
                .chain(std::iter::once(&item.sig.ident.to_string()))
                .cloned()
                .collect::<Vec<_>>()
                .join("::");
            self.tests.push(TestResolution {
                identity,
                suite: Vec::new(),
                provider: "rust".into(),
                project: None,
                harness: None,
                byte_start,
                byte_end,
                line_start: start.line.max(1),
                line_end: end.line.max(start.line.max(1)),
            });
        }
    }

    let mut visitor = Visitor {
        source,
        offsets,
        modules: Vec::new(),
        tests: Vec::new(),
    };
    visitor.visit_file(&syntax);
    Ok(visitor.tests)
}

#[cfg(test)]
fn discover_javascript_tests(adapter: &str, source: &str) -> Result<Vec<TestResolution>> {
    discover_javascript_tests_with_language(adapter, source, false)
}

#[cfg(test)]
fn discover_javascript_tests_for_path(
    adapter: &str,
    path: &RepoPath,
    source: &str,
) -> Result<Vec<TestResolution>> {
    let tsx = javascript_test_uses_tsx(adapter, path);
    discover_javascript_tests_with_language(adapter, source, tsx)
}

fn package_manifest_for_path(root: &Path, path: &RepoPath) -> Option<(PathBuf, serde_json::Value)> {
    let mut directory = path.as_path().parent()?;
    loop {
        let manifest = root.join(directory).join("package.json");
        if manifest.is_file() {
            let value = serde_json::from_slice(&fs::read(manifest).ok()?).ok()?;
            return Some((directory.to_path_buf(), value));
        }
        if directory.as_os_str().is_empty() {
            break;
        }
        directory = directory.parent().unwrap_or_else(|| Path::new(""));
    }
    None
}

fn javascript_project_for_path(root: &Path, path: &RepoPath, provider: &str) -> Option<RepoPath> {
    let directory = path.as_path().parent()?;
    let config_name = if provider == "deno" {
        "deno.json"
    } else {
        "package.json"
    };
    let mut candidate = directory;
    loop {
        let config = root.join(candidate).join(config_name);
        if config.is_file() {
            let relative = config.strip_prefix(root).ok()?;
            return RepoPath::from_path(relative).ok();
        }
        if candidate.as_os_str().is_empty() {
            break;
        }
        candidate = candidate.parent().unwrap_or_else(|| Path::new(""));
    }
    None
}

fn package_has_dependency(package: &serde_json::Value, name: &str) -> bool {
    ["dependencies", "devDependencies", "peerDependencies"]
        .into_iter()
        .any(|section| package[section].get(name).is_some())
}

fn package_test_script(package: &serde_json::Value) -> Option<&str> {
    package["scripts"]["test"].as_str()
}

fn direct_runner_tokens(script: &str) -> Option<Vec<String>> {
    if script.chars().any(|character| {
        matches!(
            character,
            ';' | '|' | '&' | '<' | '>' | '`' | '$' | '\n' | '\r'
        )
    }) {
        return None;
    }
    let mut tokens = script
        .split_ascii_whitespace()
        .map(|token| {
            token
                .trim_matches(|character| character == '\'' || character == '"')
                .to_owned()
        })
        .collect::<Vec<_>>();
    while tokens
        .first()
        .is_some_and(|token| token.contains('=') && !token.starts_with('-'))
    {
        tokens.remove(0);
    }
    (!tokens.is_empty()).then_some(tokens)
}

fn runner_command_start(tokens: &[String]) -> Option<usize> {
    Some(match tokens.first().map(String::as_str) {
        Some("npx" | "bunx") => 1,
        Some("pnpm" | "yarn") if tokens.get(1).is_some_and(|token| token == "exec") => 2,
        Some(_) => 0,
        None => return None,
    })
}

fn direct_vitest_script(tokens: &[String]) -> bool {
    let Some(start) = runner_command_start(tokens) else {
        return false;
    };
    tokens.get(start).is_some_and(|token| token == "vitest")
        && tokens.len() == start + 2
        && tokens[start + 1] == "run"
}

fn script_runs_node_test(script: &str, relative_path: &str) -> Option<bool> {
    let tokens = direct_runner_tokens(script)?;
    let option_end = tokens.iter().position(|token| token == "--");
    let option_limit = option_end.unwrap_or(tokens.len());
    let file_is_node_argument = tokens
        .iter()
        .position(|token| token == relative_path)
        .is_some_and(|position| option_end.is_none_or(|option_end| position < option_end));
    let recognized = matches!(
        tokens.first().map(String::as_str),
        Some("node" | "node.exe")
    ) && tokens[..option_limit].iter().any(|token| token == "--test")
        && file_is_node_argument
        && !tokens[..option_limit].iter().any(|token| {
            token.starts_with("--test-name-pattern") || token.starts_with("--test-skip-pattern")
        });
    recognized.then(|| {
        tokens[..option_limit]
            .iter()
            .any(|token| token == "--test-only")
    })
}

fn is_test_file_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.contains(".test.") || name.contains(".spec."))
}

fn has_config_in_ancestors(root: &Path, package_root: &Path, names: &[&str]) -> bool {
    let mut directory = package_root;
    loop {
        if names
            .iter()
            .any(|name| root.join(directory).join(name).is_file())
        {
            return true;
        }
        if directory.as_os_str().is_empty() {
            break;
        }
        directory = directory.parent().unwrap_or_else(|| Path::new(""));
    }
    false
}

fn configured_javascript_test_frameworks(
    context: &InventoryContext,
    path: &RepoPath,
) -> BTreeSet<JavaScriptTestFramework> {
    let mut frameworks = BTreeSet::new();
    let source_path = path.as_path();
    let Some((package_root, package)) = package_manifest_for_path(&context.workspace_root, path)
    else {
        return deno_test_framework(&context.workspace_root, source_path);
    };
    let relative_path = source_path
        .strip_prefix(&package_root)
        .unwrap_or(source_path)
        .to_string_lossy()
        .replace('\\', "/");
    let script = package_test_script(&package).unwrap_or_default();

    let vitest_configs = [
        "vitest.config.js",
        "vitest.config.mjs",
        "vitest.config.cjs",
        "vitest.config.ts",
        "vitest.config.mts",
        "vitest.config.cts",
        "vitest.workspace.js",
        "vitest.workspace.mjs",
        "vitest.workspace.cjs",
        "vitest.workspace.ts",
        "vitest.workspace.mts",
        "vitest.workspace.cts",
        "vite.config.js",
        "vite.config.mjs",
        "vite.config.cjs",
        "vite.config.ts",
        "vite.config.mts",
        "vite.config.cts",
    ];
    let script_tokens = direct_runner_tokens(script).unwrap_or_default();
    if package_has_dependency(&package, "vitest")
        && direct_vitest_script(&script_tokens)
        && !has_config_in_ancestors(&context.workspace_root, &package_root, &vitest_configs)
        && is_test_file_name(source_path)
    {
        frameworks.insert(JavaScriptTestFramework::Vitest);
    }

    if let Some(test_only) = script_runs_node_test(script, &relative_path) {
        frameworks.insert(JavaScriptTestFramework::Node);
        if test_only {
            frameworks.insert(JavaScriptTestFramework::NodeTestOnly);
        }
    }

    let playwright_configs = [
        "playwright.config.js",
        "playwright.config.mjs",
        "playwright.config.cjs",
        "playwright.config.ts",
        "playwright.config.mts",
        "playwright.config.cts",
    ];
    let test_directory =
        relative_path.starts_with("tests/") || relative_path.starts_with("tests\\");
    if (package_has_dependency(&package, "@playwright/test")
        || package_has_dependency(&package, "playwright"))
        && runner_command_start(&script_tokens).is_some_and(|start| {
            script_tokens
                .get(start)
                .is_some_and(|token| token == "playwright")
                && script_tokens
                    .get(start + 1)
                    .is_some_and(|token| token == "test")
                && script_tokens.len() == start + 2
        })
        && test_directory
        && is_test_file_name(source_path)
        && !has_config_in_ancestors(&context.workspace_root, &package_root, &playwright_configs)
    {
        frameworks.insert(JavaScriptTestFramework::Playwright);
    }

    frameworks.extend(deno_test_framework(&context.workspace_root, source_path));
    frameworks
}

fn deno_test_framework(root: &Path, path: &Path) -> BTreeSet<JavaScriptTestFramework> {
    let mut directory = path.parent().unwrap_or_else(|| Path::new(""));
    loop {
        let json = root.join(directory).join("deno.json");
        let jsonc = root.join(directory).join("deno.jsonc");
        if json.is_file() && jsonc.is_file() {
            return BTreeSet::new();
        }
        let config = if json.is_file() {
            json
        } else if jsonc.is_file() {
            jsonc
        } else {
            if directory.as_os_str().is_empty() {
                break;
            }
            directory = directory.parent().unwrap_or_else(|| Path::new(""));
            continue;
        };
        let Ok(contents) = fs::read_to_string(&config) else {
            return BTreeSet::new();
        };
        let Ok(value) = parse_deno_jsonc(&contents) else {
            return BTreeSet::new();
        };
        let Some(task) = value["tasks"]["test"].as_str() else {
            if directory.as_os_str().is_empty() {
                break;
            }
            directory = directory.parent().unwrap_or_else(|| Path::new(""));
            continue;
        };
        let relative_path = path
            .strip_prefix(directory)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let default_test_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("_test.ts") || name.contains(".test."));
        if deno_test_task_matches(task, &relative_path, default_test_name) {
            return BTreeSet::from([JavaScriptTestFramework::Deno]);
        }
        if directory.as_os_str().is_empty() {
            break;
        }
        directory = directory.parent().unwrap_or_else(|| Path::new(""));
    }
    BTreeSet::new()
}

fn deno_test_task_matches(task: &str, relative_path: &str, default_test_name: bool) -> bool {
    let Some(commands) = split_safe_shell_and(task) else {
        return false;
    };
    commands.into_iter().any(|command| {
        let Some(tokens) = direct_runner_tokens(command) else {
            return false;
        };
        if tokens.len() < 2 || tokens[0] != "deno" || tokens[1] != "test" {
            return false;
        }
        let mut targets = Vec::new();
        let mut index = 2;
        while index < tokens.len() {
            let token = tokens[index].as_str();
            if token == "-A" || token == "--allow-all" || token == "--no-check" {
                index += 1;
            } else if token == "--config" {
                // The config itself must be collected by the external
                // inventory; consuming its path here only avoids mistaking
                // it for a positional test selection.
                if index + 1 >= tokens.len() {
                    return false;
                }
                index += 2;
            } else if token.starts_with('-') {
                return false;
            } else {
                targets.push(token);
                index += 1;
            }
        }
        if targets.is_empty() {
            return default_test_name;
        }
        targets.iter().any(|target| {
            GlobBuilder::new(target)
                .literal_separator(true)
                .build()
                .ok()
                .is_some_and(|glob| glob.compile_matcher().is_match(relative_path))
        })
    })
}

fn split_safe_shell_and(command: &str) -> Option<Vec<&str>> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    let bytes = command.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let character = bytes[index] as char;
        if escaped {
            escaped = false;
            index += 1;
            continue;
        }
        if character == '\\' && quote != Some('\'') {
            escaped = true;
            index += 1;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            }
            index += 1;
            continue;
        }
        if matches!(character, '\'' | '"') {
            quote = Some(character);
            index += 1;
            continue;
        }
        if matches!(character, ';' | '|' | '<' | '>' | '`' | '$' | '\n' | '\r') {
            return None;
        }
        if character == '&' && bytes.get(index + 1) == Some(&b'&') {
            let segment = command[start..index].trim();
            if segment.is_empty() {
                return None;
            }
            result.push(segment);
            index += 2;
            start = index;
            continue;
        }
        index += 1;
    }
    if escaped || quote.is_some() {
        return None;
    }
    let tail = command[start..].trim();
    if tail.is_empty() {
        return None;
    }
    result.push(tail);
    Some(result)
}

fn parse_deno_jsonc(source: &str) -> Result<serde_json::Value> {
    let mut uncommented = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut quoted = false;
    let mut escaped = false;
    while let Some(character) = chars.next() {
        if quoted {
            uncommented.push(character);
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                quoted = false;
            }
            continue;
        }
        if character == '"' {
            quoted = true;
            uncommented.push(character);
        } else if character == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for comment_character in chars.by_ref() {
                if matches!(comment_character, '\n' | '\r') {
                    uncommented.push(comment_character);
                    break;
                }
            }
        } else if character == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut previous = '\0';
            let mut closed = false;
            for comment_character in chars.by_ref() {
                if matches!(comment_character, '\n' | '\r') {
                    uncommented.push(comment_character);
                }
                if previous == '*' && comment_character == '/' {
                    closed = true;
                    break;
                }
                previous = comment_character;
            }
            if !closed {
                bail!("unterminated JSONC block comment");
            }
        } else {
            uncommented.push(character);
        }
    }
    let mut without_trailing_commas = String::with_capacity(uncommented.len());
    let mut chars = uncommented.chars().peekable();
    quoted = false;
    escaped = false;
    while let Some(character) = chars.next() {
        if quoted {
            without_trailing_commas.push(character);
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                quoted = false;
            }
            continue;
        }
        if character == '"' {
            quoted = true;
            without_trailing_commas.push(character);
        } else if character == ',' {
            let mut remaining = chars.clone();
            let next = remaining.find(|next| !next.is_whitespace());
            if !matches!(next, Some('}' | ']')) {
                without_trailing_commas.push(character);
            }
        } else {
            without_trailing_commas.push(character);
        }
    }
    serde_json::from_str(&without_trailing_commas).context("parse deno.jsonc")
}

fn javascript_test_uses_tsx(adapter: &str, path: &RepoPath) -> bool {
    let path = path.to_string_lossy();
    matches!(
        (
            adapter,
            path.rsplit_once('.').map(|(_, extension)| extension)
        ),
        ("javascript" | "typescript", Some("jsx" | "tsx"))
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum JavaScriptTestFramework {
    Deno,
    Node,
    NodeTestOnly,
    Playwright,
    Vitest,
}

impl JavaScriptTestFramework {
    fn id(self) -> &'static str {
        match self {
            Self::Deno => "deno",
            Self::Node => "node:test",
            Self::NodeTestOnly => "node:test",
            Self::Playwright => "playwright",
            Self::Vitest => "vitest",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DenoTestModifier {
    Test,
    Only,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JavaScriptTestBindingKind {
    Test,
    Suite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct JavaScriptTestBinding {
    framework: JavaScriptTestFramework,
    kind: JavaScriptTestBindingKind,
}

#[derive(Default)]
struct JavaScriptTestImports {
    bindings: BTreeMap<String, JavaScriptTestBinding>,
    invalid: BTreeSet<String>,
    import_identifier_ranges: BTreeSet<(usize, usize)>,
}

fn javascript_imported_test_functions(root: Node<'_>, source: &str) -> JavaScriptTestImports {
    let mut imports = JavaScriptTestImports::default();
    for statement in root
        .named_children(&mut root.walk())
        .filter(|child| child.kind() == "import_statement")
    {
        let Some(module) = statement.child_by_field_name("source") else {
            continue;
        };
        if javascript_import_is_type_only(statement, module.start_byte(), source) {
            continue;
        }
        let Ok(module) = javascript_string_value(&source[module.byte_range()]) else {
            continue;
        };
        let framework = match module.as_str() {
            "node:test" => JavaScriptTestFramework::Node,
            "vitest" => JavaScriptTestFramework::Vitest,
            "@playwright/test" | "playwright/test" => JavaScriptTestFramework::Playwright,
            _ => continue,
        };
        let Some(clause) = statement
            .named_children(&mut statement.walk())
            .find(|child| child.kind() == "import_clause")
        else {
            continue;
        };
        for import in clause.named_children(&mut clause.walk()) {
            if import.kind() == "identifier" {
                if framework == JavaScriptTestFramework::Node {
                    let local = source[import.byte_range()].to_owned();
                    imports
                        .import_identifier_ranges
                        .insert((import.start_byte(), import.end_byte()));
                    insert_javascript_test_binding(
                        &mut imports,
                        local,
                        JavaScriptTestBinding {
                            framework,
                            kind: JavaScriptTestBindingKind::Test,
                        },
                    );
                }
                continue;
            }
            if import.kind() != "named_imports" {
                continue;
            }
            for specifier in import.named_children(&mut import.walk()) {
                if specifier.kind() != "import_specifier" {
                    continue;
                }
                let Some(name) = specifier
                    .child_by_field_name("name")
                    .or_else(|| specifier.named_child(0))
                else {
                    continue;
                };
                if javascript_import_specifier_is_type_only(specifier, name, source) {
                    continue;
                }
                let imported_name = &source[name.byte_range()];
                let kind = match framework {
                    JavaScriptTestFramework::Node if matches!(imported_name, "test" | "it") => {
                        Some(JavaScriptTestBindingKind::Test)
                    }
                    JavaScriptTestFramework::Node
                        if matches!(imported_name, "describe" | "suite") =>
                    {
                        Some(JavaScriptTestBindingKind::Suite)
                    }
                    JavaScriptTestFramework::Vitest if matches!(imported_name, "test" | "it") => {
                        Some(JavaScriptTestBindingKind::Test)
                    }
                    JavaScriptTestFramework::Vitest
                        if matches!(imported_name, "describe" | "suite") =>
                    {
                        Some(JavaScriptTestBindingKind::Suite)
                    }
                    JavaScriptTestFramework::Playwright if imported_name == "test" => {
                        Some(JavaScriptTestBindingKind::Test)
                    }
                    JavaScriptTestFramework::Playwright if imported_name == "describe" => {
                        Some(JavaScriptTestBindingKind::Suite)
                    }
                    JavaScriptTestFramework::Deno
                    | JavaScriptTestFramework::Node
                    | JavaScriptTestFramework::NodeTestOnly
                    | JavaScriptTestFramework::Vitest
                    | JavaScriptTestFramework::Playwright => None,
                };
                let Some(kind) = kind else {
                    continue;
                };
                let local = specifier
                    .child_by_field_name("alias")
                    .or_else(|| specifier.named_child(1))
                    .unwrap_or(name);
                imports
                    .import_identifier_ranges
                    .insert((name.start_byte(), name.end_byte()));
                imports
                    .import_identifier_ranges
                    .insert((local.start_byte(), local.end_byte()));
                insert_javascript_test_binding(
                    &mut imports,
                    source[local.byte_range()].to_owned(),
                    JavaScriptTestBinding { framework, kind },
                );
            }
        }
    }
    imports
}

fn javascript_next_token(source: &str, mut offset: usize, end: usize) -> Option<(&str, usize)> {
    let bytes = source.as_bytes();
    loop {
        while offset < end {
            let character = source[offset..end].chars().next()?;
            if !character.is_whitespace() {
                break;
            }
            offset += character.len_utf8();
        }
        if offset + 1 < end && bytes[offset] == b'/' && bytes[offset + 1] == b'/' {
            offset += 2;
            while offset < end && !matches!(bytes[offset], b'\n' | b'\r') {
                offset += 1;
            }
            continue;
        }
        if offset + 1 < end && bytes[offset] == b'/' && bytes[offset + 1] == b'*' {
            let relative_end = source[offset + 2..end].find("*/")?;
            offset += relative_end + 4;
            continue;
        }
        break;
    }
    if offset >= end {
        return None;
    }
    let start = offset;
    let character = source[offset..end].chars().next()?;
    if character.is_alphanumeric() || matches!(character, '_' | '$') {
        offset += character.len_utf8();
        while offset < end {
            let character = source[offset..end].chars().next()?;
            if !(character.is_alphanumeric() || matches!(character, '_' | '$')) {
                break;
            }
            offset += character.len_utf8();
        }
    } else {
        offset += character.len_utf8();
    }
    Some((&source[start..offset], offset))
}

fn javascript_import_is_type_only(statement: Node<'_>, source_end: usize, source: &str) -> bool {
    let start = statement.start_byte();
    let Some((keyword, after_keyword)) = javascript_next_token(source, start, source_end) else {
        return false;
    };
    if keyword != "import" {
        return false;
    }
    let Some((modifier, after_modifier)) = javascript_next_token(source, after_keyword, source_end)
    else {
        return false;
    };
    if modifier != "type" {
        return false;
    }
    let Some((next, _)) = javascript_next_token(source, after_modifier, source_end) else {
        return false;
    };
    !matches!(next, "from" | ",")
}

fn javascript_import_specifier_is_type_only(
    specifier: Node<'_>,
    name: Node<'_>,
    source: &str,
) -> bool {
    javascript_next_token(source, specifier.start_byte(), name.start_byte())
        .is_some_and(|(modifier, _)| modifier == "type")
}

fn insert_javascript_test_binding(
    imports: &mut JavaScriptTestImports,
    local: String,
    binding: JavaScriptTestBinding,
) {
    if imports.bindings.insert(local.clone(), binding).is_some() {
        imports.invalid.insert(local);
    }
}

fn javascript_member_call<'tree, 'source>(
    function: Node<'tree>,
    source: &'source str,
) -> Option<(Node<'tree>, &'source str)> {
    if function.kind() != "member_expression" {
        return None;
    }
    let object = function.child_by_field_name("object")?;
    let property = function.child_by_field_name("property")?;
    Some((object, &source[property.byte_range()]))
}

fn javascript_imported_call_binding<'a>(
    function: Node<'_>,
    source: &str,
    bindings: &'a BTreeMap<String, JavaScriptTestBinding>,
) -> Option<(&'a JavaScriptTestBinding, Vec<String>)> {
    fn resolve<'a>(
        node: Node<'_>,
        source: &str,
        bindings: &'a BTreeMap<String, JavaScriptTestBinding>,
        properties: &mut Vec<String>,
    ) -> Option<&'a JavaScriptTestBinding> {
        if node.kind() == "identifier" {
            return bindings.get(&source[node.byte_range()]);
        }
        if node.kind() != "member_expression" {
            return None;
        }
        let object = node.child_by_field_name("object")?;
        let property = node.child_by_field_name("property")?;
        let binding = resolve(object, source, bindings, properties)?;
        properties.push(source[property.byte_range()].to_owned());
        Some(binding)
    }

    let mut properties = Vec::new();
    let binding = resolve(function, source, bindings, &mut properties)?;
    Some((binding, properties))
}

fn identifier_is_known_harness_call(identifier: Node<'_>, source: &str) -> bool {
    let mut current = identifier;
    let mut properties = Vec::new();
    loop {
        let Some(parent) = current.parent() else {
            return false;
        };
        if parent.kind() == "member_expression"
            && parent
                .child_by_field_name("object")
                .is_some_and(|object| object.id() == current.id())
        {
            let Some(property) = parent.child_by_field_name("property") else {
                return false;
            };
            properties.push(&source[property.byte_range()]);
            current = parent;
            continue;
        }
        if parent.kind() == "call_expression"
            && parent
                .child_by_field_name("function")
                .is_some_and(|function| function.id() == current.id())
        {
            return properties.iter().all(|property| {
                matches!(
                    *property,
                    "describe"
                        | "skip"
                        | "only"
                        | "todo"
                        | "concurrent"
                        | "sequential"
                        | "fails"
                        | "each"
                )
            });
        }
        return false;
    }
}

fn javascript_import_binding_uses_are_unambiguous(
    root: Node<'_>,
    source: &str,
    imports: &JavaScriptTestImports,
) -> BTreeSet<String> {
    fn visit(
        node: Node<'_>,
        source: &str,
        imports: &JavaScriptTestImports,
        invalid: &mut BTreeSet<String>,
    ) {
        if node.kind() == "identifier" {
            let name = &source[node.byte_range()];
            if imports.bindings.contains_key(name)
                && !imports
                    .import_identifier_ranges
                    .contains(&(node.start_byte(), node.end_byte()))
                && !identifier_is_known_harness_call(node, source)
            {
                invalid.insert(name.to_owned());
            }
        }
        for child in node.named_children(&mut node.walk()) {
            visit(child, source, imports, invalid);
        }
    }

    let mut invalid = imports.invalid.clone();
    visit(root, source, imports, &mut invalid);
    imports
        .bindings
        .keys()
        .filter(|name| !invalid.contains(*name))
        .cloned()
        .collect()
}

fn is_javascript_skip_call(
    function: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, JavaScriptTestBinding>,
) -> bool {
    if function.kind() == "identifier" {
        return matches!(
            &source[function.byte_range()],
            "xdescribe" | "xsuite" | "xcontext" | "xit" | "xtest"
        );
    }
    javascript_imported_call_binding(function, source, bindings).is_some_and(|(_, properties)| {
        properties
            .last()
            .is_some_and(|property| matches!(property.as_str(), "skip" | "todo"))
    }) || javascript_member_call(function, source).is_some_and(|(object, property)| {
        matches!(property, "skip" | "todo")
            && matches!(
                &source[object.byte_range()],
                "describe" | "suite" | "context" | "it" | "test"
            )
    })
}

fn is_javascript_focus_call(
    function: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, JavaScriptTestBinding>,
) -> bool {
    javascript_imported_call_binding(function, source, bindings)
        .is_some_and(|(_, properties)| properties.last().is_some_and(|property| property == "only"))
}

fn is_javascript_suite_call(
    function: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, JavaScriptTestBinding>,
) -> bool {
    javascript_imported_call_binding(function, source, bindings).is_some_and(
        |(binding, properties)| {
            (binding.kind == JavaScriptTestBindingKind::Suite
                && (properties.is_empty() || properties.as_slice() == ["only"]))
                || (binding.framework == JavaScriptTestFramework::Playwright
                    && binding.kind == JavaScriptTestBindingKind::Test
                    && (properties.as_slice() == ["describe"]
                        || properties.as_slice() == ["describe", "only"]))
        },
    )
}

fn deno_global_test_call_sites(root: Node<'_>, source: &str) -> BTreeSet<usize> {
    fn is_function_scope(kind: &str) -> bool {
        matches!(
            kind,
            "function_declaration"
                | "function_expression"
                | "arrow_function"
                | "generator_function_declaration"
                | "method_definition"
        )
    }

    fn is_lexical_scope(kind: &str) -> bool {
        matches!(
            kind,
            "program"
                | "statement_block"
                | "for_statement"
                | "for_in_statement"
                | "switch_body"
                | "catch_clause"
        ) || is_function_scope(kind)
    }

    fn nearest_scope<'tree>(
        node: Node<'tree>,
        accepts: impl Fn(&str) -> bool,
    ) -> Option<Node<'tree>> {
        let mut current = node.parent();
        while let Some(candidate) = current {
            if accepts(candidate.kind()) {
                return Some(candidate);
            }
            current = candidate.parent();
        }
        None
    }

    fn binding_pattern_contains_deno(node: Node<'_>, source: &str) -> bool {
        (node.kind() == "identifier" && &source[node.byte_range()] == "Deno")
            || node
                .named_children(&mut node.walk())
                .any(|child| binding_pattern_contains_deno(child, source))
    }

    fn import_binds_deno(node: Node<'_>, source: &str) -> bool {
        node.kind() == "import_statement"
            && node
                .named_children(&mut node.walk())
                .filter(|child| child.kind() == "import_clause")
                .any(|clause| binding_pattern_contains_deno(clause, source))
    }

    fn shadows_deno<'tree>(call_site: Node<'tree>, bindings: &[Node<'tree>]) -> bool {
        bindings.iter().any(|scope| {
            let mut current = Some(call_site);
            while let Some(node) = current {
                if node.id() == scope.id() {
                    return true;
                }
                current = node.parent();
            }
            false
        })
    }

    fn visit<'tree>(
        node: Node<'tree>,
        source: &str,
        bindings: &mut Vec<Node<'tree>>,
        call_sites: &mut Vec<(usize, Node<'tree>)>,
    ) {
        if is_function_scope(node.kind())
            && node
                .child_by_field_name("parameters")
                .is_some_and(|parameters| binding_pattern_contains_deno(parameters, source))
        {
            bindings.push(node);
        }
        if node.kind() == "catch_clause"
            && node
                .child_by_field_name("parameter")
                .is_some_and(|parameter| binding_pattern_contains_deno(parameter, source))
        {
            bindings.push(node);
        }
        if node.kind() == "variable_declarator"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| binding_pattern_contains_deno(name, source))
        {
            let declaration = node.parent();
            let is_var = declaration.is_some_and(|parent| parent.kind() == "variable_declaration");
            if let Some(scope) = nearest_scope(node, |kind| {
                if is_var {
                    kind == "program" || is_function_scope(kind)
                } else {
                    is_lexical_scope(kind)
                }
            }) {
                bindings.push(scope);
            }
        }
        if matches!(node.kind(), "function_declaration" | "class_declaration")
            && node
                .child_by_field_name("name")
                .is_some_and(|name| binding_pattern_contains_deno(name, source))
            && let Some(scope) = nearest_scope(node, is_lexical_scope)
        {
            bindings.push(scope);
        }
        if import_binds_deno(node, source)
            && let Some(scope) = nearest_scope(node, |kind| kind == "program")
        {
            bindings.push(scope);
        }
        if node.kind() == "call_expression"
            && let Some(function) = node.child_by_field_name("function")
            && deno_test_modifier(function, source).is_some()
            && let Some((object, _)) = javascript_member_call(function, source)
        {
            let mut deno_object = object;
            while deno_object.kind() == "member_expression" {
                let Some(parent) = deno_object.child_by_field_name("object") else {
                    break;
                };
                deno_object = parent;
            }
            if deno_object.kind() == "identifier" && &source[deno_object.byte_range()] == "Deno" {
                call_sites.push((node.start_byte(), deno_object));
            }
        }
        for child in node.named_children(&mut node.walk()) {
            visit(child, source, bindings, call_sites);
        }
    }

    let mut bindings = Vec::new();
    let mut call_sites = Vec::new();
    visit(root, source, &mut bindings, &mut call_sites);
    call_sites
        .into_iter()
        .filter_map(|(call_site, deno_object)| {
            (!shadows_deno(deno_object, &bindings)).then_some(call_site)
        })
        .collect()
}

fn javascript_object_boolean_property(
    object: Node<'_>,
    source: &str,
    name: &str,
    strings_are_true: bool,
) -> Option<Option<bool>> {
    if object.kind() != "object" {
        return None;
    }
    let mut found = None;
    let mut has_spread = false;
    for property in object.named_children(&mut object.walk()) {
        if matches!(property.kind(), "spread_element" | "spread_property") {
            has_spread = true;
            continue;
        }
        let (key, value) = if property.kind() == "pair" {
            (
                property
                    .child_by_field_name("key")
                    .or_else(|| property.named_child(0)),
                property
                    .child_by_field_name("value")
                    .or_else(|| property.named_child(1)),
            )
        } else if property.kind() == "shorthand_property_identifier" {
            (Some(property), None)
        } else if property.kind() == "method_definition" {
            (property.child_by_field_name("name"), None)
        } else {
            has_spread = true;
            continue;
        };
        let Some(key) = key else {
            continue;
        };
        if key.kind() == "computed_property_name" {
            has_spread = true;
            continue;
        }
        if javascript_static_property_name(key, source).as_deref() != Some(name) {
            continue;
        }
        if found.is_some() {
            return Some(None);
        }
        let value = value.and_then(|value| match &source[value.byte_range()] {
            "true" => Some(true),
            "false" => Some(false),
            _ if strings_are_true && value.kind() == "string" => Some(true),
            _ => None,
        });
        found = Some(value);
    }
    if has_spread { Some(None) } else { found }
}

fn javascript_static_property_name(key: Node<'_>, source: &str) -> Option<String> {
    match key.kind() {
        "identifier" | "property_identifier" | "shorthand_property_identifier" => {
            Some(source[key.byte_range()].to_owned())
        }
        "string" => javascript_string_value(&source[key.byte_range()]).ok(),
        _ => None,
    }
}

fn javascript_object_property_value<'tree>(
    object: Node<'tree>,
    source: &str,
    name: &str,
) -> Option<Node<'tree>> {
    let mut value = None;
    for property in object.named_children(&mut object.walk()) {
        let (key, property_value) = match property.kind() {
            "pair" => (
                property
                    .child_by_field_name("key")
                    .or_else(|| property.named_child(0)),
                property
                    .child_by_field_name("value")
                    .or_else(|| property.named_child(1)),
            ),
            "method_definition" => (property.child_by_field_name("name"), Some(property)),
            _ => continue,
        };
        if key.is_some_and(|key| key.kind() == "computed_property_name") {
            return None;
        }
        if key.is_some_and(|key| {
            javascript_static_property_name(key, source).as_deref() == Some(name)
        }) {
            if value.is_some() {
                return None;
            }
            value = property_value;
        }
    }
    value
}

fn deno_test_callback(body: Node<'_>, source: &str) -> bool {
    match body.kind() {
        "arrow_function" | "function_expression" => true,
        "method_definition" => {
            let Some(name) = body.child_by_field_name("name") else {
                return false;
            };
            let prefix = &source[body.start_byte()..name.start_byte()];
            !javascript_next_token(prefix, 0, prefix.len())
                .is_some_and(|(modifier, _)| matches!(modifier, "get" | "set"))
        }
        _ => false,
    }
}

fn deno_test_options(options: Node<'_>, source: &str) -> (bool, bool, bool) {
    let ignore = javascript_object_boolean_property(options, source, "ignore", false);
    let only = javascript_object_boolean_property(options, source, "only", false);
    (
        matches!(ignore, Some(Some(true)) | Some(None)),
        only == Some(Some(true)),
        matches!(only, Some(None)),
    )
}

fn deno_test_definition<'tree>(
    call: Node<'tree>,
    source: &str,
    modifier: DenoTestModifier,
) -> Option<(Node<'tree>, bool, bool, bool)> {
    let arguments = call.child_by_field_name("arguments")?;
    let first_argument = arguments.named_child(0)?;
    let (name, (ignored_or_unknown, focused, focus_unknown)) = if first_argument.kind() == "string"
    {
        let second_argument = arguments.named_child(1)?;
        if matches!(
            second_argument.kind(),
            "arrow_function" | "function_expression"
        ) {
            if arguments.named_child(2).is_some() {
                return None;
            }
            (first_argument, (false, false, false))
        } else if modifier != DenoTestModifier::Test && second_argument.kind() == "object" {
            let callback = arguments.named_child(2)?;
            if !deno_test_callback(callback, source) || arguments.named_child(3).is_some() {
                return None;
            }
            (first_argument, deno_test_options(second_argument, source))
        } else {
            return None;
        }
    } else if first_argument.kind() == "object" {
        if arguments.named_child(1).is_some() {
            return None;
        }
        let name = javascript_object_property_value(first_argument, source, "name")?;
        let body = javascript_object_property_value(first_argument, source, "fn")?;
        if name.kind() != "string" || !deno_test_callback(body, source) {
            return None;
        }
        (name, deno_test_options(first_argument, source))
    } else {
        return None;
    };
    let ignored_or_unknown = ignored_or_unknown || modifier == DenoTestModifier::Ignore;
    let focused = focused || modifier == DenoTestModifier::Only;
    Some((name, ignored_or_unknown, focused, focus_unknown))
}

fn javascript_test_options(call: Node<'_>, source: &str) -> (bool, bool, bool) {
    let option_argument = call
        .child_by_field_name("arguments")
        .and_then(|arguments| arguments.named_child(1));
    let Some(option_argument) = option_argument else {
        return (false, false, false);
    };
    if matches!(
        option_argument.kind(),
        "arrow_function" | "function_expression"
    ) {
        return (false, false, false);
    }
    if option_argument.kind() != "object" {
        // node:test accepts options before the test body. If that object is
        // not literal, its skip/todo/focus state is unknown.
        return (true, false, true);
    }
    let options = option_argument;
    let skip = javascript_object_boolean_property(options, source, "skip", true);
    let todo = javascript_object_boolean_property(options, source, "todo", true);
    let ignored_or_unknown = [skip, todo]
        .into_iter()
        .any(|value| matches!(value, Some(Some(true)) | Some(None)));
    let focus = javascript_object_boolean_property(options, source, "only", false);
    let focused = focus == Some(Some(true));
    let focus_unknown = matches!(focus, Some(None));
    (ignored_or_unknown, focused, focus_unknown)
}

#[cfg(test)]
fn discover_javascript_tests_with_language(
    adapter: &str,
    source: &str,
    tsx: bool,
) -> Result<Vec<TestResolution>> {
    discover_javascript_tests_with_frameworks(adapter, source, tsx, None)
}

fn discover_javascript_tests_with_frameworks(
    adapter: &str,
    source: &str,
    tsx: bool,
    frameworks: Option<&BTreeSet<JavaScriptTestFramework>>,
) -> Result<Vec<TestResolution>> {
    let mut parser = TsParser::new();
    parser
        .set_language(&javascript_language(adapter, tsx))
        .map_err(|error| anyhow::anyhow!("load JavaScript/TypeScript grammar: {error}"))?;
    let tree = parser
        .parse(source, None)
        .context("parse JavaScript/TypeScript tests")?;
    if tree.root_node().has_error() {
        bail!(
            "JavaScript/TypeScript source has syntax errors; refusing approximate test inventory"
        );
    }
    javascript_tests_in_tree(tree.root_node(), source, frameworks)
}

fn javascript_tests_in_tree(
    root: Node<'_>,
    source: &str,
    frameworks: Option<&BTreeSet<JavaScriptTestFramework>>,
) -> Result<Vec<TestResolution>> {
    let imports = javascript_imported_test_functions(root, source);
    let unambiguous = javascript_import_binding_uses_are_unambiguous(root, source, &imports);
    let bindings = imports
        .bindings
        .into_iter()
        .filter(|(name, binding)| {
            unambiguous.contains(name)
                && frameworks.is_none_or(|eligible| {
                    eligible.contains(&binding.framework)
                        || (binding.framework == JavaScriptTestFramework::Node
                            && eligible.contains(&JavaScriptTestFramework::NodeTestOnly))
                })
        })
        .collect::<BTreeMap<_, _>>();
    let deno_test_call_sites =
        if frameworks.is_none_or(|eligible| eligible.contains(&JavaScriptTestFramework::Deno)) {
            deno_global_test_call_sites(root, source)
        } else {
            BTreeSet::new()
        };
    let node_test_only = frameworks
        .is_some_and(|eligible| eligible.contains(&JavaScriptTestFramework::NodeTestOnly));

    struct Candidate {
        test: TestResolution,
        is_focused: bool,
        in_focused_suite: bool,
    }

    struct Visitor<'a> {
        source: &'a str,
        bindings: &'a BTreeMap<String, JavaScriptTestBinding>,
        deno_test_call_sites: &'a BTreeSet<usize>,
        node_test_only: bool,
        candidates: Vec<Candidate>,
        focused_file: bool,
        suites: Vec<String>,
    }

    impl Visitor<'_> {
        fn visit(
            &mut self,
            node: Node<'_>,
            registration_scope: bool,
            focused_scope: bool,
        ) -> Result<()> {
            if matches!(
                node.kind(),
                "function_declaration"
                    | "function_expression"
                    | "arrow_function"
                    | "generator_function_declaration"
                    | "method_definition"
                    | "if_statement"
                    | "switch_statement"
                    | "for_statement"
                    | "for_in_statement"
                    | "while_statement"
                    | "do_statement"
                    | "try_statement"
                    | "ternary_expression"
                    | "conditional_expression"
            ) {
                return Ok(());
            }
            if node.kind() == "call_expression"
                && let Some(function) = node.child_by_field_name("function")
            {
                if is_javascript_skip_call(function, self.source, self.bindings) {
                    return Ok(());
                }
                let imported_call =
                    javascript_imported_call_binding(function, self.source, self.bindings);
                let is_focused = is_javascript_focus_call(function, self.source, self.bindings);
                let focus_applies = imported_call
                    .as_ref()
                    .is_none_or(|(binding, _)| binding.framework != JavaScriptTestFramework::Node)
                    || self.node_test_only;
                if registration_scope && focus_applies && is_focused {
                    self.focused_file = true;
                }
                if is_javascript_suite_call(function, self.source, self.bindings) {
                    if let Some(arguments) = node.child_by_field_name("arguments") {
                        let Some(title) = arguments
                            .named_child(0)
                            .filter(|title| title.kind() == "string")
                        else {
                            // A dynamic suite name cannot be used as an exact
                            // native identity, so tests below it are not owners.
                            return Ok(());
                        };
                        let suite = javascript_string_value(&self.source[title.byte_range()])?;
                        if suite.trim().is_empty() {
                            return Ok(());
                        }
                        for callback in
                            arguments
                                .named_children(&mut arguments.walk())
                                .filter(|child| {
                                    matches!(child.kind(), "arrow_function" | "function_expression")
                                })
                        {
                            if let Some(body) = callback.child_by_field_name("body") {
                                self.suites.push(suite.clone());
                                self.visit(body, registration_scope, focused_scope || is_focused)?;
                                self.suites.pop();
                            }
                        }
                    }
                    return Ok(());
                }

                let direct_test = imported_call.as_ref().is_some_and(|(binding, properties)| {
                    binding.kind == JavaScriptTestBindingKind::Test && properties.is_empty()
                });
                let member_test = imported_call.as_ref().and_then(|(binding, properties)| {
                    (binding.kind == JavaScriptTestBindingKind::Test
                        && properties.len() == 1
                        && matches!(
                            properties[0].as_str(),
                            "only" | "concurrent" | "sequential" | "fails"
                        ))
                    .then(|| properties[0] == "only")
                });
                let deno_modifier = self
                    .deno_test_call_sites
                    .contains(&node.start_byte())
                    .then(|| deno_test_modifier(function, self.source))
                    .flatten();
                let deno_test = deno_modifier.is_some();
                let framework = imported_call.as_ref().map(|(binding, _)| binding.framework);
                let node_test = framework == Some(JavaScriptTestFramework::Node)
                    && (direct_test || member_test.is_some());
                let deno_definition = deno_test
                    .then(|| deno_test_definition(node, self.source, deno_modifier.unwrap()))
                    .flatten();
                let (option_skipped, option_focused, option_focus_unknown) =
                    if let Some((_, skipped, focused, focus_unknown)) = deno_definition {
                        (skipped, focused, focus_unknown)
                    } else if node_test {
                        javascript_test_options(node, self.source)
                    } else {
                        (false, false, false)
                    };
                let focus_applies = deno_test
                    || framework.is_none_or(|framework| framework != JavaScriptTestFramework::Node)
                    || self.node_test_only;
                if registration_scope
                    && focus_applies
                    && (option_focused
                        || option_focus_unknown
                        || deno_modifier == Some(DenoTestModifier::Only))
                {
                    self.focused_file = true;
                }
                if registration_scope
                    && (direct_test || member_test.is_some() || deno_test)
                    && !option_skipped
                    && !option_focus_unknown
                    && let Some(title) = if deno_test {
                        deno_definition.map(|(title, _, _, _)| title)
                    } else {
                        node.child_by_field_name("arguments")
                            .and_then(|arguments| arguments.named_child(0))
                    }
                    && title.kind() == "string"
                {
                    let name = javascript_string_value(&self.source[title.byte_range()])?;
                    if name.trim().is_empty() {
                        bail!("test title must not be empty");
                    }
                    self.candidates.push(Candidate {
                        test: TestResolution {
                            identity: name,
                            suite: self.suites.clone(),
                            provider: framework
                                .map(JavaScriptTestFramework::id)
                                .unwrap_or("deno")
                                .to_owned(),
                            project: None,
                            harness: None,
                            byte_start: node.start_byte(),
                            byte_end: node.end_byte(),
                            line_start: node.start_position().row + 1,
                            line_end: node.end_position().row + 1,
                        },
                        is_focused: member_test.unwrap_or(false) || option_focused,
                        in_focused_suite: focused_scope,
                    });
                }
                // Test callbacks run after registration. They do not register
                // sibling native tests in the inspected module.
                if direct_test || member_test.is_some() || deno_test {
                    return Ok(());
                }
            }
            for child in node.named_children(&mut node.walk()) {
                self.visit(child, registration_scope, focused_scope)?;
            }
            Ok(())
        }
    }

    let mut visitor = Visitor {
        source,
        bindings: &bindings,
        deno_test_call_sites: &deno_test_call_sites,
        node_test_only,
        candidates: Vec::new(),
        focused_file: false,
        suites: Vec::new(),
    };
    visitor.visit(root, true, false)?;
    let focused_file = visitor.focused_file;
    Ok(visitor
        .candidates
        .into_iter()
        .filter(|candidate| !focused_file || candidate.is_focused || candidate.in_focused_suite)
        .map(|candidate| candidate.test)
        .collect())
}

fn deno_test_modifier(function: Node<'_>, source: &str) -> Option<DenoTestModifier> {
    let (object, property) = javascript_member_call(function, source)?;
    if &source[object.byte_range()] == "Deno" && property == "test" {
        return Some(DenoTestModifier::Test);
    }
    let modifier = match property {
        "only" => DenoTestModifier::Only,
        "ignore" => DenoTestModifier::Ignore,
        _ => return None,
    };
    let (test_object, test_property) = javascript_member_call(object, source)?;
    (&source[test_object.byte_range()] == "Deno" && test_property == "test").then_some(modifier)
}

fn javascript_language(adapter: &str, tsx: bool) -> tree_sitter::Language {
    if adapter == "javascript" {
        if tsx {
            tree_sitter_typescript::LANGUAGE_TSX.into()
        } else {
            tree_sitter_javascript::LANGUAGE.into()
        }
    } else if tsx {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }
}

fn javascript_string_value(literal: &str) -> Result<String> {
    let Some(quote @ ('\'' | '"')) = literal.chars().next() else {
        bail!("test title must be a quoted string");
    };
    if !literal.ends_with(quote) {
        bail!("test title string is unterminated");
    }
    let characters = literal[quote.len_utf8()..literal.len() - quote.len_utf8()]
        .chars()
        .collect::<Vec<_>>();
    let mut value = String::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        index += 1;
        if character != '\\' {
            value.push(character);
            continue;
        }
        let escape = characters
            .get(index)
            .copied()
            .context("test title string has an incomplete escape")?;
        index += 1;
        match escape {
            'n' => value.push('\n'),
            'r' => value.push('\r'),
            't' => value.push('\t'),
            'b' => value.push('\u{0008}'),
            'f' => value.push('\u{000c}'),
            'v' => value.push('\u{000b}'),
            '0' if !characters
                .get(index)
                .is_some_and(|character| character.is_ascii_digit()) =>
            {
                value.push('\0')
            }
            '\n' => {}
            '\r' => {
                if characters.get(index) == Some(&'\n') {
                    index += 1;
                }
            }
            '\\' | '\'' | '"' => value.push(escape),
            'x' => value.push(
                char::from_u32(parse_javascript_hex(&characters, &mut index, 2)?)
                    .context("test title string has an invalid escape code point")?,
            ),
            'u' => {
                if characters.get(index) == Some(&'{') {
                    index += 1;
                    let start = index;
                    while characters
                        .get(index)
                        .is_some_and(|character| *character != '}')
                    {
                        index += 1;
                    }
                    if characters.get(index) != Some(&'}') || start == index || index - start > 6 {
                        bail!("test title string has an invalid Unicode code-point escape");
                    }
                    let code_point = characters[start..index]
                        .iter()
                        .try_fold(0u32, |value, character| {
                            character.to_digit(16).map(|digit| value * 16 + digit)
                        })
                        .context("test title string has an invalid Unicode code-point escape")?;
                    index += 1;
                    value.push(
                        char::from_u32(code_point)
                            .context("test title string has an invalid Unicode code point")?,
                    );
                } else {
                    let code_unit = parse_javascript_hex(&characters, &mut index, 4)?;
                    if (0xD800..=0xDBFF).contains(&code_unit) {
                        if characters.get(index..index + 2) != Some(&['\\', 'u']) {
                            bail!("test title string has an unpaired Unicode surrogate");
                        }
                        index += 2;
                        let low = parse_javascript_hex(&characters, &mut index, 4)?;
                        if !(0xDC00..=0xDFFF).contains(&low) {
                            bail!("test title string has an invalid Unicode surrogate pair");
                        }
                        let code_point = 0x1_0000 + ((code_unit - 0xD800) << 10) + (low - 0xDC00);
                        value.push(
                            char::from_u32(code_point)
                                .context("test title string has an invalid Unicode code point")?,
                        );
                    } else if (0xDC00..=0xDFFF).contains(&code_unit) {
                        bail!("test title string has an unpaired Unicode surrogate");
                    } else {
                        value.push(
                            char::from_u32(code_unit)
                                .context("test title string has an invalid escape code point")?,
                        );
                    }
                }
            }
            // ECMAScript's NonEscapeCharacter sequence evaluates to the
            // character itself (for example, `\a` evaluates to `a`). It is
            // still distinct from malformed hexadecimal/Unicode escapes,
            // which are rejected by the branches above.
            other => value.push(other),
        }
    }
    Ok(value)
}

fn parse_javascript_hex(characters: &[char], index: &mut usize, length: usize) -> Result<u32> {
    let end = index.saturating_add(length);
    let digits = characters
        .get(*index..end)
        .context("test title string has an incomplete hexadecimal escape")?;
    let value = digits
        .iter()
        .try_fold(0u32, |value, character| {
            character.to_digit(16).map(|digit| value * 16 + digit)
        })
        .context("test title string has an invalid hexadecimal escape")?;
    *index = end;
    Ok(value)
}

fn line_column_to_byte(source: &str, offsets: &[usize], location: LineColumn) -> usize {
    offsets
        .get(location.line.saturating_sub(1))
        .copied()
        .unwrap_or(source.len())
        .saturating_add(location.column)
        .min(source.len())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SemanticChangeKind {
    PublicAddition,
    PublicRemoval,
    Addition,
    PrivateModification,
    Modification,
    ReachabilityChange,
    Rename,
    Deletion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticChange {
    pub kind: SemanticChangeKind,
    pub adapter: String,
    pub path: RepoPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_identity: Option<String>,
    pub exposure: ArtifactExposure,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_reachability: Option<ArtifactReachability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_reachability: Option<ArtifactReachability>,
}

/// Deliberately boring provider used for declared/documentation assets. Language
/// providers can refine this fragment without changing the inventory contract.
pub struct FileInventoryProvider {
    pub adapter: String,
    pub roots: Vec<RepoPath>,
}
impl InventoryProvider for FileInventoryProvider {
    fn discover(&self, context: &InventoryContext) -> Result<InventoryFragment> {
        let mut files = Vec::new();
        for root in &self.roots {
            collect(
                &context.workspace_root,
                root.as_path(),
                &context.excludes,
                &mut files,
            )?;
        }
        files.sort();
        files.dedup();
        let mut units = Vec::new();
        for path in files {
            units.push(unit(context, &self.adapter, path.clone())?);
            if self.adapter == "markdown" {
                units.extend(markdown_headings(context, path)?);
            }
        }
        Ok(InventoryFragment {
            units,
            incomplete_scopes: Vec::new(),
        })
    }
}

fn openapi_operations(context: &InventoryContext, path: PathBuf) -> Result<Vec<ArtifactUnit>> {
    let root = &context.workspace_root;
    let relative = path
        .strip_prefix(root)
        .context("OpenAPI path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("OpenAPI path {path:?}: {error}"))?;
    let document: serde_yaml::Value = serde_yaml::from_slice(&read_bytes(context, &path)?)?;
    let mut units = Vec::new();
    if let Some(paths) = document
        .get("paths")
        .and_then(serde_yaml::Value::as_mapping)
    {
        for (path_value, operations) in paths {
            let Some(path_value) = path_value.as_str() else {
                continue;
            };
            let Some(operations) = operations.as_mapping() else {
                continue;
            };
            for (method_value, operation) in operations {
                let Some(method) = method_value.as_str() else {
                    continue;
                };
                if !matches!(
                    method.to_ascii_lowercase().as_str(),
                    "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "trace"
                ) {
                    continue;
                }
                let serialized = serde_json::to_vec(operation)?;
                units.push(ArtifactUnit {
                    adapter: "openapi".into(),
                    path: repo_path.clone(),
                    identity: format!(
                        "openapi:{}::{} {}",
                        repo_path.to_string_lossy(),
                        method.to_ascii_uppercase(),
                        path_value
                    ),
                    kind: ArtifactUnitKind::Operation,
                    exposure: ArtifactExposure::Public,
                    reachability: ArtifactReachability::Active,
                    span: SourceSpan {
                        byte_start: 0,
                        byte_end: 0,
                        line_start: 1,
                        line_end: 1,
                    },
                    digest: digest(&serialized),
                    // A path move can preserve an operation's contract shape,
                    // but changing its HTTP method cannot. Keep the method in
                    // the rename corroborator while deliberately omitting the
                    // path so GET /old -> GET /new remains an endpoint rename.
                    structural_digest: openapi_structural_digest(method, &serialized),
                    native_test: None,
                    native_test_applicability: None,
                });
            }
        }
    }
    Ok(units)
}

fn schema_nodes(
    context: &InventoryContext,
    path: PathBuf,
    adapter: &str,
) -> Result<Vec<ArtifactUnit>> {
    let relative = path
        .strip_prefix(&context.workspace_root)
        .context("schema path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("schema path {path:?}: {error}"))?;
    let bytes = read_bytes(context, &path)?;
    let document: serde_yaml::Value = if adapter == "json" || adapter == "json-schema" {
        let json: serde_json::Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("parse JSON schema {}", repo_path.display()))?;
        serde_yaml::to_value(json)?
    } else {
        serde_yaml::from_slice(&bytes)
            .with_context(|| format!("parse YAML schema {}", repo_path.display()))?
    };
    let line_end = String::from_utf8_lossy(&bytes).lines().count().max(1);
    let mut units = Vec::new();
    collect_schema_nodes(
        adapter,
        &repo_path,
        &document,
        String::new(),
        bytes.len(),
        line_end,
        &mut units,
    )?;
    Ok(units)
}

fn collect_schema_nodes(
    adapter: &str,
    path: &RepoPath,
    value: &serde_yaml::Value,
    pointer: String,
    byte_end: usize,
    line_end: usize,
    units: &mut Vec<ArtifactUnit>,
) -> Result<()> {
    if !pointer.is_empty() {
        let serialized = serde_json::to_vec(value)?;
        units.push(ArtifactUnit {
            adapter: adapter.into(),
            path: path.clone(),
            identity: format!("{adapter}:{}::pointer::{pointer}", path.to_string_lossy()),
            kind: ArtifactUnitKind::SchemaNode,
            exposure: if adapter == "json-schema" {
                ArtifactExposure::Public
            } else {
                ArtifactExposure::Workspace
            },
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: 0,
                byte_end,
                line_start: 1,
                line_end,
            },
            digest: digest(&serialized),
            structural_digest: digest(&serialized),
            native_test: None,
            native_test_applicability: None,
        });
    }
    match value {
        serde_yaml::Value::Mapping(mapping) => {
            for (key, child) in mapping {
                let Some(key) = key.as_str() else {
                    continue;
                };
                let escaped = key.replace('~', "~0").replace('/', "~1");
                collect_schema_nodes(
                    adapter,
                    path,
                    child,
                    format!("{pointer}/{escaped}"),
                    byte_end,
                    line_end,
                    units,
                )?;
            }
        }
        serde_yaml::Value::Sequence(sequence) => {
            for (index, child) in sequence.iter().enumerate() {
                collect_schema_nodes(
                    adapter,
                    path,
                    child,
                    format!("{pointer}/{index}"),
                    byte_end,
                    line_end,
                    units,
                )?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn markdown_headings(context: &InventoryContext, path: PathBuf) -> Result<Vec<ArtifactUnit>> {
    let root = &context.workspace_root;
    let relative = path
        .strip_prefix(root)
        .context("markdown path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("Markdown path {path:?}: {error}"))?;
    let source = String::from_utf8(read_bytes(context, &path)?)?;
    let mut occurrences = BTreeMap::<String, usize>::new();
    let mut units = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(value) = trimmed
            .strip_prefix('#')
            .map(|_| trimmed.trim_start_matches('#').trim())
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let occurrence = occurrences.entry(value.to_owned()).or_insert(0);
        let identity = if *occurrence == 0 {
            format!("markdown:{}::heading::{value}", repo_path.to_string_lossy())
        } else {
            format!(
                "markdown:{}::heading::{value}@{}",
                repo_path.to_string_lossy(),
                *occurrence
            )
        };
        *occurrence += 1;
        units.push(ArtifactUnit {
            adapter: "markdown".into(),
            path: repo_path.clone(),
            identity,
            kind: ArtifactUnitKind::Heading,
            exposure: ArtifactExposure::Workspace,
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: source
                    .lines()
                    .take(line_index)
                    .map(|line| line.len() + 1)
                    .sum(),
                byte_end: source
                    .lines()
                    .take(line_index + 1)
                    .map(|line| line.len() + 1)
                    .sum(),
                line_start: line_index + 1,
                line_end: line_index + 1,
            },
            digest: digest(line.as_bytes()),
            structural_digest: digest(
                trimmed
                    .chars()
                    .take_while(|character| *character == '#')
                    .collect::<String>()
                    .as_bytes(),
            ),
            native_test: None,
            native_test_applicability: None,
        });
    }
    Ok(units)
}
fn collect(
    root: &Path,
    relative: &Path,
    excludes: &[String],
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    let path = root.join(relative);
    if !path.exists() {
        return Ok(());
    }
    if excludes.iter().any(|pattern| glob_match(pattern, relative)) {
        return Ok(());
    }
    if path.is_file() {
        out.push(path);
        return Ok(());
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect(
                root,
                path.strip_prefix(root).context("inventory path")?,
                excludes,
                out,
            )?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}
fn unit(context: &InventoryContext, adapter: &str, path: PathBuf) -> Result<ArtifactUnit> {
    let root = &context.workspace_root;
    let relative = path
        .strip_prefix(root)
        .context("inventory path escaped workspace")?;
    let path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("file inventory path {path:?}: {error}"))?;
    let bytes = read_bytes(context, &root.join(path.as_path()))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(ArtifactUnit {
        adapter: adapter.into(),
        identity: format!("{}:{}", adapter, path.to_string_lossy()),
        path,
        kind: ArtifactUnitKind::File,
        exposure: ArtifactExposure::Workspace,
        reachability: ArtifactReachability::Active,
        span: SourceSpan {
            byte_start: 0,
            byte_end: bytes.len(),
            line_start: 1,
            line_end: text.lines().count().max(1),
        },
        digest: digest(&bytes),
        structural_digest: digest(&bytes),
        native_test: None,
        native_test_applicability: None,
    })
}

pub fn read_bytes(context: &InventoryContext, path: &Path) -> Result<Vec<u8>> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let relative = canonical
        .strip_prefix(&context.workspace_root)
        .ok()
        .map(Path::to_path_buf);
    if let Some(bytes) = context.overlays.get(&canonical) {
        return Ok(bytes.clone());
    }
    if let Some(relative) = relative
        && let Some(bytes) = context.overlays.get(&relative)
    {
        return Ok(bytes.clone());
    }
    Ok(fs::read(path)?)
}

/// Discover exact text markers that were explicitly referenced by the
/// specification. This keeps marker inventory sparse: ordinary source files
/// do not acquire a second, line-by-line symbol inventory, while exact
/// authored anchors still participate in ownership and change analysis.
///
/// HTML markers retain their language-specific `data-*` attribute semantics
/// and are discovered by the HTML provider instead.
pub fn explicit_marker_units(
    context: &InventoryContext,
    adapter: &str,
    path: &RepoPath,
    markers: &BTreeSet<String>,
) -> Result<Vec<ArtifactUnit>> {
    if adapter == "html" || markers.is_empty() {
        return Ok(Vec::new());
    }
    let absolute = context.workspace_root.join(path.as_path());
    let bytes = read_bytes(context, &absolute)?;
    let source = std::str::from_utf8(&bytes)
        .with_context(|| format!("marker source {} is not UTF-8", path.display()))?;
    let mut units = Vec::new();
    for marker in markers {
        if marker.is_empty() {
            continue;
        }
        for (start, end, occurrence) in literal_marker_spans(source, marker) {
            let line_start = source[..start]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1;
            let line_end = source[..end].bytes().filter(|byte| *byte == b'\n').count() + 1;
            units.push(ArtifactUnit {
                adapter: adapter.to_owned(),
                path: path.clone(),
                identity: format!(
                    "{adapter}:{}::marker::{marker}@{occurrence}",
                    path.to_string_lossy()
                ),
                kind: ArtifactUnitKind::Marker,
                exposure: ArtifactExposure::Support,
                reachability: ArtifactReachability::Active,
                span: SourceSpan {
                    byte_start: start,
                    byte_end: end,
                    line_start,
                    line_end,
                },
                digest: digest(marker.as_bytes()),
                structural_digest: digest(marker.as_bytes()),
                native_test: None,
                native_test_applicability: None,
            });
        }
    }
    Ok(units)
}

/// Return every exact literal occurrence, including overlapping matches.
/// Byte offsets always stay on UTF-8 boundaries.
pub fn literal_marker_spans(source: &str, marker: &str) -> Vec<(usize, usize, usize)> {
    if marker.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut offset = 0;
    while offset <= source.len() {
        let Some(relative) = source[offset..].find(marker) else {
            break;
        };
        let start = offset + relative;
        let end = start + marker.len();
        let occurrence = spans.len();
        spans.push((start, end, occurrence));
        let Some(next_character) = source[start..].chars().next() else {
            break;
        };
        offset = start + next_character.len_utf8();
    }
    spans
}

pub fn union(
    context: &InventoryContext,
    providers: &[Box<dyn InventoryProvider>],
) -> Result<InventoryFragment> {
    let mut units = Vec::new();
    let mut incomplete_scopes = BTreeSet::new();
    for provider in providers {
        let fragment = provider.discover(context)?;
        units.extend(fragment.units);
        incomplete_scopes.extend(fragment.incomplete_scopes);
    }
    disambiguate_duplicate_native_tests(&mut units);
    units.sort_by(|a, b| {
        (a.path.to_string_lossy(), a.identity.as_str())
            .cmp(&(b.path.to_string_lossy(), b.identity.as_str()))
    });
    if units
        .windows(2)
        .any(|pair| pair[0].identity == pair[1].identity)
    {
        let duplicates = units
            .windows(2)
            .filter(|pair| pair[0].identity == pair[1].identity)
            .map(|pair| pair[0].identity.clone())
            .collect::<Vec<_>>();
        bail!(
            "inventory contains duplicate identities: {}",
            duplicates.join(", ")
        );
    }
    // A provider's file unit is a container for its semantic units. Once a
    // language provider exposed symbols/operations from the same file, keep
    // that container as support metadata instead of allowing a broad file
    // ownership scope to mask a changed symbol. Files without semantic
    // children remain ordinary active file subjects (for example YAML and
    // CI metadata).
    let semantic_paths = units
        .iter()
        .filter(|unit| {
            !matches!(unit.kind, ArtifactUnitKind::File)
                && unit.exposure != ArtifactExposure::Support
        })
        .map(|unit| (unit.adapter.clone(), unit.path.clone()))
        .collect::<BTreeSet<_>>();
    for unit in &mut units {
        if matches!(unit.kind, ArtifactUnitKind::File)
            && semantic_paths.contains(&(unit.adapter.clone(), unit.path.clone()))
        {
            unit.exposure = ArtifactExposure::Support;
        }
    }
    Ok(InventoryFragment {
        units,
        incomplete_scopes: incomplete_scopes.into_iter().collect(),
    })
}

/// Keep repeated native labels distinct by declaration order after confirming
/// that their declaration start lines differ. The internal identity remains
/// stable when lines move; authoring uses the native source line only as an
/// exact locator.
pub(crate) fn disambiguate_duplicate_native_tests(units: &mut [ArtifactUnit]) {
    let mut groups = BTreeMap::<String, Vec<usize>>::new();
    for (index, unit) in units.iter().enumerate() {
        let Some(native_test) = &unit.native_test else {
            continue;
        };
        let key = serde_json::to_string(&(
            unit.adapter.as_str(),
            unit.path.to_string_lossy(),
            native_test,
        ))
        .expect("native test identity is serializable");
        groups.entry(key).or_default().push(index);
    }

    for indices in groups.values().filter(|indices| indices.len() > 1) {
        let mut start_lines = BTreeSet::new();
        let distinct_start_lines = indices
            .iter()
            .all(|index| start_lines.insert(units[*index].span.line_start));
        if !distinct_start_lines {
            continue;
        }
        let mut ordered = indices.clone();
        ordered.sort_by_key(|index| {
            let unit = &units[*index];
            (
                unit.span.line_start,
                unit.span.line_end,
                unit.identity.clone(),
            )
        });
        for (ordinal, index) in ordered.into_iter().enumerate() {
            units[index]
                .identity
                .push_str(&format!("[native-declaration:{}]", ordinal + 1));
        }
    }
}

/// The canonical inventory entry point. Every enabled provider in the active
/// profile contributes a fragment; selecting Cargo must never silently turn
/// off non-Rust discovery.
pub struct InventoryRegistry;

impl InventoryRegistry {
    pub fn discover(
        context: &InventoryContext,
        profile: &InventoryProfile,
    ) -> Result<InventoryFragment> {
        let mut excludes = context.excludes.clone();
        excludes.extend(
            profile
                .providers
                .values()
                .filter_map(|value| value.get("exclude"))
                .filter_map(|value| value.as_sequence())
                .flat_map(|values| values.iter().filter_map(|value| value.as_str()))
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        );
        let providers = profile
            .providers
            .iter()
            .map(|(adapter, settings)| provider_for(adapter, settings.clone()))
            .collect::<Result<Vec<_>>>()?;
        // Inventory providers resolve include! and include_str! paths through
        // the filesystem. Normalize the root as well so temporary workspaces
        // mounted through a symlink (notably revision baselines) do not make
        // an otherwise in-workspace support file look external.
        let workspace_root = context
            .workspace_root
            .canonicalize()
            .unwrap_or_else(|_| context.workspace_root.clone());
        let context = InventoryContext {
            workspace_root,
            settings: serde_yaml::Value::Null,
            excludes: excludes.clone(),
            ..context.clone()
        };
        if providers.is_empty() {
            bail!("active inventory profile has no supported providers");
        }
        union(&context, &providers)
    }
}

fn provider_for(adapter: &str, settings: serde_yaml::Value) -> Result<Box<dyn InventoryProvider>> {
    let roots = settings
        .get("roots")
        .or_else(|| settings.get("include"))
        .and_then(|value| value.as_sequence())
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str())
                .filter_map(|value| RepoPath::new(value).ok())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let extensions: &[&str] = match adapter {
        "rust" => {
            if roots.is_empty() {
                return Ok(Box::new(RustInventoryProvider { settings }));
            }
            return Ok(Box::new(ConfiguredRustInventoryProvider {
                roots,
                settings,
            }));
        }
        "javascript" => &["js", "jsx", "mjs", "cjs"],
        "typescript" => &["ts", "tsx", "mts", "cts"],
        "python" => &["py"],
        "go" => &["go"],
        "shell" => &["sh", "bash", "zsh"],
        "openapi" => &["yaml", "yml", "json"],
        "json" | "json-schema" => &["json"],
        "yaml" => &["yaml", "yml"],
        "documentation" | "markdown" => &["md", "mdx"],
        "html" => &["html"],
        // Declared artifacts are explicitly configured in the profile. The
        // current inventory model intentionally does not treat a broad
        // declaration as a fallback inventory denominator.
        "declared" => {
            if roots.is_empty() {
                return Ok(Box::new(EmptyInventoryProvider));
            }
            return Ok(Box::new(FileInventoryProvider {
                adapter: adapter.into(),
                roots,
            }));
        }
        _ => bail!("inventory provider {adapter} is not implemented"),
    };
    Ok(Box::new(ExtensionInventoryProvider {
        adapter: adapter.into(),
        extensions: extensions
            .iter()
            .map(|extension| (*extension).into())
            .collect(),
        roots,
    }))
}

struct EmptyInventoryProvider;
impl InventoryProvider for EmptyInventoryProvider {
    fn discover(&self, _context: &InventoryContext) -> Result<InventoryFragment> {
        Ok(InventoryFragment::default())
    }
}

struct ExtensionInventoryProvider {
    adapter: String,
    extensions: Vec<String>,
    roots: Vec<RepoPath>,
}

impl InventoryProvider for ExtensionInventoryProvider {
    fn discover(&self, context: &InventoryContext) -> Result<InventoryFragment> {
        let mut files = Vec::new();
        let roots = if self.roots.is_empty() {
            vec![PathBuf::new()]
        } else {
            self.roots
                .iter()
                .map(|root| root.as_path().to_path_buf())
                .collect()
        };
        for root in roots {
            collect_matching(
                &context.workspace_root,
                &context.workspace_root.join(root),
                &self.extensions,
                &context.excludes,
                &mut files,
            )?;
        }
        files.sort();
        let mut units = Vec::new();
        for path in files {
            units.push(unit(context, &self.adapter, path.clone())?);
            if self.adapter == "markdown" {
                units.extend(markdown_headings(context, path)?);
            } else if self.adapter == "openapi" {
                units.extend(openapi_operations(context, path)?);
            } else if matches!(self.adapter.as_str(), "json" | "json-schema" | "yaml") {
                units.extend(schema_nodes(context, path, &self.adapter)?);
            } else if matches!(self.adapter.as_str(), "javascript" | "typescript") {
                units.extend(
                    source_symbol_units(context, path.clone(), &self.adapter)
                        .with_context(|| format!("inventory source {}", path.display()))?,
                );
            } else if matches!(self.adapter.as_str(), "python" | "go" | "shell") {
                units.extend(source_text_symbol_units(context, path, &self.adapter)?);
            } else if self.adapter == "html" {
                units.extend(html_marker_units(context, path)?);
            }
        }
        Ok(InventoryFragment {
            units,
            incomplete_scopes: Vec::new(),
        })
    }
}

fn html_marker_units(context: &InventoryContext, path: PathBuf) -> Result<Vec<ArtifactUnit>> {
    let root = &context.workspace_root;
    let relative = path
        .strip_prefix(root)
        .context("HTML path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("HTML marker path {path:?}: {error}"))?;
    let source = String::from_utf8(read_bytes(context, &path)?)?;
    let mut occurrences = BTreeMap::<String, usize>::new();
    let mut units = Vec::new();

    // Marker selectors are semantic HTML attributes, not whole-file fallbacks.
    // Keep the exact attribute span so two targets in one document can still
    // own distinct artifacts and changed-marker planning remains precise.
    for (start, _) in source.match_indices("data-") {
        if !is_html_attribute_start(&source, start) {
            continue;
        }
        let name_end = source[start..]
            .find(|character: char| {
                character.is_ascii_whitespace() || matches!(character, '=' | '>' | '/')
            })
            .map(|offset| start + offset)
            .unwrap_or(source.len());
        let equals_start = name_end
            + source[name_end..]
                .find(|character: char| !character.is_ascii_whitespace())
                .unwrap_or(0);
        if source.as_bytes().get(equals_start) != Some(&b'=') {
            continue;
        }
        let value_start = equals_start + 1;
        let value_start = value_start
            + source[value_start..]
                .find(|character: char| !character.is_ascii_whitespace())
                .unwrap_or(0);
        let Some(quote) = source.as_bytes().get(value_start).copied() else {
            continue;
        };
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        let content_start = value_start + 1;
        let Some(content_end_offset) = source.as_bytes()[content_start..]
            .iter()
            .position(|byte| *byte == quote)
        else {
            continue;
        };
        let end = content_start + content_end_offset + 1;
        let marker = source[start..end].to_owned();
        let occurrence = occurrences.entry(marker.clone()).or_insert(0);
        let identity = format!(
            "html:{}::marker::{}@{}",
            repo_path.to_string_lossy(),
            marker,
            *occurrence
        );
        *occurrence += 1;
        let line_start = source[..start]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1;
        let line_end = source[..end].bytes().filter(|byte| *byte == b'\n').count() + 1;
        units.push(ArtifactUnit {
            adapter: "html".into(),
            path: repo_path.clone(),
            identity,
            kind: ArtifactUnitKind::Marker,
            exposure: ArtifactExposure::Support,
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: start,
                byte_end: end,
                line_start,
                line_end,
            },
            digest: digest(marker.as_bytes()),
            structural_digest: digest(marker.as_bytes()),
            native_test: None,
            native_test_applicability: None,
        });
    }
    Ok(units)
}

fn is_html_attribute_start(source: &str, start: usize) -> bool {
    let Some(tag_start) = source[..start].rfind('<') else {
        return false;
    };
    if matches!(
        source.as_bytes().get(tag_start + 1),
        Some(b'/' | b'!' | b'?')
    ) || source[tag_start..start].contains('>')
    {
        return false;
    }
    source[..start]
        .chars()
        .next_back()
        .is_some_and(char::is_whitespace)
}

fn source_symbol_units(
    context: &InventoryContext,
    path: PathBuf,
    adapter: &str,
) -> Result<Vec<ArtifactUnit>> {
    let root = &context.workspace_root;
    let relative = path
        .strip_prefix(root)
        .context("source path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("source symbol path {path:?}: {error}"))?;
    let source = String::from_utf8(read_bytes(context, &path)?)?;
    let mut units: Vec<ArtifactUnit> = Vec::new();
    let mut identities: BTreeMap<String, usize> = BTreeMap::new();
    let mut parser = TsParser::new();
    let extension = path.extension().and_then(|extension| extension.to_str());
    let source_language = match extension {
        // Grammar selection follows the source document, not the
        // provider name: a JavaScript provider can legitimately own
        // both plain JavaScript and JSX files.
        Some("tsx") => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Some("jsx") | Some("js") | Some("mjs") | Some("cjs") => {
            tree_sitter_javascript::LANGUAGE.into()
        }
        Some("ts") | Some("mts") | Some("cts") => {
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
        }
        _ if adapter == "javascript" => tree_sitter_javascript::LANGUAGE.into(),
        _ => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
    };
    parser
        .set_language(&source_language)
        .map_err(|error| anyhow::anyhow!("load JavaScript/TypeScript grammar: {error}"))?;
    let tree = parser
        .parse(&source, None)
        .context("parse JavaScript/TypeScript source")?;
    if tree.root_node().has_error() {
        bail!("JavaScript/TypeScript source has syntax errors; refusing approximate inventory");
    }
    let mut star_reexports = Vec::new();
    {
        let mut add_symbol = |name: &str, exported: bool, node: Node<'_>| {
            if name.is_empty() || name.starts_with('#') {
                return;
            }
            let identity = format!("{adapter}:{}::{name}", repo_path.to_string_lossy());
            if let Some(index) = identities.get(&identity).copied() {
                if exported {
                    units[index].exposure = ArtifactExposure::Public;
                }
                return;
            }
            let start = node.start_byte();
            let end = node.end_byte();
            let line_start = node.start_position().row + 1;
            let line_end = node.end_position().row + 1;
            identities.insert(identity.clone(), units.len());
            units.push(ArtifactUnit {
                adapter: adapter.into(),
                path: repo_path.clone(),
                identity,
                kind: ArtifactUnitKind::Symbol,
                exposure: if exported {
                    ArtifactExposure::Public
                } else {
                    ArtifactExposure::Private
                },
                reachability: ArtifactReachability::Active,
                span: SourceSpan {
                    byte_start: start,
                    byte_end: end.max(start + 1),
                    line_start,
                    line_end,
                },
                digest: digest(&source.as_bytes()[start..end.max(start + 1)]),
                structural_digest: structural_digest(&source[start..end.max(start + 1)], name),
                native_test: None,
                native_test_applicability: None,
            });
        };
        // Discover declarations before export clauses. This makes `export { foo
        // }; const foo = ...` promote the declaration just as reliably as the
        // conventional declaration-before-export spelling.
        for child in tree
            .root_node()
            .named_children(&mut tree.root_node().walk())
        {
            if child.kind() == "export_statement" {
                let export_source = &source[child.byte_range()];
                if let Some(declaration) = child.child_by_field_name("declaration") {
                    javascript_declaration_names(
                        &source,
                        declaration,
                        !export_source.starts_with("export default"),
                        child,
                        &mut add_symbol,
                    );
                } else if let Some(value) = child.child_by_field_name("value") {
                    javascript_declaration_names(
                        &source,
                        value,
                        !export_source.starts_with("export default"),
                        child,
                        &mut add_symbol,
                    );
                }
            } else {
                javascript_declaration_names(&source, child, false, child, &mut add_symbol);
            }
        }
        for child in tree
            .root_node()
            .named_children(&mut tree.root_node().walk())
            .filter(|child| child.kind() == "export_statement")
        {
            let export_source = &source[child.byte_range()];
            if export_source.starts_with("export default") {
                add_symbol("default", true, child);
                continue;
            }
            if let Some(clause) = child
                .named_child(0)
                .filter(|node| node.kind() == "export_clause")
            {
                for specifier in clause.named_children(&mut clause.walk()) {
                    let exported = specifier
                        .child_by_field_name("alias")
                        .or_else(|| specifier.child_by_field_name("name"));
                    if let Some(exported) = exported {
                        // `export { foo }` promotes foo. `export { foo as bar }`
                        // exposes the API identity bar and leaves local foo
                        // private; the export itself remains the exact source
                        // span for a re-export with no local declaration.
                        add_symbol(&source[exported.byte_range()], true, child);
                    }
                }
            } else if export_source.starts_with("export *") {
                star_reexports.push(child);
            }
        }
    }
    let test_language = javascript_language(adapter, javascript_test_uses_tsx(adapter, &repo_path));
    let frameworks = configured_javascript_test_frameworks(context, &repo_path);
    let mut tests = if frameworks.is_empty() {
        Vec::new()
    } else if source_language == test_language {
        javascript_tests_in_tree(tree.root_node(), &source, Some(&frameworks))?
    } else {
        discover_javascript_tests_with_frameworks(
            adapter,
            &source,
            javascript_test_uses_tsx(adapter, &repo_path),
            Some(&frameworks),
        )?
    };
    for test in &mut tests {
        test.project =
            javascript_project_for_path(&context.workspace_root, &repo_path, &test.provider);
    }
    for test in tests {
        units.push(test_unit(
            adapter,
            repo_path.clone(),
            &source,
            test,
            ArtifactReachability::Active,
        ));
    }
    for child in star_reexports {
        {
            // Star re-exports cannot be expanded without following another
            // module graph. Preserve that boundary as support context rather
            // than inventing public symbols that may not exist.
            let identity = format!("{adapter}:{}::re-export::*", repo_path.to_string_lossy());
            if !identities.contains_key(&identity) {
                let start = child.start_byte();
                let end = child.end_byte().max(start + 1);
                identities.insert(identity.clone(), units.len());
                units.push(ArtifactUnit {
                    adapter: adapter.into(),
                    path: repo_path.clone(),
                    identity,
                    kind: ArtifactUnitKind::Symbol,
                    exposure: ArtifactExposure::Support,
                    reachability: ArtifactReachability::Active,
                    span: SourceSpan {
                        byte_start: start,
                        byte_end: end,
                        line_start: child.start_position().row + 1,
                        line_end: child.end_position().row + 1,
                    },
                    digest: digest(&source.as_bytes()[start..end]),
                    structural_digest: digest(&source.as_bytes()[start..end]),
                    native_test: None,
                    native_test_applicability: None,
                });
            }
        }
    }
    Ok(units)
}

/// Inventory symbols for the line-oriented languages whose exact identity
/// grammar is intentionally small and explicit. The workspace resolver still
/// owns source-range recovery; inventory owns only stable semantic names.
fn source_text_symbol_units(
    context: &InventoryContext,
    path: PathBuf,
    adapter: &str,
) -> Result<Vec<ArtifactUnit>> {
    let relative = path
        .strip_prefix(&context.workspace_root)
        .context("source path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("source path {path:?}: {error}"))?;
    let source = String::from_utf8(read_bytes(context, &path)?)?;
    let lines = source.lines().collect::<Vec<_>>();
    let test_file = adapter == "go"
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("_test.go"));
    let mut declarations = Vec::<(String, usize, ArtifactExposure)>::new();
    let mut scopes = Vec::<(usize, String)>::new();
    for (line_index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        let indent = line.len() - trimmed.len();
        while scopes
            .last()
            .is_some_and(|(scope_indent, _)| *scope_indent >= indent)
        {
            scopes.pop();
        }
        let (name, qualified, is_scope) = match adapter {
            "python" => {
                let (keyword, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
                if keyword != "def" && keyword != "class" {
                    continue;
                }
                let name = rest.split(['(', ':']).next().unwrap_or_default().trim();
                if name.is_empty() {
                    continue;
                }
                let qualified = scopes
                    .iter()
                    .map(|(_, scope)| scope.as_str())
                    .chain(std::iter::once(name))
                    .collect::<Vec<_>>()
                    .join("::");
                (name.to_owned(), qualified, keyword == "class")
            }
            "go" => {
                if let Some(rest) = trimmed.strip_prefix("type ") {
                    let name = rest.split_whitespace().next().unwrap_or_default();
                    if name.is_empty() {
                        continue;
                    }
                    (name.to_owned(), name.to_owned(), false)
                } else if let Some(rest) = trimmed.strip_prefix("func ") {
                    let (receiver, method) = if rest.starts_with('(') {
                        let Some(close) = rest.find(')') else {
                            continue;
                        };
                        let receiver = rest[1..close]
                            .split_whitespace()
                            .last()
                            .unwrap_or_default()
                            .trim_start_matches('*');
                        (Some(receiver), rest[close + 1..].trim_start())
                    } else {
                        (None, rest)
                    };
                    let name = method.split(['(', ' ']).next().unwrap_or_default();
                    if name.is_empty() {
                        continue;
                    }
                    let qualified = receiver
                        .filter(|receiver| !receiver.is_empty())
                        .map_or_else(|| name.to_owned(), |receiver| format!("{receiver}::{name}"));
                    (name.to_owned(), qualified, false)
                } else {
                    continue;
                }
            }
            "shell" => {
                let function_form = trimmed.strip_prefix("function ").map(str::trim_start);
                let candidate = function_form.unwrap_or(trimmed);
                let name = candidate.split(['(', ' ', '{']).next().unwrap_or_default();
                let suffix = &candidate[name.len()..];
                let is_function = suffix.trim_start().starts_with("()")
                    || function_form.is_some_and(|_| suffix.trim_start().starts_with('{'));
                if name.is_empty() || !is_function {
                    continue;
                }
                (name.to_owned(), name.to_owned(), false)
            }
            _ => continue,
        };
        declarations.push((
            qualified,
            line_index,
            if test_file || name.starts_with("test") {
                ArtifactExposure::Test
            } else {
                ArtifactExposure::Private
            },
        ));
        if is_scope {
            scopes.push((indent, name));
        }
    }
    let mut units = Vec::new();
    for (identity, line_index, exposure) in declarations {
        let start = line_start_offset(&source, line_index);
        let end = start + lines[line_index].len();
        let excerpt = &source[start..end];
        units.push(ArtifactUnit {
            adapter: adapter.into(),
            path: repo_path.clone(),
            identity: format!("{adapter}:{}::{identity}", repo_path.to_string_lossy()),
            kind: ArtifactUnitKind::Symbol,
            exposure,
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: start,
                byte_end: end,
                line_start: line_index + 1,
                line_end: line_index + 1,
            },
            digest: digest(excerpt.as_bytes()),
            structural_digest: structural_digest(
                excerpt,
                identity.rsplit("::").next().unwrap_or(&identity),
            ),
            native_test: None,
            native_test_applicability: None,
        });
    }
    Ok(units)
}

fn line_start_offset(source: &str, line_index: usize) -> usize {
    source
        .lines()
        .take(line_index)
        .map(|line| line.len() + 1)
        .sum()
}

fn test_unit(
    adapter: &str,
    path: RepoPath,
    source: &str,
    test: TestResolution,
    reachability: ArtifactReachability,
) -> ArtifactUnit {
    let excerpt = &source[test.byte_start..test.byte_end];
    let native_test = NativeTestIdentity {
        provider: test.provider,
        name: test.identity,
        suite: test.suite,
        project: test.project,
        harness: test.harness,
    };
    let identity = format!(
        "{adapter}:{}::test::{}",
        path.to_string_lossy(),
        serde_json::to_string(&native_test).expect("native test identity is serializable"),
    );
    ArtifactUnit {
        adapter: adapter.into(),
        path: path.clone(),
        identity,
        kind: ArtifactUnitKind::Symbol,
        exposure: ArtifactExposure::Test,
        reachability,
        span: SourceSpan {
            byte_start: test.byte_start,
            byte_end: test.byte_end,
            line_start: test.line_start,
            line_end: test.line_end,
        },
        digest: digest(excerpt.as_bytes()),
        structural_digest: structural_digest(excerpt, &native_test.name),
        native_test: Some(native_test),
        native_test_applicability: None,
    }
}

fn javascript_declaration_names(
    source: &str,
    declaration: Node<'_>,
    exported: bool,
    span: Node<'_>,
    add_symbol: &mut impl FnMut(&str, bool, Node<'_>),
) {
    match declaration.kind() {
        "function_declaration"
        | "class_declaration"
        | "interface_declaration"
        | "type_alias_declaration"
        | "enum_declaration"
        | "internal_module" => {
            if let Some(name) = declaration.child_by_field_name("name") {
                add_symbol(&source[name.byte_range()], exported, span);
            }
        }
        "lexical_declaration" | "variable_declaration" => {
            for declarator in declaration.named_children(&mut declaration.walk()) {
                if declarator.kind() != "variable_declarator" {
                    continue;
                }
                if let Some(name) = declarator.child_by_field_name("name") {
                    javascript_pattern_names(source, name, exported, span, add_symbol);
                }
            }
        }
        "ambient_declaration" => {
            for child in declaration.named_children(&mut declaration.walk()) {
                javascript_declaration_names(source, child, exported, span, add_symbol);
            }
        }
        _ => {}
    }
}

fn javascript_pattern_names(
    source: &str,
    pattern: Node<'_>,
    exported: bool,
    span: Node<'_>,
    add_symbol: &mut impl FnMut(&str, bool, Node<'_>),
) {
    if pattern.kind() == "identifier" || pattern.kind().ends_with("_identifier_pattern") {
        add_symbol(&source[pattern.byte_range()], exported, span);
        return;
    }
    for child in pattern.named_children(&mut pattern.walk()) {
        javascript_pattern_names(source, child, exported, span, add_symbol);
    }
}

/// Rust inventory uses the syntax tree rather than line-oriented symbol
/// searches. Every declared item receives an exact identity and source span.
pub struct RustInventoryProvider {
    settings: serde_yaml::Value,
}

struct ConfiguredRustInventoryProvider {
    roots: Vec<RepoPath>,
    settings: serde_yaml::Value,
}

impl InventoryProvider for RustInventoryProvider {
    fn discover(&self, context: &InventoryContext) -> Result<InventoryFragment> {
        discover_rust(context, &[], &self.settings)
    }
}

impl InventoryProvider for ConfiguredRustInventoryProvider {
    fn discover(&self, context: &InventoryContext) -> Result<InventoryFragment> {
        discover_rust(context, &self.roots, &self.settings)
    }
}

fn discover_rust(
    context: &InventoryContext,
    configured_roots: &[RepoPath],
    settings: &serde_yaml::Value,
) -> Result<InventoryFragment> {
    let mode = settings
        .get("mode")
        .and_then(serde_yaml::Value::as_str)
        .unwrap_or("production");
    let test_mode = mode == "test";
    // Test and production inventories use separate cfg evaluation. Root
    // discovery still honors the independent `include_tests` setting below.
    let cfg = cfg_context(settings, test_mode, &context.profile, None);
    let mut reachability = RustReachability {
        context,
        files: BTreeMap::new(),
        support: BTreeSet::new(),
        stack: BTreeSet::new(),
        incomplete_scopes: BTreeSet::new(),
    };
    let cargo_targets = cargo_target_harnesses(context, settings)?;
    let target_harnesses = cargo_targets.as_ref();
    let has_cargo_scope = target_harnesses.is_some();
    let include_tests = settings
        .get("include_tests")
        .and_then(serde_yaml::Value::as_bool)
        .unwrap_or(test_mode);
    let mut roots: Vec<_> = if configured_roots.is_empty() {
        target_harnesses
            .into_iter()
            .flat_map(|targets| targets.keys().cloned())
            .collect()
    } else {
        configured_roots
            .iter()
            .map(|root| context.workspace_root.join(root.as_path()))
            .collect()
    };
    if let Some(additional) = settings
        .get("additional_roots")
        .and_then(serde_yaml::Value::as_sequence)
    {
        roots.extend(
            additional
                .iter()
                .filter_map(serde_yaml::Value::as_str)
                .filter_map(|path| RepoPath::new(path).ok())
                .map(|path| context.workspace_root.join(path.as_path())),
        );
    }
    roots.sort();
    roots.dedup();
    let mut incomplete_scopes = BTreeSet::new();
    if include_tests {
        for (source, targets) in target_harnesses
            .into_iter()
            .flat_map(|targets| targets.iter())
        {
            let source = source.canonicalize().unwrap_or_else(|_| source.clone());
            if inventory_path_is_excluded(&context.workspace_root, &source, &context.excludes) {
                continue;
            }
            if !roots.iter().any(|root| {
                let root = root.canonicalize().unwrap_or_else(|_| root.clone());
                source == root || (root.is_dir() && source.starts_with(root))
            }) {
                continue;
            }
            for target in targets.values() {
                if matches!(
                    target.native_test_discovery,
                    CargoNativeTestDiscovery::Custom | CargoNativeTestDiscovery::Unknown
                ) {
                    incomplete_scopes.insert(InventoryScopeAssessment {
                        provider: "rust".into(),
                        scope: target.scope.clone(),
                        root: None,
                        status: InventoryScopeStatus::Partial,
                    });
                }
            }
        }
    }
    if roots.is_empty() && !has_cargo_scope {
        let mut files = Vec::new();
        collect_matching(
            &context.workspace_root,
            &context.workspace_root,
            &["rs".into()],
            &context.excludes,
            &mut files,
        )?;
        for file in files {
            reachability.files.insert(
                file,
                RustFile {
                    public: true,
                    symbol_contexts: BTreeMap::from([(cfg.clone(), Some(true))]),
                    tests: BTreeMap::from([(
                        (Vec::new(), None),
                        RustTestContext {
                            active: Some(true),
                            cfg: cfg.clone(),
                        },
                    )]),
                },
            );
        }
    } else {
        for root in roots {
            if root.is_dir() {
                if let Some(targets) = target_harnesses {
                    let scope = root.canonicalize().unwrap_or_else(|_| root.clone());
                    let target_roots = targets
                        .iter()
                        .filter(|(source, _)| {
                            source
                                .canonicalize()
                                .unwrap_or_else(|_| (*source).clone())
                                .starts_with(&scope)
                        })
                        .collect::<Vec<_>>();
                    anyhow::ensure!(
                        !target_roots.is_empty(),
                        "Rust inventory directory {} contains no Cargo target source files",
                        root.display()
                    );
                    for (source, harnesses) in target_roots {
                        let parent = source.parent().context("Rust target has no parent")?;
                        for (harness, target) in harnesses {
                            reachability.collect_file(
                                source,
                                RustModule {
                                    directory: parent.into(),
                                    path_base: parent.into(),
                                    names: Vec::new(),
                                    harness: Some(harness.clone()),
                                    public: true,
                                    active: target.active,
                                    scope: Some(target.scope.clone()),
                                    collect_native_tests: target.native_test_discovery
                                        == CargoNativeTestDiscovery::Libtest,
                                    cfg: cfg_context(
                                        settings,
                                        test_mode,
                                        &context.profile,
                                        Some(&target.features),
                                    ),
                                },
                            )?;
                        }
                    }
                    continue;
                }
                let mut source_files = Vec::new();
                collect_matching(
                    &context.workspace_root,
                    &root,
                    &["rs".into()],
                    &context.excludes,
                    &mut source_files,
                )?;
                anyhow::ensure!(
                    source_files.is_empty(),
                    "Rust inventory directory {} has Rust sources but no Cargo manifest to identify crate roots; configure explicit Rust source files",
                    root.display()
                );
                continue;
            }
            let parent = root.parent().context("Rust target has no parent")?;
            let harnesses = target_harnesses
                .and_then(|targets| targets.get(&root))
                .map(|values| {
                    values
                        .iter()
                        .map(|(harness, target)| {
                            (
                                Some(harness.clone()),
                                cfg_context(
                                    settings,
                                    test_mode,
                                    &context.profile,
                                    Some(&target.features),
                                ),
                                target.active,
                                target.native_test_discovery == CargoNativeTestDiscovery::Libtest,
                                Some(target.scope.clone()),
                            )
                        })
                        .collect()
                })
                .unwrap_or_else(|| vec![(None, cfg.clone(), Some(true), !has_cargo_scope, None)]);
            for (harness, target_cfg, target_active, collect_native_tests, scope) in harnesses {
                reachability.collect_file(
                    &root,
                    RustModule {
                        directory: parent.into(),
                        path_base: parent.into(),
                        names: Vec::new(),
                        harness,
                        public: true,
                        active: target_active,
                        scope,
                        collect_native_tests,
                        cfg: target_cfg,
                    },
                )?;
            }
        }
    }
    let mut units = Vec::new();
    for (path, file) in reachability.files {
        let source = String::from_utf8(read_bytes(context, &path)?)
            .with_context(|| format!("read Rust source {}", path.display()))?;
        let syntax = syn::parse_file(&source)
            .with_context(|| format!("parse Rust source {}", path.display()))?;
        let relative = path
            .strip_prefix(&context.workspace_root)
            .context("Rust inventory path escaped workspace")?;
        let repo_path = RepoPath::from_path(relative)
            .map_err(|error| anyhow::anyhow!("Rust path {path:?}: {error}"))?;
        units.push(unit(context, "rust", path.clone())?);
        let is_test_file = relative.components().any(|component| {
            component.as_os_str() == "tests" || component.as_os_str() == "benches"
        });
        let mut source_units = BTreeMap::<(String, usize, usize), ArtifactUnit>::new();
        for (symbol_cfg, active) in &file.symbol_contexts {
            let mut visitor = RustVisitor {
                adapter: "rust".into(),
                path: repo_path.clone(),
                source: &source,
                offsets: line_offsets(&source),
                units: Vec::new(),
                module_path: vec![module_name(&path)],
                impl_type: None,
                attributes: Vec::new(),
                current_active: *active == Some(true),
                inline_module_active: Some(true),
                test_module_active: None,
                test_file: is_test_file,
                cfg: symbol_cfg,
                profile: &context.profile,
                public_module: file.public,
                trait_public: false,
                test_harnesses: vec![None],
                collect_native_tests: false,
                native_test_modules: Vec::new(),
            };
            visitor.visit_file(&syntax);
            for unit in visitor.units {
                let key = (
                    unit.identity.clone(),
                    unit.span.byte_start,
                    unit.span.byte_end,
                );
                source_units
                    .entry(key)
                    .and_modify(|existing| {
                        if unit.reachability == ArtifactReachability::Active {
                            *existing = unit.clone();
                        }
                    })
                    .or_insert(unit);
            }
        }
        units.extend(source_units.into_values());
        for ((module_names, harness), test_context) in &file.tests {
            let mut test_visitor = RustVisitor {
                adapter: "rust".into(),
                path: repo_path.clone(),
                source: &source,
                offsets: line_offsets(&source),
                units: Vec::new(),
                module_path: vec!["crate".into()],
                impl_type: None,
                attributes: Vec::new(),
                current_active: test_context.active == Some(true),
                inline_module_active: Some(true),
                test_module_active: test_context.active,
                test_file: is_test_file,
                cfg: &test_context.cfg,
                profile: &context.profile,
                public_module: file.public,
                trait_public: false,
                test_harnesses: vec![harness.clone()],
                collect_native_tests: true,
                native_test_modules: module_names.clone(),
            };
            test_visitor.visit_file(&syntax);
            units.extend(test_visitor.units);
        }
    }
    for path in reachability.support {
        units.push(support_unit(context, path)?);
    }
    incomplete_scopes.extend(reachability.incomplete_scopes);
    Ok(InventoryFragment {
        units,
        incomplete_scopes: incomplete_scopes.into_iter().collect(),
    })
}

fn support_unit(context: &InventoryContext, path: PathBuf) -> Result<ArtifactUnit> {
    let root = &context.workspace_root;
    let relative = path
        .strip_prefix(root)
        .context("included support path escaped workspace")?;
    let repo_path = RepoPath::from_path(relative)
        .map_err(|error| anyhow::anyhow!("support path {path:?}: {error}"))?;
    let bytes = read_bytes(context, &path)?;
    Ok(ArtifactUnit {
        adapter: "rust".into(),
        path: repo_path.clone(),
        identity: format!("rust:{}::support", repo_path.to_string_lossy()),
        kind: ArtifactUnitKind::Generated,
        exposure: ArtifactExposure::Support,
        reachability: ArtifactReachability::Active,
        span: SourceSpan {
            byte_start: 0,
            byte_end: bytes.len(),
            line_start: 1,
            line_end: 1,
        },
        digest: digest(&bytes),
        structural_digest: digest(&bytes),
        native_test: None,
        native_test_applicability: None,
    })
}

struct RustVisitor<'a> {
    adapter: String,
    path: RepoPath,
    source: &'a str,
    offsets: Vec<usize>,
    units: Vec<ArtifactUnit>,
    module_path: Vec<String>,
    impl_type: Option<String>,
    attributes: Vec<String>,
    current_active: bool,
    inline_module_active: Option<bool>,
    test_module_active: Option<bool>,
    test_file: bool,
    cfg: &'a CfgContext,
    profile: &'a str,
    public_module: bool,
    trait_public: bool,
    test_harnesses: Vec<Option<String>>,
    collect_native_tests: bool,
    native_test_modules: Vec<String>,
}

impl<'ast> syn::visit::Visit<'ast> for RustVisitor<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let previous = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        let active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.current_active = active;
        self.add(&item.sig.ident.to_string(), &item.vis, item.span(), true);
        if self.collect_native_tests
            && rust_test_attribute_status(&item.attrs, self.cfg) == Some(true)
        {
            let start = item.span().start();
            let end = item.span().end();
            let mut identity = self.native_test_modules.clone();
            identity.extend(self.module_path.iter().skip(1).cloned());
            identity.push(item.sig.ident.to_string());
            self.units.push(test_unit(
                "rust",
                self.path.clone(),
                self.source,
                TestResolution {
                    identity: identity.join("::"),
                    suite: Vec::new(),
                    provider: "rust".into(),
                    project: None,
                    harness: self.test_harnesses.first().cloned().flatten(),
                    byte_start: line_column_to_byte(self.source, &self.offsets, start),
                    byte_end: line_column_to_byte(self.source, &self.offsets, end),
                    line_start: start.line.max(1),
                    line_end: end.line.max(start.line.max(1)),
                },
                test_reachability(
                    and_cfg(
                        self.test_module_active,
                        and_cfg(
                            self.inline_module_active,
                            rust_item_cfg(&item.attrs, self.cfg),
                        ),
                    ),
                    ignore_attribute_status(&item.attrs, Some(self.cfg)),
                    self.profile,
                    &self.attributes,
                ),
            ));
        }
        // Function bodies can contain local items (for example `const KNOWN`
        // helper tables). They are not module-level semantic targets and
        // would otherwise collide with an item in a different function.
        self.attributes = previous;
        self.current_active = previous_active;
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        let previous = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        self.current_active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.add(&item.ident.to_string(), &item.vis, item.span(), true);
        if self.current_active {
            syn::visit::visit_item_struct(self, item);
        }
        self.attributes = previous;
        self.current_active = previous_active;
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        let previous = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        self.current_active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.add(&item.ident.to_string(), &item.vis, item.span(), true);
        if self.current_active {
            syn::visit::visit_item_enum(self, item);
        }
        self.attributes = previous;
        self.current_active = previous_active;
    }

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        self.visit_named_item(
            &item.attrs,
            &item.ident.to_string(),
            &item.vis,
            item.span(),
            |this| {
                syn::visit::visit_item_const(this, item);
            },
        );
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        self.visit_named_item(
            &item.attrs,
            &item.ident.to_string(),
            &item.vis,
            item.span(),
            |this| {
                syn::visit::visit_item_static(this, item);
            },
        );
    }

    fn visit_item_type(&mut self, item: &'ast syn::ItemType) {
        self.visit_named_item(
            &item.attrs,
            &item.ident.to_string(),
            &item.vis,
            item.span(),
            |this| {
                syn::visit::visit_item_type(this, item);
            },
        );
    }

    fn visit_item_union(&mut self, item: &'ast syn::ItemUnion) {
        self.visit_named_item(
            &item.attrs,
            &item.ident.to_string(),
            &item.vis,
            item.span(),
            |this| {
                syn::visit::visit_item_union(this, item);
            },
        );
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        let previous_attributes = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        let active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.current_active = active;
        self.add(&item.ident.to_string(), &item.vis, item.span(), true);
        let previous = self.impl_type.replace(format!("trait({})", item.ident));
        let previous_trait_public = self.trait_public;
        self.trait_public = self.public_module && matches!(item.vis, syn::Visibility::Public(_));
        syn::visit::visit_item_trait(self, item);
        self.impl_type = previous;
        self.trait_public = previous_trait_public;
        self.attributes = previous_attributes;
        self.current_active = previous_active;
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let previous_active = self.current_active;
        self.current_active = previous_active && cfg_active(&item.attrs, self.cfg);
        let type_name = item.self_ty.to_token_stream().to_string().replace(' ', "");
        let type_name = type_name.split('<').next().unwrap_or(&type_name).to_owned();
        let trait_name = item
            .trait_
            .as_ref()
            .map(|(path, _)| path.to_token_stream().to_string().replace(' ', ""));
        let type_name = trait_name
            .map(|name| format!("{name}for{type_name}"))
            .unwrap_or(type_name);
        let previous = self.impl_type.replace(type_name);
        let previous_attributes = self.attributes.clone();
        self.attributes = attribute_keys(&item.attrs);
        syn::visit::visit_item_impl(self, item);
        self.impl_type = previous;
        self.attributes = previous_attributes;
        self.current_active = previous_active;
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        let previous_attributes = self.attributes.clone();
        let previous_active = self.current_active;
        let previous_inline_active = self.inline_module_active;
        self.inline_module_active = and_cfg(
            self.inline_module_active,
            rust_item_cfg(&item.attrs, self.cfg),
        );
        self.attributes = attribute_keys(&item.attrs);
        let active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.current_active = active;
        self.add(&item.ident.to_string(), &item.vis, item.span(), true);
        let previous_len = self.module_path.len();
        let previous_public = self.public_module;
        self.module_path.push(item.ident.to_string());
        self.public_module = self.public_module && matches!(item.vis, syn::Visibility::Public(_));
        syn::visit::visit_item_mod(self, item);
        self.module_path.truncate(previous_len);
        self.public_module = previous_public;
        self.attributes = previous_attributes;
        self.current_active = previous_active;
        self.inline_module_active = previous_inline_active;
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        let previous = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        let active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.current_active = active;
        self.add(&item.sig.ident.to_string(), &item.vis, item.span(), true);
        self.attributes = previous;
        self.current_active = previous_active;
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        let previous = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        let active = previous_active && cfg_active(&item.attrs, self.cfg);
        self.current_active = active;
        self.add(
            &item.sig.ident.to_string(),
            &syn::Visibility::Inherited,
            item.span(),
            true,
        );
        if active {
            syn::visit::visit_trait_item_fn(self, item);
        }
        self.attributes = previous;
        self.current_active = previous_active;
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        if !self.public_module || !matches!(item.vis, syn::Visibility::Public(_)) {
            return;
        }
        let previous = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(&item.attrs);
        self.current_active = previous_active && cfg_active(&item.attrs, self.cfg);
        let mut names = Vec::new();
        collect_use_names(&item.tree, &mut names);
        for name in names {
            self.add(&name, &item.vis, item.span(), true);
        }
        self.attributes = previous;
        self.current_active = previous_active;
    }
}

fn collect_use_names(tree: &syn::UseTree, names: &mut Vec<String>) {
    match tree {
        syn::UseTree::Path(path) => collect_use_names(&path.tree, names),
        syn::UseTree::Name(name) => names.push(name.ident.to_string()),
        syn::UseTree::Rename(rename) => names.push(rename.rename.to_string()),
        syn::UseTree::Glob(_) => {}
        syn::UseTree::Group(group) => {
            for item in &group.items {
                collect_use_names(item, names);
            }
        }
    }
}

impl RustVisitor<'_> {
    fn visit_named_item(
        &mut self,
        attributes: &[syn::Attribute],
        name: &str,
        visibility: &syn::Visibility,
        span: proc_macro2::Span,
        visit: impl FnOnce(&mut Self),
    ) {
        let previous_attributes = self.attributes.clone();
        let previous_active = self.current_active;
        self.attributes = attribute_keys(attributes);
        self.current_active = previous_active && cfg_active(attributes, self.cfg);
        self.add(name, visibility, span, true);
        if self.current_active {
            visit(self);
        }
        self.attributes = previous_attributes;
        self.current_active = previous_active;
    }

    fn add(
        &mut self,
        name: &str,
        visibility: &syn::Visibility,
        span: proc_macro2::Span,
        public_entrypoint: bool,
    ) {
        if self.collect_native_tests {
            return;
        }
        let start = span.start();
        let end = span.end();
        let line_start = start.line.max(1);
        let line_end = end.line.max(line_start);
        let byte_start = self.offsets.get(line_start - 1).copied().unwrap_or(0) + start.column;
        let byte_end = (self
            .offsets
            .get(line_end - 1)
            .copied()
            .unwrap_or(self.source.len())
            + end.column)
            .min(self.source.len());
        let excerpt = self.source.get(byte_start..byte_end).unwrap_or_default();
        self.units.push(ArtifactUnit {
            adapter: self.adapter.clone(),
            path: self.path.clone(),
            identity: format!(
                "rust:{}::{}",
                self.path.to_string_lossy(),
                self.semantic_name(name)
            ),
            kind: ArtifactUnitKind::Symbol,
            exposure: if self.test_file
                || self
                    .attributes
                    .iter()
                    .any(|attribute| attribute.contains("cfg(test)"))
            {
                ArtifactExposure::Test
            } else if public_entrypoint
                && self.public_module
                && (matches!(visibility, syn::Visibility::Public(_))
                    || (self.trait_public && matches!(visibility, syn::Visibility::Inherited)))
            {
                ArtifactExposure::Public
            } else {
                ArtifactExposure::Private
            },
            reachability: if self.current_active {
                ArtifactReachability::Active
            } else {
                ArtifactReachability::Conditional {
                    profile: if self.attributes.is_empty() {
                        self.profile.to_owned()
                    } else {
                        self.attributes.join(",")
                    },
                }
            },
            span: SourceSpan {
                byte_start,
                byte_end,
                line_start,
                line_end,
            },
            digest: digest(excerpt.as_bytes()),
            structural_digest: structural_digest(excerpt, name),
            native_test: None,
            native_test_applicability: None,
        });
    }

    fn semantic_name(&self, name: &str) -> String {
        let mut path = self.module_path.join("::");
        if let Some(impl_type) = &self.impl_type {
            path.push_str("::impl(");
            path.push_str(impl_type);
            path.push(')');
        }
        path.push_str("::");
        path.push_str(name);
        if !self.attributes.is_empty() {
            path.push('[');
            path.push_str(&self.attributes.join(","));
            path.push(']');
        }
        path
    }
}

fn cfg_active(attributes: &[syn::Attribute], cfg: &CfgContext) -> bool {
    rust_item_cfg(attributes, cfg) == Some(true)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CfgContext {
    values: BTreeSet<String>,
    target_arch_known: bool,
    features_known: bool,
    unknown_features: BTreeSet<String>,
}

fn cfg_context(
    settings: &serde_yaml::Value,
    test_mode: bool,
    profile: &str,
    resolved_features: Option<&CargoFeatureState>,
) -> CfgContext {
    let mut values = BTreeSet::new();
    let features_known = resolved_features.is_some()
        || settings
            .get("features")
            .and_then(serde_yaml::Value::as_sequence)
            .is_some();
    if test_mode {
        values.insert("test".into());
    } else {
        values.insert("not(test)".into());
    }
    // `debug_assertions` belongs to the inspected Cargo profile, never to the
    // Mitase binary that happens to be running this inventory.
    if !matches!(profile, "release" | "production") {
        values.insert("debug_assertions".into());
    }
    let configured_target = settings
        .get("target")
        .and_then(serde_yaml::Value::as_str)
        .map(str::to_owned)
        .or_else(|| std::env::var("TARGET").ok());
    let target = configured_target
        .clone()
        .unwrap_or_else(|| std::env::consts::ARCH.into())
        .to_ascii_lowercase();
    let triple_arch = target.split('-').next().unwrap_or(std::env::consts::ARCH);
    let target_arch = rust_target_arch(triple_arch);
    if let Some(arch) = target_arch {
        values.insert(format!("target_arch={arch}"));
    }
    let os = if target.contains("windows") {
        "windows"
    } else if target.contains("darwin") {
        "macos"
    } else if target.contains("visionos") {
        "visionos"
    } else if target.contains("watchos") {
        "watchos"
    } else if target.contains("tvos") {
        "tvos"
    } else if target.contains("ios") {
        "ios"
    } else if target.contains("android") {
        "android"
    } else if target.contains("linux") {
        "linux"
    } else if target.contains("freebsd") {
        "freebsd"
    } else if target.contains("openbsd") {
        "openbsd"
    } else if target.contains("netbsd") {
        "netbsd"
    } else if target.contains("dragonfly") {
        "dragonfly"
    } else if target.contains("solaris") {
        "solaris"
    } else if target.contains("illumos") {
        "illumos"
    } else if target.contains("haiku") {
        "haiku"
    } else if target.contains("aix") {
        "aix"
    } else if target.contains("hurd") {
        "hurd"
    } else if target.contains("fuchsia") {
        "fuchsia"
    } else if target.contains("emscripten") {
        "emscripten"
    } else if target.contains("wasi") {
        "wasi"
    } else if target.contains("wasm") {
        "unknown"
    } else if target.split('-').any(|component| component == "none") {
        "none"
    } else if configured_target.is_some() {
        "unknown"
    } else {
        std::env::consts::OS
    };
    values.insert(format!("target_os={os}"));
    if os == "windows" {
        values.insert("windows".into());
        values.insert("target_family=windows".into());
    } else {
        if target.starts_with("wasm") || matches!(os, "emscripten" | "wasi") {
            values.insert("target_family=wasm".into());
        }
        if matches!(
            os,
            "linux"
                | "macos"
                | "ios"
                | "tvos"
                | "watchos"
                | "visionos"
                | "android"
                | "freebsd"
                | "openbsd"
                | "netbsd"
                | "dragonfly"
                | "solaris"
                | "illumos"
                | "haiku"
                | "aix"
                | "hurd"
                | "fuchsia"
                | "emscripten"
        ) {
            values.insert("unix".into());
            values.insert("target_family=unix".into());
        }
    }
    let unknown_features = if let Some(features) = resolved_features {
        values.extend(
            features
                .enabled
                .iter()
                .map(|feature| format!("feature={feature}")),
        );
        features.unknown.clone()
    } else {
        for feature in settings
            .get("features")
            .and_then(serde_yaml::Value::as_sequence)
            .into_iter()
            .flatten()
            .filter_map(serde_yaml::Value::as_str)
        {
            values.insert(format!("feature={feature}"));
        }
        BTreeSet::new()
    };
    CfgContext {
        values,
        target_arch_known: target_arch.is_some(),
        features_known,
        unknown_features,
    }
}

fn rust_target_arch(triple_arch: &str) -> Option<&str> {
    match triple_arch {
        "i386" | "i486" | "i586" | "i686" => Some("x86"),
        "x86_64h" => Some("x86_64"),
        "aarch64_be" => Some("aarch64"),
        "armeb" => Some("arm"),
        value if value.starts_with("armv") || value.starts_with("thumb") => Some("arm"),
        "powerpc64le" => Some("powerpc64"),
        "mipsel" => Some("mips"),
        "mips64el" => Some("mips64"),
        "mipsisa32r6" | "mipsisa32r6el" => Some("mips32r6"),
        "mipsisa64r6" | "mipsisa64r6el" => Some("mips64r6"),
        _ if triple_arch.starts_with("riscv32") => Some("riscv32"),
        _ if triple_arch.starts_with("riscv64") => Some("riscv64"),
        _ if triple_arch.starts_with("amdgcn") => Some("amdgpu"),
        "aarch64" | "arm" | "arm64ec" | "avr" | "bpf" | "csky" | "hexagon" | "loongarch32"
        | "loongarch64" | "m68k" | "mips" | "mips32r6" | "mips64" | "mips64r6" | "msp430"
        | "nvptx64" | "powerpc" | "powerpc64" | "riscv32" | "riscv64" | "s390x" | "sparc"
        | "sparc64" | "wasm32" | "wasm64" | "x86" | "x86_64" | "xcore" | "xtensa" => {
            Some(triple_arch)
        }
        _ => None,
    }
}

fn cfg_eval_known(meta: &Meta, cfg: &CfgContext) -> Option<bool> {
    match meta {
        Meta::Path(path) => {
            let name = path.to_token_stream().to_string();
            matches!(
                name.as_str(),
                "test" | "debug_assertions" | "unix" | "windows"
            )
            .then(|| cfg.values.contains(&name))
        }
        Meta::NameValue(value) => {
            let key = value.path.to_token_stream().to_string();
            if !matches!(
                key.as_str(),
                "feature" | "target_arch" | "target_os" | "target_family"
            ) {
                return None;
            }
            let value = match &value.value {
                syn::Expr::Lit(expression) => expression.lit.to_token_stream().to_string(),
                expression => expression.to_token_stream().to_string(),
            };
            let value = value.trim_matches('"');
            if key == "feature" {
                if cfg.values.contains(&format!("feature={value}")) {
                    Some(true)
                } else if cfg.unknown_features.contains(value) || !cfg.features_known {
                    None
                } else {
                    Some(false)
                }
            } else if key == "target_arch" && !cfg.target_arch_known {
                None
            } else {
                Some(cfg.values.contains(&format!("{key}={value}")))
            }
        }
        Meta::List(list) => {
            let nested = Punctuated::<Meta, Token![,]>::parse_terminated
                .parse2(list.tokens.clone())
                .ok()?;
            let results = nested
                .iter()
                .map(|meta| cfg_eval_known(meta, cfg))
                .collect::<Vec<_>>();
            match list.path.get_ident()?.to_string().as_str() {
                "all" => {
                    if results.contains(&Some(false)) {
                        Some(false)
                    } else if results.iter().all(Option::is_some) {
                        Some(true)
                    } else {
                        None
                    }
                }
                "any" => {
                    if results.contains(&Some(true)) {
                        Some(true)
                    } else if results.iter().all(Option::is_some) {
                        Some(false)
                    } else {
                        None
                    }
                }
                "not" => results.first().copied().flatten().map(|value| !value),
                _ => None,
            }
        }
    }
}

fn rust_test_attribute_status(attributes: &[syn::Attribute], cfg: &CfgContext) -> Option<bool> {
    fn meta_status(meta: &Meta, cfg: &CfgContext) -> Option<bool> {
        if is_known_rust_test_attribute(meta.path()) {
            return Some(true);
        }
        let Meta::List(list) = meta else {
            return Some(false);
        };
        if !list.path.is_ident("cfg_attr") {
            return Some(false);
        }
        let args = cfg_attribute_args(list);
        let (condition, nested) = args.split_first()?;
        let nested_status = nested
            .iter()
            .map(|attribute| meta_status(attribute, cfg))
            .fold(Some(false), or_cfg);
        match cfg_eval_known(condition, cfg) {
            Some(true) => nested_status,
            Some(false) => Some(false),
            None if nested_status == Some(false) => Some(false),
            None => None,
        }
    }

    attributes
        .iter()
        .map(|attribute| meta_status(&attribute.meta, cfg))
        .fold(Some(false), or_cfg)
}

/// Return whether a Rust attribute is known to register a standard libtest test.
///
/// Tokio's `#[tokio::test]` macro expands to a built-in `#[test]` function. Do
/// not infer native tests from arbitrary namespaced `::test` attributes: their
/// expansion and runner identity are not known to static inventory.
fn is_known_rust_test_attribute(path: &syn::Path) -> bool {
    path.is_ident("test")
        || (path.segments.len() == 2
            && path.segments[0].ident == "tokio"
            && path.segments[1].ident == "test")
}

fn rust_meta_may_affect_inventory(meta: &Meta, cfg: &CfgContext) -> bool {
    if is_known_rust_test_attribute(meta.path()) || meta.path().is_ident("path") {
        return true;
    }
    let Meta::List(list) = meta else {
        return false;
    };
    let args = cfg_attribute_args(list);
    if list.path.is_ident("cfg") {
        return args
            .first()
            .is_none_or(|condition| cfg_eval_known(condition, cfg) != Some(true));
    }
    if list.path.is_ident("cfg_attr") {
        let Some((condition, nested)) = args.split_first() else {
            return true;
        };
        return match cfg_eval_known(condition, cfg) {
            Some(false) => false,
            Some(true) | None => nested
                .iter()
                .any(|meta| rust_meta_may_affect_inventory(meta, cfg)),
        };
    }
    false
}

fn rust_attribute_has_unknown_inventory_effect(
    attribute: &syn::Attribute,
    cfg: &CfgContext,
) -> bool {
    let Meta::List(list) = &attribute.meta else {
        return false;
    };
    let args = cfg_attribute_args(list);
    if list.path.is_ident("cfg") {
        return args
            .first()
            .is_none_or(|condition| cfg_eval_known(condition, cfg).is_none());
    }
    if !list.path.is_ident("cfg_attr") {
        return false;
    }
    let Some((condition, nested)) = args.split_first() else {
        return true;
    };
    match cfg_eval_known(condition, cfg) {
        Some(false) => false,
        Some(true) => nested.iter().any(|meta| {
            let nested_attribute = syn::Attribute {
                pound_token: Default::default(),
                style: syn::AttrStyle::Outer,
                bracket_token: Default::default(),
                meta: meta.clone(),
            };
            rust_attribute_has_unknown_inventory_effect(&nested_attribute, cfg)
        }),
        None => nested
            .iter()
            .any(|meta| rust_meta_may_affect_inventory(meta, cfg)),
    }
}

struct RustCfgInventoryInspector<'a> {
    cfg: &'a CfgContext,
    incomplete: bool,
    active: Option<bool>,
}

impl RustCfgInventoryInspector<'_> {
    fn inspect_attributes(&mut self, attributes: &[syn::Attribute]) {
        self.incomplete |= attributes
            .iter()
            .any(|attribute| rust_attribute_has_unknown_inventory_effect(attribute, self.cfg));
    }
}

impl<'ast> syn::visit::Visit<'ast> for RustCfgInventoryInspector<'_> {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if self.active == Some(false) {
            return;
        }
        let attributes = rust_item_attributes(item);
        let item_active = and_cfg(self.active, rust_item_cfg(attributes, self.cfg));
        if item_active == Some(false) {
            return;
        }
        self.inspect_attributes(attributes);
        let previous_active = self.active;
        self.active = item_active;
        syn::visit::visit_item(self, item);
        self.active = previous_active;
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        if self.active == Some(false) {
            return;
        }
        let attributes = rust_impl_item_attributes(item);
        let item_active = and_cfg(self.active, rust_item_cfg(attributes, self.cfg));
        if item_active == Some(false) {
            return;
        }
        self.inspect_attributes(attributes);
        let previous_active = self.active;
        self.active = item_active;
        syn::visit::visit_impl_item(self, item);
        self.active = previous_active;
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        if self.active == Some(false) {
            return;
        }
        let attributes = rust_trait_item_attributes(item);
        let item_active = and_cfg(self.active, rust_item_cfg(attributes, self.cfg));
        if item_active == Some(false) {
            return;
        }
        self.inspect_attributes(attributes);
        let previous_active = self.active;
        self.active = item_active;
        syn::visit::visit_trait_item(self, item);
        self.active = previous_active;
    }

    fn visit_foreign_item(&mut self, item: &'ast syn::ForeignItem) {
        if self.active == Some(false) {
            return;
        }
        let attributes = rust_foreign_item_attributes(item);
        let item_active = and_cfg(self.active, rust_item_cfg(attributes, self.cfg));
        if item_active == Some(false) {
            return;
        }
        self.inspect_attributes(attributes);
        let previous_active = self.active;
        self.active = item_active;
        syn::visit::visit_foreign_item(self, item);
        self.active = previous_active;
    }

    fn visit_item_fn(&mut self, _: &'ast syn::ItemFn) {}

    fn visit_impl_item_fn(&mut self, _: &'ast syn::ImplItemFn) {}

    fn visit_trait_item_fn(&mut self, _: &'ast syn::TraitItemFn) {}

    fn visit_foreign_item_fn(&mut self, _: &'ast syn::ForeignItemFn) {}
}

fn rust_item_attributes(item: &syn::Item) -> &[syn::Attribute] {
    match item {
        syn::Item::Const(item) => &item.attrs,
        syn::Item::Enum(item) => &item.attrs,
        syn::Item::ExternCrate(item) => &item.attrs,
        syn::Item::Fn(item) => &item.attrs,
        syn::Item::ForeignMod(item) => &item.attrs,
        syn::Item::Impl(item) => &item.attrs,
        syn::Item::Macro(item) => &item.attrs,
        syn::Item::Mod(item) => &item.attrs,
        syn::Item::Static(item) => &item.attrs,
        syn::Item::Struct(item) => &item.attrs,
        syn::Item::Trait(item) => &item.attrs,
        syn::Item::TraitAlias(item) => &item.attrs,
        syn::Item::Type(item) => &item.attrs,
        syn::Item::Union(item) => &item.attrs,
        syn::Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

fn rust_impl_item_attributes(item: &syn::ImplItem) -> &[syn::Attribute] {
    match item {
        syn::ImplItem::Const(item) => &item.attrs,
        syn::ImplItem::Fn(item) => &item.attrs,
        syn::ImplItem::Macro(item) => &item.attrs,
        syn::ImplItem::Type(item) => &item.attrs,
        _ => &[],
    }
}

fn rust_trait_item_attributes(item: &syn::TraitItem) -> &[syn::Attribute] {
    match item {
        syn::TraitItem::Const(item) => &item.attrs,
        syn::TraitItem::Fn(item) => &item.attrs,
        syn::TraitItem::Macro(item) => &item.attrs,
        syn::TraitItem::Type(item) => &item.attrs,
        _ => &[],
    }
}

fn rust_foreign_item_attributes(item: &syn::ForeignItem) -> &[syn::Attribute] {
    match item {
        syn::ForeignItem::Fn(item) => &item.attrs,
        syn::ForeignItem::Static(item) => &item.attrs,
        syn::ForeignItem::Type(item) => &item.attrs,
        syn::ForeignItem::Macro(item) => &item.attrs,
        _ => &[],
    }
}

fn rust_file_has_unknown_inventory_cfg(
    file: &syn::File,
    cfg: &CfgContext,
    active: Option<bool>,
) -> bool {
    let mut inspector = RustCfgInventoryInspector {
        cfg,
        incomplete: false,
        active: and_cfg(active, rust_item_cfg(&file.attrs, cfg)),
    };
    if inspector.active != Some(false) {
        inspector.inspect_attributes(&file.attrs);
        for item in &file.items {
            syn::visit::Visit::visit_item(&mut inspector, item);
        }
    }
    inspector.incomplete
}

fn attribute_keys(attributes: &[syn::Attribute]) -> Vec<String> {
    attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("cfg") || attribute.path().is_ident("path"))
        .map(|attribute| {
            attribute
                .meta
                .to_token_stream()
                .to_string()
                .replace(' ', "")
        })
        .collect()
}

fn line_offsets(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
        .collect()
}

fn digest(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(bytes);
    format_sha256(hash.finalize())
}

fn structural_digest(source: &str, declared_name: &str) -> String {
    // This digest is used only to corroborate a rename. It must therefore be
    // strictly more conservative than source equality: preserve every byte
    // (including literals, comments, and formatting) and replace only lexical
    // identifiers. This covers a declaration plus its references without
    // confusing a same-spelled string value with a rename.
    let mut normalized = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut offset = 0usize;
    while offset < bytes.len() {
        if matches!(bytes[offset], b'\'' | b'"' | b'`') {
            let quote = bytes[offset];
            let start = offset;
            offset += 1;
            while offset < bytes.len() {
                if bytes[offset] == b'\\' {
                    offset = (offset + 2).min(bytes.len());
                } else if bytes[offset] == quote {
                    offset += 1;
                    break;
                } else {
                    offset += 1;
                }
            }
            normalized.push_str(&source[start..offset]);
            continue;
        }
        if bytes[offset] == b'/' && bytes.get(offset + 1) == Some(&b'/') {
            let start = offset;
            offset = source[offset..]
                .find('\n')
                .map(|index| offset + index)
                .unwrap_or(bytes.len());
            normalized.push_str(&source[start..offset]);
            continue;
        }
        if bytes[offset] == b'/' && bytes.get(offset + 1) == Some(&b'*') {
            let start = offset;
            offset = source[offset + 2..]
                .find("*/")
                .map(|index| offset + 2 + index + 2)
                .unwrap_or(bytes.len());
            normalized.push_str(&source[start..offset]);
            continue;
        }
        if bytes[offset] == b'/' {
            // Without language-specific lexer context, `/` could be division
            // or a regex literal. Treat the whole candidate as opaque: this
            // may miss a rename, but it cannot erase a regex value change.
            let start = offset;
            offset += 1;
            while offset < bytes.len() && bytes[offset] != b'\n' {
                if bytes[offset] == b'\\' {
                    offset = (offset + 2).min(bytes.len());
                } else if bytes[offset] == b'/' {
                    offset += 1;
                    break;
                } else {
                    offset += 1;
                }
            }
            normalized.push_str(&source[start..offset]);
            continue;
        }
        let character = source[offset..]
            .chars()
            .next()
            .expect("offset is in source");
        if character == '_' || character == '$' || character.is_alphabetic() {
            let start = offset;
            offset += character.len_utf8();
            while let Some(character) = source[offset..].chars().next() {
                if character == '_' || character == '$' || character.is_alphanumeric() {
                    offset += character.len_utf8();
                } else {
                    break;
                }
            }
            if &source[start..offset] == declared_name {
                normalized.push_str("<identity>");
            } else {
                normalized.push_str(&source[start..offset]);
            }
        } else {
            normalized.push(character);
            offset += character.len_utf8();
        }
    }
    digest(normalized.as_bytes())
}

fn openapi_structural_digest(method: &str, serialized_operation: &[u8]) -> String {
    let mut bytes = method.to_ascii_lowercase().into_bytes();
    bytes.push(b'\n');
    bytes.extend_from_slice(serialized_operation);
    digest(&bytes)
}

/// Compare two inventory snapshots by semantic identity. Exact identities are
/// independent of source spans, while a structural digest connects a pure
/// rename without guessing from line movement.
pub fn semantic_diff(before: &[ArtifactUnit], after: &[ArtifactUnit]) -> Vec<SemanticChange> {
    let semantic_unit = |unit: &&ArtifactUnit| {
        !(unit.kind == ArtifactUnitKind::File && unit.exposure == ArtifactExposure::Support)
    };
    let before_by_identity = before
        .iter()
        .filter(semantic_unit)
        .map(|unit| (unit.identity.as_str(), unit))
        .collect::<BTreeMap<_, _>>();
    let after_by_identity = after
        .iter()
        .filter(semantic_unit)
        .map(|unit| (unit.identity.as_str(), unit))
        .collect::<BTreeMap<_, _>>();
    let mut changes = Vec::new();
    let mut removed = before
        .iter()
        .filter(semantic_unit)
        .filter(|unit| !after_by_identity.contains_key(unit.identity.as_str()))
        .collect::<Vec<_>>();
    let mut added = after
        .iter()
        .filter(semantic_unit)
        .filter(|unit| !before_by_identity.contains_key(unit.identity.as_str()))
        .collect::<Vec<_>>();

    for unit in before.iter().filter(semantic_unit) {
        let Some(current) = after_by_identity.get(unit.identity.as_str()) else {
            continue;
        };
        if unit.digest == current.digest
            && unit.exposure == current.exposure
            && unit.reachability == current.reachability
        {
            continue;
        }
        changes.push(SemanticChange {
            kind: if unit.reachability != current.reachability {
                SemanticChangeKind::ReachabilityChange
            } else if current.exposure == ArtifactExposure::Public
                && unit.exposure != ArtifactExposure::Public
            {
                SemanticChangeKind::PublicAddition
            } else if unit.exposure == ArtifactExposure::Public
                && current.exposure != ArtifactExposure::Public
            {
                SemanticChangeKind::PublicRemoval
            } else if matches!(
                current.exposure,
                ArtifactExposure::Private | ArtifactExposure::Workspace
            ) {
                SemanticChangeKind::PrivateModification
            } else {
                SemanticChangeKind::Modification
            },
            adapter: current.adapter.clone(),
            path: current.path.clone(),
            before_identity: Some(unit.identity.clone()),
            after_identity: Some(current.identity.clone()),
            exposure: current.exposure.clone(),
            before_reachability: Some(unit.reachability.clone()),
            after_reachability: Some(current.reachability.clone()),
        });
    }

    let mut removed_used = BTreeSet::new();
    let mut added_used = BTreeSet::new();
    for (before_index, previous) in removed.iter().enumerate() {
        let structural = if previous.structural_digest.is_empty() {
            previous.digest.as_str()
        } else {
            previous.structural_digest.as_str()
        };
        let candidates = added
            .iter()
            .enumerate()
            .filter(|(after_index, current)| {
                !added_used.contains(after_index)
                    && previous.adapter == current.adapter
                    && previous.kind == current.kind
                    && previous.exposure == current.exposure
                    && previous.path == current.path
                    && (previous.kind != ArtifactUnitKind::Operation
                        || openapi_operation_method(&previous.identity)
                            == openapi_operation_method(&current.identity))
                    && structural
                        == if current.structural_digest.is_empty() {
                            current.digest.as_str()
                        } else {
                            current.structural_digest.as_str()
                        }
            })
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            continue;
        }
        let (after_index, current) = candidates[0];
        removed_used.insert(before_index);
        added_used.insert(after_index);
        changes.push(SemanticChange {
            kind: SemanticChangeKind::Rename,
            adapter: current.adapter.clone(),
            path: current.path.clone(),
            before_identity: Some(previous.identity.clone()),
            after_identity: Some(current.identity.clone()),
            exposure: current.exposure.clone(),
            before_reachability: Some(previous.reachability.clone()),
            after_reachability: Some(current.reachability.clone()),
        });
    }

    for (index, unit) in removed.drain(..).enumerate() {
        if removed_used.contains(&index) {
            continue;
        }
        changes.push(SemanticChange {
            kind: SemanticChangeKind::Deletion,
            adapter: unit.adapter.clone(),
            path: unit.path.clone(),
            before_identity: Some(unit.identity.clone()),
            after_identity: None,
            exposure: unit.exposure.clone(),
            before_reachability: Some(unit.reachability.clone()),
            after_reachability: None,
        });
    }
    for (index, unit) in added.drain(..).enumerate() {
        if added_used.contains(&index) {
            continue;
        }
        changes.push(SemanticChange {
            kind: if unit.exposure == ArtifactExposure::Public {
                SemanticChangeKind::PublicAddition
            } else {
                SemanticChangeKind::Addition
            },
            adapter: unit.adapter.clone(),
            path: unit.path.clone(),
            before_identity: None,
            after_identity: Some(unit.identity.clone()),
            exposure: unit.exposure.clone(),
            before_reachability: None,
            after_reachability: Some(unit.reachability.clone()),
        });
    }
    changes.sort_by(|left, right| {
        (
            left.path.to_string_lossy(),
            left.before_identity.as_deref(),
            left.after_identity.as_deref(),
        )
            .cmp(&(
                right.path.to_string_lossy(),
                right.before_identity.as_deref(),
                right.after_identity.as_deref(),
            ))
    });
    changes
}

fn openapi_operation_method(identity: &str) -> Option<&str> {
    identity
        .rsplit_once("::")
        .and_then(|(_, operation)| operation.split_whitespace().next())
}

fn collect_matching(
    root: &Path,
    directory: &Path,
    extensions: &[String],
    excludes: &[String],
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    if !directory.exists() {
        return Ok(());
    }
    if directory.is_file() {
        let relative = directory.strip_prefix(root).unwrap_or(directory);
        if !excludes.iter().any(|pattern| glob_match(pattern, relative))
            && directory
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extensions.iter().any(|candidate| candidate == extension))
            && directory.starts_with(root)
        {
            out.push(directory.to_path_buf());
        }
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let relative = path.strip_prefix(root).unwrap_or(&path);
        if path
            .file_name()
            .is_some_and(|name| name == ".git" || name == "target" || name == "node_modules")
            || excludes.iter().any(|pattern| glob_match(pattern, relative))
        {
            continue;
        }
        if path.is_dir() {
            collect_matching(root, &path, extensions, excludes, out)?;
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extensions.iter().any(|candidate| candidate == extension))
            && path.starts_with(root)
        {
            out.push(path);
        }
    }
    Ok(())
}

fn collect_named_files(
    root: &Path,
    directory: &Path,
    names: &[&str],
    excludes: &[String],
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    if !directory.exists() || !directory.starts_with(root) {
        return Ok(());
    }
    let relative = directory.strip_prefix(root).unwrap_or(directory);
    if excludes.iter().any(|pattern| glob_match(pattern, relative)) {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if matches!(name, ".git" | "target" | "node_modules") {
                continue;
            }
            collect_named_files(root, &path, names, excludes, out)?;
        } else if names.contains(&name)
            && !excludes.iter().any(|pattern| {
                path.strip_prefix(root)
                    .ok()
                    .is_some_and(|relative| glob_match(pattern, relative))
            })
        {
            out.push(path);
        }
    }
    Ok(())
}

fn glob_match(pattern: &str, path: &Path) -> bool {
    let pattern = pattern.trim_end_matches('/');
    let value = path.to_string_lossy();
    if let Some(prefix) = pattern.strip_suffix("/**") {
        value == prefix || value.starts_with(&format!("{prefix}/"))
    } else if let Some(extension) = pattern.strip_prefix("**/*.") {
        value.ends_with(&format!(".{extension}"))
    } else {
        value == pattern
    }
}

fn inventory_path_is_excluded(root: &Path, path: &Path, excludes: &[String]) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    excludes.iter().any(|pattern| glob_match(pattern, relative))
}

#[derive(Clone, Default)]
struct CargoFeatureState {
    enabled: BTreeSet<String>,
    unknown: BTreeSet<String>,
}

#[derive(Clone)]
struct CargoTargetContext {
    features: CargoFeatureState,
    active: Option<bool>,
    native_test_discovery: CargoNativeTestDiscovery,
    scope: RepoPath,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CargoNativeTestDiscovery {
    Disabled,
    Libtest,
    Custom,
    Unknown,
}

type CargoTargetHarnesses = BTreeMap<PathBuf, BTreeMap<String, CargoTargetContext>>;

#[derive(Deserialize)]
struct CargoMetadata {
    workspace_root: PathBuf,
    packages: Vec<CargoPackage>,
}

#[derive(Deserialize)]
struct CargoPackage {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<CargoPackageTarget>,
    #[serde(default)]
    features: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    dependencies: Vec<CargoPackageDependency>,
}

#[derive(Deserialize)]
struct CargoPackageTarget {
    name: String,
    src_path: PathBuf,
    kind: Vec<String>,
    #[serde(default)]
    test: Option<bool>,
    #[serde(default)]
    bench: Option<bool>,
    #[serde(default, rename = "required-features")]
    required_features: Vec<String>,
}

#[derive(Deserialize)]
struct CargoPackageDependency {
    name: String,
    #[serde(default)]
    rename: Option<String>,
    #[serde(default)]
    path: Option<PathBuf>,
    #[serde(default)]
    features: Vec<String>,
    #[serde(default, rename = "uses_default_features")]
    uses_default_features: bool,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    kind: Option<String>,
}

#[cfg(test)]
fn cargo_roots(root: &Path, settings: &serde_yaml::Value) -> Result<Vec<PathBuf>> {
    let context = InventoryContext {
        workspace_root: root.into(),
        profile: "default".into(),
        settings: serde_yaml::Value::Null,
        excludes: vec![],
        overlays: BTreeMap::new(),
    };
    Ok(cargo_target_harnesses(&context, settings)?
        .into_iter()
        .flat_map(|targets| targets.into_keys())
        .collect())
}

fn cargo_target_harnesses(
    context: &InventoryContext,
    settings: &serde_yaml::Value,
) -> Result<Option<CargoTargetHarnesses>> {
    let root = &context.workspace_root;
    let include_tests = settings
        .get("include_tests")
        .and_then(serde_yaml::Value::as_bool)
        .unwrap_or_else(|| {
            settings.get("mode").and_then(serde_yaml::Value::as_str) == Some("test")
        });
    let root_manifest = root.join("Cargo.toml");
    let mut manifests = Vec::new();
    if root_manifest.is_file() {
        manifests.push(root_manifest);
    } else {
        collect_manifests(root, root, &context.excludes, &mut manifests)?;
    }
    if manifests.is_empty() {
        return Ok(None);
    }
    manifests.sort();
    let mut harnesses = CargoTargetHarnesses::new();
    for manifest in manifests {
        let output = cargo_metadata(&manifest, settings)
            .with_context(|| format!("read Cargo targets for {}", manifest.display()))?;
        anyhow::ensure!(
            output.status.success(),
            "Cargo could not describe targets for {}: {}",
            manifest.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        let metadata: CargoMetadata =
            serde_json::from_slice(&output.stdout).context("parse cargo metadata output")?;
        let metadata_manifest = metadata.workspace_root.join("Cargo.toml");
        let metadata_manifest_bytes = read_bytes(context, &metadata_manifest)?;
        let metadata_manifest_is_stale = cargo_manifest_overlay_differs_from_disk(
            context,
            &metadata_manifest,
            &metadata_manifest_bytes,
        );
        let feature_states =
            cargo_package_features(&metadata.packages, settings, root, include_tests);
        for package in metadata.packages {
            let manifest_bytes = read_bytes(context, &package.manifest_path)?;
            let manifest_source =
                std::str::from_utf8(&manifest_bytes).context("Cargo manifest is not UTF-8")?;
            let manifest_value =
                toml::from_str::<toml::Value>(manifest_source).with_context(|| {
                    format!("parse Cargo manifest {}", package.manifest_path.display())
                })?;
            let manifest_snapshot_is_stale = cargo_manifest_overlay_differs_from_disk(
                context,
                &package.manifest_path,
                &manifest_bytes,
            );
            let features = feature_states
                .get(&package.manifest_path)
                .cloned()
                .unwrap_or_default();
            let mut target_name_counts = BTreeMap::<String, usize>::new();
            for target in &package.targets {
                *target_name_counts.entry(target.name.clone()).or_default() += 1;
            }
            for target in package.targets {
                if !target.kind.is_empty()
                    && (include_tests
                        || !target
                            .kind
                            .iter()
                            .any(|kind| matches!(kind.as_str(), "test" | "bench")))
                    && cargo_required_features(&target.required_features, &features) != Some(false)
                {
                    let src_path = target.src_path.clone();
                    let package_manifest_relative =
                        package.manifest_path.strip_prefix(root).with_context(|| {
                            format!(
                                "Cargo manifest {} is outside the inventory workspace",
                                package.manifest_path.display()
                            )
                        })?;
                    let package_manifest_scope = RepoPath::from_path(package_manifest_relative)
                        .map_err(|error| anyhow::anyhow!("invalid Cargo manifest path: {error}"))?;
                    let harness_name = if target_name_counts
                        .get(&target.name)
                        .is_some_and(|count| *count > 1)
                    {
                        format!(
                            "{}::{}::{}",
                            package_manifest_scope.to_string_lossy(),
                            target.kind.join("+"),
                            target.name
                        )
                    } else {
                        format!(
                            "{}::{}",
                            package_manifest_scope.to_string_lossy(),
                            target.name
                        )
                    };
                    let native_test_discovery = if !cargo_target_has_enabled_tests_or_bench(
                        &manifest_value,
                        &target,
                        &package.name,
                        &package.manifest_path,
                    ) {
                        CargoNativeTestDiscovery::Disabled
                    } else if !cargo_target_uses_libtest(
                        &manifest_value,
                        &target,
                        &package.name,
                        &package.manifest_path,
                    ) {
                        CargoNativeTestDiscovery::Custom
                    } else if metadata_manifest_is_stale || manifest_snapshot_is_stale {
                        CargoNativeTestDiscovery::Unknown
                    } else {
                        CargoNativeTestDiscovery::Libtest
                    };
                    let scope = if metadata_manifest_is_stale {
                        metadata_manifest.strip_prefix(root).with_context(|| {
                            format!(
                                "Cargo manifest {} is outside the inventory workspace",
                                metadata_manifest.display()
                            )
                        })?
                    } else {
                        package_manifest_relative
                    };
                    let scope = RepoPath::from_path(scope)
                        .map_err(|error| anyhow::anyhow!("invalid Cargo manifest path: {error}"))?;
                    harnesses.entry(src_path).or_default().insert(
                        harness_name,
                        CargoTargetContext {
                            features: features.clone(),
                            active: cargo_required_features(&target.required_features, &features),
                            native_test_discovery,
                            scope,
                        },
                    );
                }
            }
        }
    }
    Ok(Some(harnesses))
}

fn cargo_target_uses_libtest(
    manifest: &toml::Value,
    target: &CargoPackageTarget,
    package_name: &str,
    manifest_path: &Path,
) -> bool {
    cargo_target_manifest_declaration(manifest, target, package_name, manifest_path)
        .and_then(|declaration| declaration.get("harness"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

fn cargo_target_has_enabled_tests_or_bench(
    manifest: &toml::Value,
    target: &CargoPackageTarget,
    package_name: &str,
    manifest_path: &Path,
) -> bool {
    let declaration =
        cargo_target_manifest_declaration(manifest, target, package_name, manifest_path);
    let test_enabled = declaration
        .and_then(|declaration| declaration.get("test"))
        .and_then(toml::Value::as_bool)
        .or(target.test)
        .unwrap_or_else(|| cargo_target_test_default(&target.kind));
    let bench_enabled = declaration
        .and_then(|declaration| declaration.get("bench"))
        .and_then(toml::Value::as_bool)
        .or(target.bench)
        .unwrap_or_else(|| cargo_target_bench_default(&target.kind));
    test_enabled || bench_enabled
}

fn cargo_target_test_default(kinds: &[String]) -> bool {
    kinds.iter().any(|kind| {
        matches!(
            kind.as_str(),
            "lib" | "proc-macro" | "rlib" | "dylib" | "staticlib" | "cdylib" | "bin" | "test"
        )
    })
}

fn cargo_target_bench_default(kinds: &[String]) -> bool {
    kinds.iter().any(|kind| {
        matches!(
            kind.as_str(),
            "lib" | "proc-macro" | "rlib" | "dylib" | "staticlib" | "cdylib" | "bin" | "bench"
        )
    })
}

fn cargo_target_manifest_declaration<'a>(
    manifest: &'a toml::Value,
    target: &CargoPackageTarget,
    package_name: &str,
    manifest_path: &Path,
) -> Option<&'a toml::map::Map<String, toml::Value>> {
    let default_lib_name = package_name.replace('-', "_");
    for kind in &target.kind {
        if matches!(
            kind.as_str(),
            "lib" | "proc-macro" | "rlib" | "dylib" | "staticlib" | "cdylib"
        ) {
            if let Some(declaration) = manifest.get("lib").and_then(toml::Value::as_table)
                && declaration
                    .get("name")
                    .and_then(toml::Value::as_str)
                    .unwrap_or(default_lib_name.as_str())
                    == target.name
            {
                return Some(declaration);
            }
            continue;
        }
        let Some(declarations) = manifest.get(kind) else {
            continue;
        };
        match declarations {
            toml::Value::Table(declaration)
                if cargo_manifest_target_matches(declaration, target, manifest_path) =>
            {
                return Some(declaration);
            }
            toml::Value::Array(declarations) => {
                if let Some(declaration) = declarations.iter().find_map(|value| {
                    let declaration = value.as_table()?;
                    cargo_manifest_target_matches(declaration, target, manifest_path)
                        .then_some(declaration)
                }) {
                    return Some(declaration);
                }
            }
            _ => {}
        }
    }
    None
}

fn cargo_manifest_target_matches(
    declaration: &toml::map::Map<String, toml::Value>,
    target: &CargoPackageTarget,
    manifest_path: &Path,
) -> bool {
    let name_matches = declaration
        .get("name")
        .and_then(toml::Value::as_str)
        .is_none_or(|name| name == target.name);
    let path_matches = declaration
        .get("path")
        .and_then(toml::Value::as_str)
        .is_none_or(|path| {
            let declared = manifest_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(path);
            declared.canonicalize().unwrap_or(declared)
                == target
                    .src_path
                    .canonicalize()
                    .unwrap_or_else(|_| target.src_path.clone())
        });
    name_matches && path_matches
}

fn cargo_manifest_overlay_differs_from_disk(
    context: &InventoryContext,
    manifest: &Path,
    manifest_bytes: &[u8],
) -> bool {
    let canonical = manifest
        .canonicalize()
        .unwrap_or_else(|_| manifest.to_path_buf());
    let Ok(relative) = canonical.strip_prefix(&context.workspace_root) else {
        return false;
    };
    let has_overlay = context
        .overlays
        .get(&canonical)
        .or_else(|| context.overlays.get(relative))
        .is_some();
    if !has_overlay {
        return false;
    }
    fs::read(manifest).is_ok_and(|disk| disk != manifest_bytes)
}

fn cargo_enabled_features(
    package_name: &str,
    declared: &BTreeMap<String, Vec<String>>,
    settings: &serde_yaml::Value,
) -> BTreeSet<String> {
    let mut requested = settings
        .get("features")
        .and_then(serde_yaml::Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(serde_yaml::Value::as_str)
        .filter_map(|feature| match feature.split_once('/') {
            Some((selected_package, feature)) if selected_package == package_name => {
                Some(feature.to_owned())
            }
            Some(_) => None,
            None if declared.contains_key(feature) => Some(feature.to_owned()),
            None => None,
        })
        .collect::<Vec<_>>();
    if settings
        .get("all_features")
        .and_then(serde_yaml::Value::as_bool)
        .unwrap_or(false)
    {
        requested.extend(declared.keys().cloned());
    } else if !settings
        .get("no_default_features")
        .and_then(serde_yaml::Value::as_bool)
        .unwrap_or(false)
        && declared.contains_key("default")
    {
        requested.push("default".into());
    }
    cargo_feature_closure(declared, requested)
}

fn cargo_package_enabled_features(
    package: &CargoPackage,
    packages: &[CargoPackage],
    settings: &serde_yaml::Value,
) -> BTreeSet<String> {
    let mut requested = cargo_enabled_features(&package.name, &package.features, settings);
    let dependency_effects = cargo_config_dependency_effects(package, packages, settings);
    for alias in dependency_effects.active {
        if package.features.contains_key(&alias) {
            requested.insert(alias);
        }
    }
    cargo_feature_closure(&package.features, requested)
}

fn cargo_feature_closure(
    declared: &BTreeMap<String, Vec<String>>,
    requested: impl IntoIterator<Item = String>,
) -> BTreeSet<String> {
    let mut requested = requested.into_iter().collect::<Vec<_>>();
    let mut enabled = BTreeSet::new();
    while let Some(feature) = requested.pop() {
        if !declared.contains_key(&feature) || !enabled.insert(feature.clone()) {
            continue;
        }
        for nested in declared.get(&feature).into_iter().flatten() {
            // Cargo feature definitions may also activate optional deps. Those
            // are not feature names and cannot satisfy required-features.
            if nested.starts_with("dep:") {
                continue;
            }
            if let Some((dependency, _)) = nested.split_once('/') {
                // A weak dependency feature (`dependency?/feature`) does not
                // activate the optional dependency itself.
                if dependency.ends_with('?') {
                    continue;
                }
                // A strong dependency feature activates its implicit local
                // feature when Cargo exposes one in the package feature map.
                if declared.contains_key(dependency) {
                    requested.push(dependency.into());
                }
            } else if declared.contains_key(nested) {
                requested.push(nested.clone());
            }
        }
    }
    enabled
}

fn cargo_required_features(required: &[String], features: &CargoFeatureState) -> Option<bool> {
    if required
        .iter()
        .any(|feature| !features.enabled.contains(feature) && !features.unknown.contains(feature))
    {
        Some(false)
    } else if required
        .iter()
        .all(|feature| features.enabled.contains(feature))
    {
        Some(true)
    } else {
        None
    }
}

fn cargo_package_features(
    packages: &[CargoPackage],
    settings: &serde_yaml::Value,
    workspace_root: &Path,
    include_tests: bool,
) -> BTreeMap<PathBuf, CargoFeatureState> {
    let mut active_seeds = packages
        .iter()
        .map(|package| {
            (
                package.manifest_path.clone(),
                cargo_package_enabled_features(package, packages, settings),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut unknown_seeds = packages
        .iter()
        .map(|package| (package.manifest_path.clone(), BTreeSet::new()))
        .collect::<BTreeMap<_, _>>();

    loop {
        let mut changed = false;
        for package in packages {
            let enabled = cargo_feature_closure(
                &package.features,
                active_seeds
                    .get(&package.manifest_path)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            let unknown = cargo_feature_closure(
                &package.features,
                unknown_seeds
                    .get(&package.manifest_path)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            let mut active_effects = cargo_feature_dependency_effects(package, &enabled);
            let configured_effects = cargo_config_dependency_effects(package, packages, settings);
            active_effects.active.extend(configured_effects.active);
            for (alias, features) in configured_effects.requested {
                active_effects
                    .requested
                    .entry(alias)
                    .or_default()
                    .extend(features);
            }
            let unknown_effects = cargo_feature_dependency_effects(package, &unknown);
            for dependency in &package.dependencies {
                if dependency.kind.as_deref() == Some("build")
                    || (!include_tests && dependency.kind.as_deref() == Some("dev"))
                {
                    continue;
                }
                let Some(target) =
                    cargo_local_dependency_target(dependency, packages, workspace_root)
                else {
                    continue;
                };
                let alias = dependency.rename.as_deref().unwrap_or(&dependency.name);
                let edge_active = !dependency.optional || active_effects.active.contains(alias);
                let edge_unknown = !edge_active && unknown_effects.active.contains(alias);
                if !edge_active && !edge_unknown {
                    continue;
                }
                let mut requested = dependency.features.iter().cloned().collect::<BTreeSet<_>>();
                if dependency.uses_default_features && target.features.contains_key("default") {
                    requested.insert("default".into());
                }
                if let Some(features) = active_effects.requested.get(alias) {
                    requested.extend(features.iter().cloned());
                }
                let destination = if dependency.target.is_some() || edge_unknown {
                    &mut unknown_seeds
                } else {
                    &mut active_seeds
                };
                let Some(destination_seeds) = destination.get_mut(&target.manifest_path) else {
                    continue;
                };
                for feature in requested {
                    changed |= destination_seeds.insert(feature);
                }
                if let Some(features) = unknown_effects.requested.get(alias) {
                    let Some(destination_seeds) = unknown_seeds.get_mut(&target.manifest_path)
                    else {
                        continue;
                    };
                    for feature in features {
                        changed |= destination_seeds.insert(feature.clone());
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    packages
        .iter()
        .map(|package| {
            let enabled = cargo_feature_closure(
                &package.features,
                active_seeds
                    .get(&package.manifest_path)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
            let unknown = cargo_feature_closure(
                &package.features,
                unknown_seeds
                    .get(&package.manifest_path)
                    .into_iter()
                    .flatten()
                    .filter(|feature| !enabled.contains(*feature))
                    .cloned(),
            );
            (
                package.manifest_path.clone(),
                CargoFeatureState { enabled, unknown },
            )
        })
        .collect()
}

#[derive(Default)]
struct CargoFeatureDependencyEffects {
    active: BTreeSet<String>,
    requested: BTreeMap<String, BTreeSet<String>>,
}

fn cargo_feature_dependency_effects(
    package: &CargoPackage,
    enabled: &BTreeSet<String>,
) -> CargoFeatureDependencyEffects {
    let mut effects = CargoFeatureDependencyEffects::default();
    for feature in enabled {
        for nested in package.features.get(feature).into_iter().flatten() {
            if let Some(dependency) = nested.strip_prefix("dep:") {
                effects.active.insert(dependency.into());
            } else if let Some((dependency, feature)) = nested.split_once('/') {
                let weak = dependency.ends_with('?');
                let dependency = dependency.trim_end_matches('?');
                if !weak {
                    effects.active.insert(dependency.into());
                }
                effects
                    .requested
                    .entry(dependency.into())
                    .or_default()
                    .insert(feature.into());
            }
        }
    }
    effects
}

fn cargo_config_dependency_effects(
    package: &CargoPackage,
    packages: &[CargoPackage],
    settings: &serde_yaml::Value,
) -> CargoFeatureDependencyEffects {
    let workspace_names = packages
        .iter()
        .map(|workspace_package| workspace_package.name.as_str())
        .collect::<BTreeSet<_>>();
    let mut effects = CargoFeatureDependencyEffects::default();
    for feature in settings
        .get("features")
        .and_then(serde_yaml::Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(serde_yaml::Value::as_str)
    {
        let Some((selected, dependency_feature)) = feature.split_once('/') else {
            continue;
        };
        if selected == package.name || workspace_names.contains(selected) {
            continue;
        }
        if package
            .dependencies
            .iter()
            .any(|dependency| cargo_dependency_alias(dependency) == selected)
        {
            effects.active.insert(selected.into());
            effects
                .requested
                .entry(selected.into())
                .or_default()
                .insert(dependency_feature.into());
        }
    }
    effects
}

fn cargo_dependency_alias(dependency: &CargoPackageDependency) -> &str {
    dependency.rename.as_deref().unwrap_or(&dependency.name)
}

fn cargo_local_dependency_target<'a>(
    dependency: &CargoPackageDependency,
    packages: &'a [CargoPackage],
    workspace_root: &Path,
) -> Option<&'a CargoPackage> {
    let path = dependency.path.as_ref()?;
    let path = if path.is_absolute() {
        path.clone()
    } else {
        workspace_root.join(path)
    };
    let path = path.canonicalize().unwrap_or(path);
    packages.iter().find(|package| {
        package
            .manifest_path
            .parent()
            .map(|directory| {
                directory
                    .canonicalize()
                    .unwrap_or_else(|_| directory.to_path_buf())
            })
            .is_some_and(|directory| directory == path)
    })
}

fn cargo_metadata(
    manifest: &Path,
    settings: &serde_yaml::Value,
) -> std::io::Result<std::process::Output> {
    let mut command = std::process::Command::new("cargo");
    command
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(manifest);
    if settings
        .get("all_features")
        .and_then(serde_yaml::Value::as_bool)
        .unwrap_or(false)
    {
        command.arg("--all-features");
    } else if let Some(features) = settings
        .get("features")
        .and_then(serde_yaml::Value::as_sequence)
    {
        let features = features
            .iter()
            .filter_map(serde_yaml::Value::as_str)
            .collect::<Vec<_>>();
        if !features.is_empty() {
            command.args(["--features", &features.join(",")]);
        }
    }
    if settings
        .get("no_default_features")
        .and_then(serde_yaml::Value::as_bool)
        .unwrap_or(false)
    {
        command.arg("--no-default-features");
    }
    if let Some(target) = settings.get("target").and_then(serde_yaml::Value::as_str) {
        command.args(["--filter-platform", target]);
    }
    command
        .current_dir(manifest.parent().expect("absolute Cargo manifest path"))
        .output()
}

fn collect_manifests(
    root: &Path,
    directory: &Path,
    excludes: &[String],
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if excludes
            .iter()
            .any(|pattern| glob_match(pattern, path.strip_prefix(root).unwrap_or(&path)))
            || path
                .file_name()
                .is_some_and(|name| name == ".git" || name == "target" || name == "node_modules")
        {
            continue;
        }
        if entry.file_type()?.is_dir() {
            collect_manifests(root, &path, excludes, out)?;
        } else if path.file_name().is_some_and(|name| name == "Cargo.toml")
            && path.starts_with(root)
        {
            out.push(path);
        }
    }
    Ok(())
}

type RustTestContexts = BTreeMap<(Vec<String>, Option<String>), RustTestContext>;

#[derive(Clone)]
struct RustTestContext {
    active: Option<bool>,
    cfg: CfgContext,
}

#[derive(Default)]
struct RustFile {
    public: bool,
    symbol_contexts: BTreeMap<CfgContext, Option<bool>>,
    tests: RustTestContexts,
}

struct RustReachability<'a> {
    context: &'a InventoryContext,
    files: BTreeMap<PathBuf, RustFile>,
    support: BTreeSet<PathBuf>,
    stack: BTreeSet<PathBuf>,
    incomplete_scopes: BTreeSet<InventoryScopeAssessment>,
}

#[derive(Clone)]
struct RustModule {
    // Bare declarations and #[path] can use different directories in foo.rs.
    directory: PathBuf,
    path_base: PathBuf,
    names: Vec<String>,
    harness: Option<String>,
    public: bool,
    active: Option<bool>,
    scope: Option<RepoPath>,
    collect_native_tests: bool,
    cfg: CfgContext,
}

impl RustReachability<'_> {
    fn mark_incomplete_scope(&mut self, file: &Path, module: &RustModule) -> Result<()> {
        let scope = if let Some(scope) = &module.scope {
            scope.clone()
        } else {
            let relative = file
                .strip_prefix(&self.context.workspace_root)
                .with_context(|| {
                    format!("Rust source {} is outside the workspace", file.display())
                })?;
            RepoPath::from_path(relative)
                .map_err(|error| anyhow::anyhow!("invalid Rust scope path: {error}"))?
        };
        self.incomplete_scopes.insert(InventoryScopeAssessment {
            provider: "rust".into(),
            scope,
            root: None,
            status: InventoryScopeStatus::Partial,
        });
        Ok(())
    }

    fn collect_file(&mut self, file: &Path, module: RustModule) -> Result<()> {
        let canonical = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
        let relative = canonical
            .strip_prefix(&self.context.workspace_root)
            .with_context(|| format!("Rust source {} is outside the workspace", file.display()))?;
        if self
            .context
            .excludes
            .iter()
            .any(|pattern| glob_match(pattern, relative))
        {
            return Ok(());
        }
        if !self.stack.insert(canonical.clone()) {
            bail!("cyclic Rust module or include at {}", relative.display());
        }
        let source = String::from_utf8(
            read_bytes(self.context, &canonical)
                .with_context(|| format!("read Rust source {}", relative.display()))?,
        )
        .with_context(|| format!("Rust source {} is not UTF-8", relative.display()))?;
        let syntax = syn::parse_file(&source)
            .with_context(|| format!("parse Rust source {}", relative.display()))?;
        let mut module = module;
        if rust_file_has_unknown_inventory_cfg(&syntax, &module.cfg, module.active) {
            self.mark_incomplete_scope(&canonical, &module)?;
        }
        module.active = and_cfg(module.active, rust_item_cfg(&syntax.attrs, &module.cfg));
        let entry = self.files.entry(canonical.clone()).or_default();
        entry
            .symbol_contexts
            .entry(module.cfg.clone())
            .and_modify(|active| *active = or_cfg(*active, module.active))
            .or_insert(module.active);
        entry.public |= module.public;
        if module.collect_native_tests {
            let test_context = entry
                .tests
                .entry((module.names.clone(), module.harness.clone()))
                .or_insert_with(|| RustTestContext {
                    active: module.active,
                    cfg: module.cfg.clone(),
                });
            test_context.active = or_cfg(test_context.active, module.active);
            test_context.cfg.values.extend(
                module
                    .cfg
                    .values
                    .iter()
                    .filter(|value| value.starts_with("feature="))
                    .cloned(),
            );
            test_context
                .cfg
                .unknown_features
                .extend(module.cfg.unknown_features.iter().cloned());
        }
        self.collect_items(&canonical, &syntax.items, &module)?;
        self.collect_support(&canonical, &source)?;
        self.stack.remove(&canonical);
        Ok(())
    }

    fn collect_items(
        &mut self,
        file: &Path,
        items: &[syn::Item],
        module: &RustModule,
    ) -> Result<()> {
        for item in items {
            match item {
                syn::Item::Mod(declaration) => {
                    let mut child = module.clone();
                    child.names.push(declaration.ident.to_string());
                    child.public &= matches!(declaration.vis, syn::Visibility::Public(_));
                    child.active = and_cfg(
                        module.active,
                        rust_item_cfg(&declaration.attrs, &module.cfg),
                    );
                    let name = syn::ext::IdentExt::unraw(&declaration.ident).to_string();
                    let path_result = rust_path_override(&declaration.attrs, &module.cfg)
                        .with_context(|| {
                            format!(
                                "resolve Rust module {} declared in {}",
                                child.names.join("::"),
                                file.display()
                            )
                        });
                    let (override_path, inactive_path_unresolved) = if child.active == Some(false) {
                        match path_result {
                            Ok(RustPathOverride::Known(path)) => {
                                (path.map(|path| module.path_base.join(path)), false)
                            }
                            Ok(RustPathOverride::Unknown) | Err(_) => (None, true),
                        }
                    } else {
                        let path = match path_result? {
                            RustPathOverride::Known(path) => {
                                path.map(|path| module.path_base.join(path))
                            }
                            RustPathOverride::Unknown => {
                                if child.active.is_none() {
                                    self.mark_incomplete_scope(file, &child)?;
                                }
                                continue;
                            }
                        };
                        (path, false)
                    };
                    if let Some((_, items)) = &declaration.content {
                        child.directory =
                            override_path.unwrap_or_else(|| module.directory.join(&name));
                        child.path_base = child.directory.clone();
                        self.collect_items(file, items, &child)?;
                        continue;
                    }
                    if inactive_path_unresolved {
                        continue;
                    }
                    let source = if let Some(path) = override_path {
                        if !rust_source_exists(self.context, &path)? {
                            if child.active == Some(false) {
                                continue;
                            }
                            if child.active.is_none() {
                                self.mark_incomplete_scope(file, &child)?;
                                continue;
                            }
                        }
                        child.directory = path
                            .parent()
                            .context("Rust module path has no parent")?
                            .to_path_buf();
                        path
                    } else {
                        let flat = module.directory.join(format!("{name}.rs"));
                        let nested = module.directory.join(&name).join("mod.rs");
                        let flat_exists = rust_source_exists(self.context, &flat)?;
                        let nested_exists = rust_source_exists(self.context, &nested)?;
                        match (flat_exists, nested_exists) {
                            (true, false) => {
                                child.directory = module.directory.join(&name);
                                flat
                            }
                            (false, true) => {
                                child.directory = module.directory.join(&name);
                                nested
                            }
                            (true, true) | (false, false) if child.active == Some(false) => {
                                continue;
                            }
                            (true, true) | (false, false) if child.active.is_none() => {
                                self.mark_incomplete_scope(file, &child)?;
                                continue;
                            }
                            (true, true) => bail!(
                                "ambiguous Rust module {} declared in {}: both {} and {} exist",
                                child.names.join("::"),
                                file.display(),
                                flat.display(),
                                nested.display()
                            ),
                            (false, false) => bail!(
                                "missing Rust module {} declared in {}: expected {} or {}",
                                child.names.join("::"),
                                file.display(),
                                flat.display(),
                                nested.display()
                            ),
                        }
                    };
                    child.path_base = source
                        .parent()
                        .context("Rust module source has no parent")?
                        .to_path_buf();
                    self.collect_file(&source, child)?;
                }
                syn::Item::Macro(item) if item.mac.path.is_ident("include") => {
                    let mut included = module.clone();
                    included.active =
                        and_cfg(module.active, rust_item_cfg(&item.attrs, &module.cfg));
                    if included.active == Some(false) {
                        continue;
                    }
                    let literal = match syn::parse2::<syn::LitStr>(item.mac.tokens.clone()) {
                        Ok(literal) => literal,
                        Err(_) if included.active.is_none() => {
                            self.mark_incomplete_scope(file, &included)?;
                            continue;
                        }
                        Err(error) => {
                            return Err(error).with_context(|| {
                                format!("resolve nonliteral Rust include! in {}", file.display())
                            });
                        }
                    };
                    let path = file
                        .parent()
                        .context("Rust include! source has no parent")?
                        .join(literal.value());
                    if !rust_source_exists(self.context, &path)? && included.active.is_none() {
                        self.mark_incomplete_scope(file, &included)?;
                        continue;
                    }
                    let parent = path.parent().context("Rust include! path has no parent")?;
                    included.directory = parent.to_path_buf();
                    included.path_base = parent.to_path_buf();
                    self.collect_file(&path, included)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn collect_support(&mut self, file: &Path, source: &str) -> Result<()> {
        let parent = file.parent().context("Rust source has no parent")?;
        for macro_name in ["include_str!", "include_bytes!"] {
            for tail in source.split(macro_name).skip(1) {
                let Some((_, literal)) = tail.split_once('"') else {
                    continue;
                };
                let Some((literal, _)) = literal.split_once('"') else {
                    continue;
                };
                let candidate = parent.join(literal);
                if let Ok(candidate) = candidate.canonicalize()
                    && candidate.is_file()
                    && !self.context.excludes.iter().any(|pattern| {
                        glob_match(
                            pattern,
                            candidate
                                .strip_prefix(&self.context.workspace_root)
                                .unwrap_or(&candidate),
                        )
                    })
                {
                    self.support.insert(candidate);
                }
            }
        }
        Ok(())
    }
}

fn rust_source_exists(context: &InventoryContext, path: &Path) -> Result<bool> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if context.overlays.contains_key(&canonical)
        || canonical
            .strip_prefix(&context.workspace_root)
            .is_ok_and(|path| context.overlays.contains_key(path))
    {
        return Ok(true);
    }
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("inspect Rust source {}", path.display())),
    }
}

fn and_cfg(left: Option<bool>, right: Option<bool>) -> Option<bool> {
    match (left, right) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn or_cfg(left: Option<bool>, right: Option<bool>) -> Option<bool> {
    match (left, right) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

fn cfg_attribute_args(list: &syn::MetaList) -> Vec<Meta> {
    Punctuated::<Meta, Token![,]>::parse_terminated
        .parse2(list.tokens.clone())
        .map(|args| args.into_iter().collect())
        .unwrap_or_default()
}

fn rust_item_cfg(attrs: &[syn::Attribute], cfg: &CfgContext) -> Option<bool> {
    fn evaluate(meta: &Meta, cfg: &CfgContext) -> Option<bool> {
        let Meta::List(list) = meta else {
            return Some(true);
        };
        let args = cfg_attribute_args(list);
        if list.path.is_ident("cfg") {
            let [condition] = args.as_slice() else {
                return None;
            };
            cfg_eval_known(condition, cfg)
        } else if list.path.is_ident("cfg_attr") {
            let (condition, attrs) = args.split_first()?;
            let nested = attrs
                .iter()
                .map(|meta| evaluate(meta, cfg))
                .reduce(and_cfg)
                .unwrap_or(Some(true));
            match cfg_eval_known(condition, cfg) {
                Some(true) => nested,
                Some(false) => Some(true),
                None => nested.filter(|value| *value),
            }
        } else {
            Some(true)
        }
    }
    attrs
        .iter()
        .map(|attr| evaluate(&attr.meta, cfg))
        .reduce(and_cfg)
        .unwrap_or(Some(true))
}

enum RustPathOverride {
    Known(Option<PathBuf>),
    Unknown,
}

fn rust_path_override(attrs: &[syn::Attribute], cfg: &CfgContext) -> Result<RustPathOverride> {
    fn collect(
        meta: &Meta,
        cfg: &CfgContext,
        active: Option<bool>,
        path: &mut Option<PathBuf>,
        unknown: &mut bool,
    ) -> Result<()> {
        if active == Some(false) {
            return Ok(());
        }
        if meta.path().is_ident("path") {
            if active.is_none() {
                *unknown = true;
                return Ok(());
            }
            let Meta::NameValue(value) = meta else {
                bail!("invalid Rust #[path]")
            };
            let syn::Expr::Lit(expr) = &value.value else {
                bail!("expected a literal Rust #[path]")
            };
            let syn::Lit::Str(literal) = &expr.lit else {
                bail!("expected a string Rust #[path]")
            };
            anyhow::ensure!(path.is_none(), "multiple Rust #[path] attributes");
            *path = Some(literal.value().into());
        } else if let Meta::List(list) = meta
            && list.path.is_ident("cfg_attr")
        {
            let args = cfg_attribute_args(list);
            let (condition, attrs) = args.split_first().context("invalid Rust #[cfg_attr]")?;
            for attr in attrs {
                collect(
                    attr,
                    cfg,
                    and_cfg(active, cfg_eval_known(condition, cfg)),
                    path,
                    unknown,
                )?;
            }
        }
        Ok(())
    }
    let mut path = None;
    let mut unknown = false;
    for attr in attrs {
        collect(&attr.meta, cfg, Some(true), &mut path, &mut unknown)?;
    }
    if unknown {
        Ok(RustPathOverride::Unknown)
    } else {
        Ok(RustPathOverride::Known(path))
    }
}

fn module_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("crate")
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn active_profile_unions_rust_and_javascript_providers() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::create_dir_all(temp.path().join("web")).unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            "pub fn api() {}\n#[test]\nfn custom_library_case() {}\n",
        )
        .unwrap();
        fs::write(temp.path().join("web/app.js"), "export const app = 1;\n").unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([
                ("rust".into(), serde_yaml::Value::Null),
                ("javascript".into(), serde_yaml::Value::Null),
            ]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let units = units.units;
        assert!(units.iter().any(|unit| unit.adapter == "rust"));
        assert!(units.iter().any(|unit| unit.adapter == "javascript"));
        assert!(units.iter().any(|unit| {
            unit.identity == "rust:src/lib.rs"
                && unit.kind == ArtifactUnitKind::File
                && unit.exposure == ArtifactExposure::Support
        }));
        assert!(units.iter().any(|unit| {
            unit.identity == "rust:src/lib.rs::lib::api"
                && unit.kind == ArtifactUnitKind::Symbol
                && unit.exposure == ArtifactExposure::Public
        }));
    }

    #[test]
    fn javascript_symbol_span_covers_the_changed_declaration_body() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("model.js");
        fs::write(
            &path,
            "function helper() {\n  return true;\n}\n\nconst value = helper();\n",
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let units = source_symbol_units(&context, path, "javascript").unwrap();
        let helper = units
            .iter()
            .find(|unit| unit.identity.ends_with("::helper"))
            .unwrap();
        assert!(helper.span.line_start == 1);
        assert!(helper.span.line_end >= 3);
    }

    #[test]
    fn javascript_inventory_uses_export_semantics_and_unicode_safe_ast_spans() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("model.ts");
        fs::write(
            &path,
            concat!(
                "const pattern = /{/;\n",
                "const local = 1;\n",
                "export { local as public_name };\n",
                "export type * from './types';\n",
                "export const { value } = source;\n",
                "export const 日本語 = `value: ${value}`;\n",
                "export default function () {}\n",
                "export function api() { return pattern; }\n",
            ),
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let units = source_symbol_units(&context, path, "typescript").unwrap();
        let public = |name: &str| {
            units.iter().any(|unit| {
                unit.identity.ends_with(&format!("::{name}"))
                    && unit.exposure == ArtifactExposure::Public
            })
        };
        assert!(public("public_name"));
        assert!(public("value"));
        assert!(public("日本語"));
        assert!(public("api"));
        assert!(!public("local"));
    }

    #[test]
    fn html_marker_inventory_keeps_attributes_as_distinct_units() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("workbench.html");
        fs::write(
            &path,
            r#"<aside data-page="work" data-i18n-aria="a11y.main_pages">data-fake="no"</aside>"#,
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let units = html_marker_units(&context, path).unwrap();
        assert_eq!(units.len(), 2);
        assert!(units.iter().all(|unit| {
            unit.kind == ArtifactUnitKind::Marker
                && unit.exposure == ArtifactExposure::Support
                && unit.identity.contains("::marker::")
        }));
        assert_ne!(units[0].identity, units[1].identity);
        assert!(
            units
                .iter()
                .all(|unit| unit.span.byte_end > unit.span.byte_start)
        );
        assert!(!units.iter().any(|unit| unit.identity.contains("data-fake")));
    }

    #[test]
    fn semantic_diff_distinguishes_public_private_rename_and_deletion() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("model.ts");
        fs::write(
            &path,
            "export function stable() {}\nfunction helper() { return 1; }\nfunction oldName(value) { return value ? oldName(false) : 2; }\nfunction removed() { return 3; }\n",
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let before = source_symbol_units(&context, path.clone(), "typescript").unwrap();
        fs::write(
            &path,
            "export function stable() {}\nexport function added() {}\nfunction helper() { return 10; }\nfunction newName(value) { return value ? newName(false) : 2; }\n",
        )
        .unwrap();
        let after = source_symbol_units(&context, path, "typescript").unwrap();
        let changes = semantic_diff(&before, &after);

        assert!(changes.iter().any(|change| {
            change.kind == SemanticChangeKind::PublicAddition
                && change
                    .after_identity
                    .as_deref()
                    .is_some_and(|id| id.ends_with("::added"))
        }));
        assert!(changes.iter().any(|change| {
            change.kind == SemanticChangeKind::PrivateModification
                && change
                    .after_identity
                    .as_deref()
                    .is_some_and(|id| id.ends_with("::helper"))
        }));
        assert!(changes.iter().any(|change| {
            change.kind == SemanticChangeKind::Rename
                && change
                    .before_identity
                    .as_deref()
                    .is_some_and(|id| id.ends_with("::oldName"))
                && change
                    .after_identity
                    .as_deref()
                    .is_some_and(|id| id.ends_with("::newName"))
        }));
        assert!(changes.iter().any(|change| {
            change.kind == SemanticChangeKind::Deletion
                && change
                    .before_identity
                    .as_deref()
                    .is_some_and(|id| id.ends_with("::removed"))
        }));

        let base = |exposure, reachability| ArtifactUnit {
            adapter: "typescript".into(),
            path: RepoPath::new("src/api.ts").unwrap(),
            identity: "typescript:src/api.ts::api".into(),
            kind: ArtifactUnitKind::Symbol,
            exposure,
            reachability,
            span: SourceSpan {
                byte_start: 0,
                byte_end: 1,
                line_start: 1,
                line_end: 1,
            },
            digest: "same".into(),
            structural_digest: "same".into(),
            native_test: None,
            native_test_applicability: None,
        };
        let classify = |before, after| semantic_diff(&[before], &[after])[0].kind;
        assert_eq!(
            classify(
                base(ArtifactExposure::Private, ArtifactReachability::Active),
                base(ArtifactExposure::Public, ArtifactReachability::Active),
            ),
            SemanticChangeKind::PublicAddition
        );
        assert_eq!(
            classify(
                base(ArtifactExposure::Workspace, ArtifactReachability::Active),
                base(ArtifactExposure::Public, ArtifactReachability::Active),
            ),
            SemanticChangeKind::PublicAddition
        );
        assert_eq!(
            classify(
                base(ArtifactExposure::Public, ArtifactReachability::Active),
                base(ArtifactExposure::Private, ArtifactReachability::Active),
            ),
            SemanticChangeKind::PublicRemoval
        );
        assert_eq!(
            classify(
                base(ArtifactExposure::Public, ArtifactReachability::Active),
                base(
                    ArtifactExposure::Public,
                    ArtifactReachability::Conditional {
                        profile: "enterprise".into(),
                    },
                ),
            ),
            SemanticChangeKind::ReachabilityChange
        );
        assert_eq!(
            classify(
                base(
                    ArtifactExposure::Public,
                    ArtifactReachability::Conditional {
                        profile: "enterprise".into(),
                    },
                ),
                base(ArtifactExposure::Public, ArtifactReachability::Active),
            ),
            SemanticChangeKind::ReachabilityChange
        );
    }

    #[test]
    fn semantic_identity_survives_line_movement_but_reports_content_changes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("model.js");
        fs::write(&path, "export function api(){return true;}\n").unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let before = source_symbol_units(&context, path.clone(), "javascript").unwrap();
        fs::write(&path, "\n\nexport function api() {\n  return true;\n}\n").unwrap();
        let after = source_symbol_units(&context, path, "javascript").unwrap();
        assert_eq!(before[0].identity, after[0].identity);
        assert_ne!(before[0].span.line_start, after[0].span.line_start);
        assert!(
            semantic_diff(&before, &after)
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Modification)
        );
    }

    #[test]
    fn javascript_exports_promote_local_symbols_and_model_export_forms_explicitly() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("module.ts");
        fs::write(
            &path,
            concat!(
                "const foo = 1;\n",
                "export { foo };\n",
                "const aliased = 2;\n",
                "export { aliased as publicAlias };\n",
                "export { declaredLater };\n",
                "const declaredLater = 3;\n",
                "export { remote } from \"./remote.js\";\n",
                "export default function internalDefault() {}\n",
                "type Shape = { id: string };\n",
                "export type { Shape };\n",
                "const helper = () => {};\n",
                "export * from \"./star.js\";\n",
            ),
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let units = source_symbol_units(&context, path, "typescript").unwrap();
        let exposure = |name: &str| {
            units
                .iter()
                .find(|unit| unit.identity.ends_with(&format!("::{name}")))
                .map(|unit| unit.exposure.clone())
        };
        assert_eq!(exposure("foo"), Some(ArtifactExposure::Public));
        assert_eq!(exposure("publicAlias"), Some(ArtifactExposure::Public));
        assert_eq!(exposure("aliased"), Some(ArtifactExposure::Private));
        assert_eq!(exposure("declaredLater"), Some(ArtifactExposure::Public));
        assert_eq!(exposure("remote"), Some(ArtifactExposure::Public));
        assert_eq!(exposure("default"), Some(ArtifactExposure::Public));
        assert_eq!(exposure("internalDefault"), Some(ArtifactExposure::Private));
        assert_eq!(exposure("Shape"), Some(ArtifactExposure::Public));
        assert_eq!(exposure("helper"), Some(ArtifactExposure::Private));
        assert!(units.iter().any(|unit| {
            unit.identity.ends_with("::re-export::*") && unit.exposure == ArtifactExposure::Support
        }));
    }

    #[test]
    fn javascript_and_typescript_extensions_select_their_native_grammars() {
        let temp = tempfile::tempdir().unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        for (name, source, adapter) in [
            (
                "plain.js",
                "export const value = { get ready() { return true; } };",
                "javascript",
            ),
            (
                "view.jsx",
                "export const View = () => <main>ok</main>;",
                "javascript",
            ),
            (
                "types.ts",
                "export interface Shape { id: string }",
                "typescript",
            ),
            (
                "view.tsx",
                "export const View = () => <main>ok</main>;",
                "typescript",
            ),
        ] {
            let path = temp.path().join(name);
            fs::write(&path, source).unwrap();
            assert!(
                source_symbol_units(&context, path, adapter).is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn javascript_inventory_tests_match_standalone_discovery_across_grammars() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"^2.1.8"}}"#,
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        for (name, adapter) in [
            ("plain.test.js", "javascript"),
            ("view.spec.jsx", "javascript"),
            ("types.test.ts", "typescript"),
            ("view.test.tsx", "typescript"),
            ("cross.test.js", "typescript"),
            ("hidden.test.tsx", "typescript"),
            ("hidden.spec.jsx", "javascript"),
        ] {
            let source = "import { it } from 'vitest';\r\n// 日本語\r\nexport const value = 1;\r\nit('one', () => {});\r\nit('one', () => {});\r\nexport * from './other';\r\n";
            let path = temp.path().join(name);
            fs::write(&path, source).unwrap();
            let repo_path = RepoPath::new(name).unwrap();
            let standalone = discover_tests_in_path(adapter, &repo_path, source).unwrap();
            let units = source_symbol_units(&context, path, adapter).unwrap();
            let tests = units
                .iter()
                .filter(|unit| unit.exposure == ArtifactExposure::Test)
                .collect::<Vec<_>>();
            assert_eq!(tests.len(), standalone.len(), "{name}");
            for (unit, test) in tests.iter().zip(&standalone) {
                assert_eq!(unit.span.byte_start, test.byte_start, "{name}");
                assert_eq!(unit.span.byte_end, test.byte_end, "{name}");
                assert_eq!(unit.span.line_start, test.line_start, "{name}");
                assert_eq!(unit.span.line_end, test.line_end, "{name}");
            }
            let value = units
                .iter()
                .find(|unit| unit.identity.ends_with("::value"))
                .unwrap();
            assert_eq!(
                (value.span.line_start, value.span.line_end),
                (3, 3),
                "{name}"
            );
            let reexport = units
                .iter()
                .find(|unit| unit.identity.ends_with("::re-export::*"))
                .unwrap();
            assert_eq!(
                (reexport.span.line_start, reexport.span.line_end),
                (6, 6),
                "{name}"
            );
        }

        // Source and test discovery deliberately choose different grammars here.
        let path = temp.path().join("cross.test.ts");
        fs::write(&path, "export interface Shape { id: string }").unwrap();
        assert!(source_symbol_units(&context, path, "javascript").is_err());
    }

    #[test]
    fn javascript_test_owners_require_a_configured_harness_and_unshadowed_imports() {
        let project = tempfile::tempdir().unwrap();
        fs::write(
            project.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"^2.1.8"}}"#,
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: project.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };

        let path = project.path().join("scope.test.ts");
        let source = concat!(
            "import { describe as group, it as verify } from 'vitest';\n",
            "group.skip('skipped', () => { verify('inactive', () => {}); });\n",
            "group.only('focused', () => { verify('focused', () => {}); });\n",
            "verify('outside focus', () => {});\n",
        );
        fs::write(&path, source).unwrap();
        let tests = source_symbol_units(&context, path.clone(), "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].native_test.as_ref().unwrap().name, "focused");

        let ordinary = project.path().join("ordinary.ts");
        fs::write(
            &ordinary,
            "import { it } from 'vitest'; it('not a conventional test file', () => {});\n",
        )
        .unwrap();
        let tests = source_symbol_units(&context, ordinary, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(
            tests.is_empty(),
            "Vitest's default file pattern is required"
        );

        for (filename, source) in [
            (
                "type-only.test.ts",
                "import type\t{ it } from 'vitest'; it('type-only import', () => {});\n",
            ),
            (
                "type-only-comments.test.ts",
                "import/* gap */type/* gap */{ it } from 'vitest'; it('type-only import', () => {});\n",
            ),
            (
                "type-only-specifier-comments.test.ts",
                "import { type/**/it } from 'vitest'; it('type-only import', () => {});\n",
            ),
            (
                "type-only-unicode.test.ts",
                "import type Δομή, { it } from 'vitest'; it('type-only import', () => {});\n",
            ),
        ] {
            let type_only = project.path().join(filename);
            fs::write(&type_only, source).unwrap();
            let tests = source_symbol_units(&context, type_only, "typescript")
                .unwrap()
                .into_iter()
                .filter(|unit| unit.exposure == ArtifactExposure::Test)
                .collect::<Vec<_>>();
            assert!(
                tests.is_empty(),
                "type-only imports are not runtime harness bindings: {filename}"
            );
        }

        let unregistered = project.path().join("unregistered.test.ts");
        fs::write(
            &unregistered,
            concat!(
                "import { it as verify } from 'vitest';\n",
                "function registerIfCalled() { verify('not registered', () => {}); }\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, unregistered, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(
            tests.is_empty(),
            "uncalled helper bodies do not register tests"
        );

        let shadowed = project.path().join("shadowed.test.ts");
        fs::write(
            &shadowed,
            concat!(
                "import { it as check } from 'vitest';\n",
                "function helper(check: (title: string, body: () => void) => void) {\n",
                "  check('not a harness test', () => {});\n",
                "}\n",
                "check('legitimate syntax but shadowed file', () => {});\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, shadowed, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(tests.is_empty(), "shadowed import bindings are unknown");

        fs::write(
            project.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"echo vitest run"},"devDependencies":{"vitest":"^2.1.8"}}"#,
        )
        .unwrap();
        let tests = source_symbol_units(&context, path, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(
            tests.is_empty(),
            "arbitrary shell text is not a test harness"
        );

        let unconfigured = tempfile::tempdir().unwrap();
        let unconfigured_path = unconfigured.path().join("plain.test.ts");
        fs::write(
            &unconfigured_path,
            "import { it } from 'vitest'; it('not in a configured project', () => {});\n",
        )
        .unwrap();
        let unconfigured_context = InventoryContext {
            workspace_root: unconfigured.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let tests = source_symbol_units(&unconfigured_context, unconfigured_path, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(
            tests.is_empty(),
            "framework imports alone do not prove membership"
        );

        let ordinary = "function test(title: string, body: () => void) {} test('ordinary function', () => {});";
        assert!(discover_tests("typescript", ordinary).unwrap().is_empty());

        fs::write(
            project.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"node --import tsx --test tests/node.test.ts"}}"#,
        )
        .unwrap();
        let node_test = project.path().join("tests/node.test.ts");
        fs::create_dir_all(node_test.parent().unwrap()).unwrap();
        fs::write(
            &node_test,
            concat!(
                "import { describe as group, test as verify } from 'node:test';\n",
                "group.skip('disabled suite', () => { verify('node-disabled', () => {}); });\n",
                "verify('node-skipped-option', { skip: true }, () => {});\n",
                "verify('node-quoted-skipped-option', { 'skip': true }, () => {});\n",
                "verify('node-todo-option', { todo: 'TODO' }, () => {});\n",
                "verify('node-unknown-skip', { skip: process.env.SKIP }, () => {});\n",
                "verify('node-focused-option', { only: true }, () => {});\n",
                "verify('node-unfocused-option', () => {});\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, node_test, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        let names = tests
            .iter()
            .map(|unit| unit.native_test.as_ref().unwrap().name.as_str())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            names,
            BTreeSet::from(["node-focused-option", "node-unfocused-option",]),
            "only options do not focus without Node's --test-only runner mode"
        );

        fs::write(
            project.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"node --import tsx --test --test-only tests/node.test.ts"}}"#,
        )
        .unwrap();
        let focused_tests = source_symbol_units(
            &context,
            project.path().join("tests/node.test.ts"),
            "typescript",
        )
        .unwrap()
        .into_iter()
        .filter(|unit| unit.exposure == ArtifactExposure::Test)
        .collect::<Vec<_>>();
        assert_eq!(focused_tests.len(), 1);
        assert_eq!(
            focused_tests[0].native_test.as_ref().unwrap().name,
            "node-focused-option"
        );

        let node_shorthand_options = project.path().join("tests/node_shorthand.test.ts");
        fs::write(
            &node_shorthand_options,
            concat!(
                "import { test } from 'node:test';\n",
                "const skip = true;\n",
                "test('node-shorthand-skip', { skip }, () => {});\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, node_shorthand_options, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(tests.is_empty(), "shorthand skip state is unknown");

        let node_variable_options = project.path().join("tests/node_options.test.ts");
        fs::write(
            &node_variable_options,
            concat!(
                "import { test } from 'node:test';\n",
                "const skipped = { skip: true };\n",
                "const focused = { only: true };\n",
                "test('node-variable-skip', skipped, () => {});\n",
                "test('node-variable-focus', focused, () => {});\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, node_variable_options, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(
            tests.is_empty(),
            "nonliteral node:test options cannot establish an active proof owner"
        );

        fs::write(
            project.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"npx playwright test"},"devDependencies":{"@playwright/test":"^1.0.0"}}"#,
        )
        .unwrap();
        let playwright_test = project.path().join("tests/home.spec.ts");
        fs::write(
            &playwright_test,
            concat!(
                "import { test } from '@playwright/test';\n",
                "test.describe.skip('disabled', () => { test('playwright-disabled', () => {}); });\n",
                "test.describe('suite', () => { test('playwright-native', async () => {}); });\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, playwright_test, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 1);
        assert_eq!(
            tests[0].native_test.as_ref().unwrap().name,
            "playwright-native"
        );

        fs::write(
            project.path().join("deno.json"),
            r#"{"tasks":{"test":"deno test"}}"#,
        )
        .unwrap();
        let deno_test = project.path().join("tests/deno_test.ts");
        fs::write(
            &deno_test,
            concat!(
                "Deno.env.get('CI');\n",
                "const options = { ignore: true };\n",
                "const optionName = 'ignore';\n",
                "const ignore = true;\n",
                "Deno.test({ 'name': 'ignored', 'fn': () => {}, 'ignore': true });\n",
                "Deno.test({ name: 'deno-focused', fn: () => {}, only: true });\n",
                "Deno.test({ name: 'spread-ignore', fn: () => {}, ...options });\n",
                "Deno.test({ name: 'computed-ignore', fn: () => {}, [optionName]: true });\n",
                "Deno.test({ name: 'shorthand-ignore', fn: () => {}, ignore });\n",
                "Deno.test({ name: 'duplicate-ignore', fn: () => {}, ignore: false, ignore: true });\n",
                "Deno.test({ name: 'ambiguous-focus', fn: () => {}, only: false, only: true });\n",
                "Deno.test.ignore('deno-ignored-method', () => {});\n",
                "Deno.test.only('deno-focused-method', () => {});\n",
                "Deno.test('outside focus', () => {});\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, deno_test, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 2);
        assert!(
            tests
                .iter()
                .any(|test| test.native_test.as_ref().unwrap().name == "deno-focused")
        );
        assert!(
            tests
                .iter()
                .any(|test| test.native_test.as_ref().unwrap().name == "deno-focused-method")
        );

        let mixed_deno = project.path().join("tests/mixed_deno_test.ts");
        fs::write(
            &mixed_deno,
            concat!(
                "Deno.env.get('CI');\n",
                "Deno.test('global native', () => {});\n",
                "function local(Deno: { test: (name: string, body: () => void) => void }) {\n",
                "  Deno.test('locally shadowed', () => {});\n",
                "}\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, mixed_deno, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].native_test.as_ref().unwrap().name, "global native");

        let deno_invalid_overload = project.path().join("tests/deno_invalid_overload_test.ts");
        fs::write(
            &deno_invalid_overload,
            "Deno.test('invalid-overload', { ignore: true }, () => {});\n",
        )
        .unwrap();
        let tests = source_symbol_units(&context, deno_invalid_overload, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(tests.is_empty(), "unsupported overload cannot own proof");

        let deno_method_test = project.path().join("tests/deno_method_test.ts");
        fs::write(
            &deno_method_test,
            "Deno.test({ name: 'method-form', fn() {} });\n",
        )
        .unwrap();
        let tests = source_symbol_units(&context, deno_method_test, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].native_test.as_ref().unwrap().name, "method-form");

        let deno_accessor_test = project.path().join("tests/deno_accessor_test.ts");
        fs::write(
            &deno_accessor_test,
            concat!(
                "Deno.test({ name: 'getter-form', get fn() { return () => {}; } });\n",
                "Deno.test({ name: 'setter-form', set fn(value) {} });\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, deno_accessor_test, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(tests.is_empty(), "accessor methods are not test callbacks");

        let deno_variable_ignore = project.path().join("tests/deno_variable_ignore_test.ts");
        fs::write(
            &deno_variable_ignore,
            concat!(
                "const ignored = { name: 'variable-ignore', fn: () => {}, ignore: true };\n",
                "Deno.test(ignored);\n",
                "Deno.test('active', () => {});\n",
            ),
        )
        .unwrap();
        let tests = source_symbol_units(&context, deno_variable_ignore, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].native_test.as_ref().unwrap().name, "active");

        for (filename, source) in [
            (
                "deno_variable_focus_test.ts",
                "Deno.test({ name: 'unknown-options', fn: () => {}, ...focused });\n",
            ),
            (
                "deno_variable_dynamic_test.ts",
                "declare const options: unknown;\nDeno.test(options);\n",
            ),
        ] {
            let deno_unknown_options = project.path().join("tests").join(filename);
            fs::write(&deno_unknown_options, source).unwrap();
            let tests = source_symbol_units(&context, deno_unknown_options, "typescript")
                .unwrap()
                .into_iter()
                .filter(|unit| unit.exposure == ArtifactExposure::Test)
                .collect::<Vec<_>>();
            assert!(
                tests.is_empty(),
                "nonliteral Deno.test options cannot establish an active proof owner"
            );
        }

        let shadowed_deno = project.path().join("tests/shadowed_test.ts");
        fs::write(
            &shadowed_deno,
            "function helper(Deno: { test: (title: string, body: () => void) => void }) { Deno.test('shadowed Deno', () => {}); }\n",
        )
        .unwrap();
        let tests = source_symbol_units(&context, shadowed_deno, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(
            tests.is_empty(),
            "a shadowed Deno global is not a native test"
        );
    }

    #[test]
    fn deno_workspace_task_globs_and_jsonc_enable_exact_test_discovery() {
        let project = tempfile::tempdir().unwrap();
        fs::create_dir_all(project.path().join("tools")).unwrap();
        fs::write(
            project.path().join("deno.jsonc"),
            concat!(
                "{\n",
                "  // Root workspace task selects a concrete test-file glob.\n",
                "  \"workspace\": [\"tools\"],\n",
                "  \"tasks\": {\n",
                "    \"test\": \"deno test -A tools/*_test.ts && deno task frontend:test\",\n",
                "  },\n",
                "}\n",
            ),
        )
        .unwrap();
        fs::write(project.path().join("tools/deno.json"), "{}\n").unwrap();
        let context = InventoryContext {
            workspace_root: project.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let selected = project.path().join("tools/check_test.ts");
        fs::write(&selected, "Deno.test('parity check', () => {});\n").unwrap();
        let tests = source_symbol_units(&context, selected, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].native_test.as_ref().unwrap().provider, "deno");
        assert_eq!(tests[0].native_test.as_ref().unwrap().name, "parity check");

        let unselected = project.path().join("tools/ordinary.ts");
        fs::write(&unselected, "Deno.test('not selected', () => {});\n").unwrap();
        let tests = source_symbol_units(&context, unselected, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert!(tests.is_empty());

        assert_eq!(
            parse_deno_jsonc(r#"{"url": "https://example.test/a//b", "items": [1,],}"#).unwrap()["url"],
            "https://example.test/a//b"
        );
    }

    #[test]
    fn required_external_scopes_include_deno_test_task_roots() {
        assert_eq!(
            deno_target_root(Path::new("nested"), "/outside/workspace/test.ts"),
            PathBuf::from("nested"),
            "absolute targets must conservatively retain the manifest scope"
        );
        assert_eq!(
            deno_test_task_roots("deno test -A $TEST_FILES", Path::new("nested")),
            BTreeSet::from([PathBuf::from("nested")]),
            "dynamic test selections must require the full manifest scope"
        );
        let project = tempfile::tempdir().unwrap();
        fs::create_dir_all(project.path().join("tools")).unwrap();
        fs::create_dir_all(project.path().join("frontend")).unwrap();
        fs::write(
            project.path().join("deno.jsonc"),
            concat!(
                "{\n",
                "  // Direct native tests and delegated framework tasks share the workspace.\n",
                "  \"tasks\": {\n",
                "    \"test\": \"deno test -A tools/*_test.ts && deno task frontend:test\",\n",
                "    \"frontend:test\": \"deno run -A vitest run\",\n",
                "    \"structured\": {\"command\": \"deno\", \"args\": [\"test\", \"-A\", \"tools/*_test.ts\"]},\n",
                "    \"structured-dynamic\": {\"command\": \"deno\", \"args\": [\"test\", \"-A\", \"$TEST_FILES\"]}\n",
                "  },\n",
                "}\n",
            ),
        )
        .unwrap();
        fs::write(
            project.path().join("frontend/vitest.config.ts"),
            "export default {};\n",
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: project.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "typescript".into(),
                serde_yaml::from_str("{ roots: [tools, frontend] }").unwrap(),
            )]),
        };
        let units = InventoryRegistry::discover(&context, &profile).unwrap();
        let scopes = required_external_inventory_scopes(&context, &profile, &units.units).unwrap();
        assert!(scopes.contains(&ExternalInventoryScope {
            provider: "deno".into(),
            scope: RepoPath::new("deno.jsonc").unwrap(),
            root: Some(RepoPath::new("tools").unwrap()),
        }));
        assert!(scopes.contains(&ExternalInventoryScope {
            provider: "vitest".into(),
            scope: RepoPath::new("frontend/vitest.config.ts").unwrap(),
            root: Some(RepoPath::new("frontend").unwrap()),
        }));
        assert_eq!(
            scopes
                .iter()
                .filter(|scope| scope.provider == "deno")
                .count(),
            2
        );
        assert!(scopes.contains(&ExternalInventoryScope {
            provider: "deno".into(),
            scope: RepoPath::new("deno.jsonc").unwrap(),
            root: None,
        }));
    }

    #[test]
    fn semantic_diff_preserves_literal_meaning_and_rejects_false_renames() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("model.ts");
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        fs::write(&path, "function api() { return \"a b\"; }\n").unwrap();
        let before = source_symbol_units(&context, path.clone(), "typescript").unwrap();
        fs::write(&path, "function api() { return \"ab\"; }\n").unwrap();
        let after = source_symbol_units(&context, path.clone(), "typescript").unwrap();
        assert!(
            semantic_diff(&before, &after)
                .iter()
                .any(|change| change.kind == SemanticChangeKind::PrivateModification)
        );

        fs::write(&path, "function old() { return \"old\"; }\n").unwrap();
        let before = source_symbol_units(&context, path.clone(), "typescript").unwrap();
        fs::write(&path, "function new() { return \"new\"; }\n").unwrap();
        let after = source_symbol_units(&context, path.clone(), "typescript").unwrap();
        let changes = semantic_diff(&before, &after);
        assert!(
            !changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Rename)
        );
        assert!(
            changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Deletion)
        );
        assert!(
            changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Addition)
        );
    }

    #[test]
    fn semantic_diff_does_not_infer_cross_file_renames() {
        let path_a = RepoPath::new("src/a.ts").unwrap();
        let path_b = RepoPath::new("src/b.ts").unwrap();
        let before = vec![ArtifactUnit {
            adapter: "typescript".into(),
            path: path_a,
            identity: "typescript:src/a.ts::old".into(),
            kind: ArtifactUnitKind::Symbol,
            exposure: ArtifactExposure::Private,
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: 0,
                byte_end: 1,
                line_start: 1,
                line_end: 1,
            },
            digest: "before".into(),
            structural_digest: "shape".into(),
            native_test: None,
            native_test_applicability: None,
        }];
        let after = vec![ArtifactUnit {
            adapter: "typescript".into(),
            path: path_b,
            identity: "typescript:src/b.ts::new".into(),
            kind: ArtifactUnitKind::Symbol,
            exposure: ArtifactExposure::Private,
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: 0,
                byte_end: 1,
                line_start: 1,
                line_end: 1,
            },
            digest: "after".into(),
            structural_digest: "shape".into(),
            native_test: None,
            native_test_applicability: None,
        }];
        let changes = semantic_diff(&before, &after);
        assert_eq!(changes.len(), 2);
        assert!(
            changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Deletion)
        );
        assert!(
            changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Addition)
        );
    }

    #[test]
    fn inactive_rust_cfg_units_are_inventory_only() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "#[cfg(feature = \"enterprise\")]\n",
                "pub fn enterprise() {}\n",
                "#[cfg(feature = \"enterprise\")]\n",
                "pub mod external;\n",
                "#[cfg(feature = \"enterprise\")]\n",
                "pub mod inline { pub fn nested() {} }\n",
                "#[cfg(feature = \"enterprise\")]\n",
                "#[test]\n",
                "fn enterprise_test() {}\n",
                "#[test]\n",
                "#[ignore = \"not portable\"]\n",
                "fn ignored_test() {}\n",
                "#[test]\n",
                "#[cfg_attr(feature = \"slow\", ignore)]\n",
                "fn cfg_attr_ignored_test() {}\n",
                "pub fn active() {}\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/external.rs"),
            "pub fn nested_external() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[features]\nenterprise = []\nslow = []\n",
            ),
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([("rust".into(), serde_yaml::Value::Null)]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let units = units.units;
        let enterprise = units
            .iter()
            .find(|unit| unit.identity.contains("enterprise"))
            .unwrap();
        assert!(matches!(
            enterprise.reachability,
            ArtifactReachability::Conditional { .. }
        ));
        for name in ["nested", "nested_external"] {
            assert!(units.iter().any(|unit| {
                unit.identity.contains(name)
                    && matches!(unit.reachability, ArtifactReachability::Conditional { .. })
            }));
        }
        assert!(units.iter().any(|unit| {
            unit.identity.ends_with("::active") && unit.reachability == ArtifactReachability::Active
        }));
        assert!(units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "enterprise_test")
                && unit.reachability == ArtifactReachability::Inactive
        }));
        assert!(units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "ignored_test")
                && unit.reachability == ArtifactReachability::Inactive
        }));
        assert!(units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "cfg_attr_ignored_test")
                && unit.reachability == ArtifactReachability::Active
        }));

        let selected_feature_context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let selected_feature_profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("features: [slow]").unwrap(),
            )]),
        };
        let selected_feature_units =
            InventoryRegistry::discover(&selected_feature_context, &selected_feature_profile)
                .unwrap()
                .units;
        assert!(selected_feature_units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "cfg_attr_ignored_test")
                && unit.reachability == ArtifactReachability::Inactive
        }));

        let disabled_feature_context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let disabled_feature_profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("features: []").unwrap(),
            )]),
        };
        let disabled_feature_units =
            InventoryRegistry::discover(&disabled_feature_context, &disabled_feature_profile)
                .unwrap()
                .units;
        assert!(disabled_feature_units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "cfg_attr_ignored_test")
                && unit.reachability == ArtifactReachability::Active
        }));
    }

    #[test]
    fn rust_inventory_models_effective_public_items_and_private_modules() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "pub struct Request;\n",
                "pub enum Error { Failed }\n",
                "pub trait Service { fn call(&self); }\n",
                "pub const LIMIT: usize = 1;\n",
                "pub type Alias = Request;\n",
                "mod private { pub fn helper() {} }\n",
                "pub use Request as ExportedRequest;\n",
            ),
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let units = discover_rust(
            &context,
            &[RepoPath::new("src/lib.rs").unwrap()],
            &serde_yaml::Value::Null,
        )
        .unwrap()
        .units;
        let exposure = |suffix: &str| {
            units
                .iter()
                .find(|unit| unit.identity.ends_with(suffix))
                .map(|unit| unit.exposure.clone())
        };
        for name in [
            "::Request",
            "::Error",
            "::Service",
            "::LIMIT",
            "::Alias",
            "::ExportedRequest",
        ] {
            assert_eq!(exposure(name), Some(ArtifactExposure::Public), "{name}");
        }
        assert_eq!(
            exposure("::impl(trait(Service))::call"),
            Some(ArtifactExposure::Public)
        );
        assert_eq!(
            exposure("::private::helper"),
            Some(ArtifactExposure::Private)
        );
    }

    #[test]
    fn cargo_roots_exclude_targets_with_disabled_required_features() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"feature-roots\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[features]\ndefault = [\"default_api\"]\ndefault_api = []\nadmin = []\n",
                "[[bin]]\nname = \"admin\"\npath = \"src/admin.rs\"\nrequired-features = [\"admin\"]\n",
            ),
        )
        .unwrap();
        fs::write(temp.path().join("src/lib.rs"), "pub fn api() {}\n").unwrap();
        fs::write(temp.path().join("src/admin.rs"), "fn main() {}\n").unwrap();
        let default_roots = cargo_roots(temp.path(), &serde_yaml::Value::Null).unwrap();
        assert!(
            !default_roots
                .iter()
                .any(|path| path.ends_with("src/admin.rs"))
        );
        let enabled = serde_yaml::from_str("features: [admin]").unwrap();
        let enabled_roots = cargo_roots(temp.path(), &enabled).unwrap();
        assert!(
            enabled_roots
                .iter()
                .any(|path| path.ends_with("src/admin.rs"))
        );
        let no_default = serde_yaml::from_str("no_default_features: true").unwrap();
        assert!(
            !cargo_enabled_features(
                "feature-roots",
                &BTreeMap::from([("default".into(), vec!["default_api".into()])]),
                &no_default,
            )
            .contains("default_api")
        );
    }

    #[test]
    fn cargo_feature_closure_follows_strong_but_not_weak_dependency_features() {
        let declared = BTreeMap::from([
            ("default".into(), vec!["base".into()]),
            (
                "base".into(),
                vec!["optional/serde".into(), "weak?/std".into()],
            ),
            ("optional".into(), Vec::new()),
            ("weak".into(), Vec::new()),
        ]);
        let enabled =
            cargo_enabled_features("feature-fixture", &declared, &serde_yaml::Value::Null);

        assert!(enabled.contains("base"));
        assert!(enabled.contains("optional"));
        assert!(!enabled.contains("weak"));
    }

    #[test]
    fn cargo_features_are_package_scoped_and_default_is_not_synthesized() {
        let package_a = BTreeMap::from([
            ("default".into(), vec!["base".into()]),
            ("base".into(), Vec::new()),
            ("enabled".into(), Vec::new()),
        ]);
        let package_b = BTreeMap::from([("enabled".into(), Vec::new())]);
        let settings = serde_yaml::from_str::<serde_yaml::Value>(
            "features: [a/enabled]\nno_default_features: true\n",
        )
        .unwrap();

        let enabled_a = cargo_enabled_features("a", &package_a, &settings);
        let enabled_b = cargo_enabled_features("b", &package_b, &settings);
        assert!(enabled_a.contains("enabled"));
        assert!(!enabled_a.contains("default"));
        assert!(enabled_b.is_empty());

        let empty_package = BTreeMap::new();
        let defaults = cargo_enabled_features("empty", &empty_package, &serde_yaml::Value::Null);
        assert!(defaults.is_empty());
    }

    #[test]
    fn rust_inventory_preserves_shared_test_file_cargo_harnesses() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::create_dir_all(temp.path().join("tests")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"harness-sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
                "[[test]]\nname = \"integration\"\npath = \"tests/integration.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            "#[cfg(test)]\nmod shared;\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("tests/integration.rs"),
            "#[path = \"../src/shared.rs\"]\nmod shared;\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/shared.rs"),
            "#[test]\nfn same_test() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test").unwrap(),
            )]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let units = units.units;
        let tests = units
            .iter()
            .filter(|unit| unit.path == RepoPath::new("src/shared.rs").unwrap())
            .filter_map(|unit| unit.native_test.as_ref())
            .collect::<Vec<_>>();
        let harnesses = tests
            .iter()
            .filter_map(|test| test.harness.as_deref())
            .collect::<BTreeSet<_>>();
        assert_eq!(tests.len(), 2);
        assert_eq!(
            harnesses,
            BTreeSet::from(["Cargo.toml::harness_sample", "Cargo.toml::integration"])
        );
        assert!(tests.iter().all(|test| test.name == "shared::same_test"));
    }

    #[test]
    fn rust_inventory_marks_custom_cargo_harnesses_partial_without_inventing_ids() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::create_dir_all(temp.path().join("tests")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"custom-harness-sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
                "[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = true\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            "pub fn preserved_production_symbol() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("tests/custom.rs"),
            concat!(
                "mod cases;\n",
                "#[test]\nfn custom_test() {}\n",
                "#[tokio::test]\nasync fn custom_tokio_test() {}\n",
                "fn local_harness_entrypoint() {}\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("tests/cases.rs"),
            "#[test]\nfn imported_case_test() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\nadditional_roots: [tests/cases.rs]").unwrap(),
            )]),
        };
        let staged_manifest = concat!(
            "[package]\nname = \"custom-harness-sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            "[lib]\npath = \"src/lib.rs\"\n",
            "[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n",
        );
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::from([(
                    PathBuf::from("Cargo.toml"),
                    staged_manifest.as_bytes().to_vec(),
                )]),
            },
            &profile,
        )
        .unwrap();

        assert_eq!(
            inventory.incomplete_scopes,
            vec![InventoryScopeAssessment {
                provider: "rust".into(),
                scope: RepoPath::new("Cargo.toml").unwrap(),
                root: None,
                status: InventoryScopeStatus::Partial,
            }]
        );
        assert!(inventory.units.iter().any(|unit| {
            unit.identity == "rust:src/lib.rs::lib::preserved_production_symbol"
                && unit.exposure == ArtifactExposure::Public
        }));
        assert!(inventory.units.iter().any(|unit| {
            unit.path == RepoPath::new("tests/custom.rs").unwrap()
                && unit.identity.ends_with("::custom_test")
                && unit.native_test.is_none()
                && unit.exposure == ArtifactExposure::Test
        }));
        assert!(!inventory.units.iter().any(|unit| {
            unit.native_test.as_ref().is_some_and(|test| {
                matches!(
                    test.name.as_str(),
                    "custom_test" | "custom_tokio_test" | "imported_case_test"
                )
            })
        }));
    }

    #[test]
    fn rust_inventory_discovers_tokio_tests_in_standard_libtest_targets() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"tokio-test-inventory\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[workspace]\n",
                "[dev-dependencies]\ntokio = { version = \"1\", features = [\"macros\", \"rt\"] }\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "pub fn add(a: u32, b: u32) -> u32 { a + b }\n",
                "#[cfg(test)]\n",
                "mod tests {\n",
                "    #[tokio::test]\n",
                "    async fn tokio_add() { assert_eq!(super::add(2, 3), 5); }\n",
                "}\n",
            ),
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test").unwrap(),
            )]),
        };

        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();

        assert!(inventory.incomplete_scopes.is_empty());
        let tokio_tests = inventory
            .units
            .iter()
            .filter_map(|unit| unit.native_test.as_ref().map(|test| (unit, test)))
            .filter(|(_, test)| test.name == "tests::tokio_add")
            .collect::<Vec<_>>();
        assert_eq!(tokio_tests.len(), 1);
        let (unit, test) = tokio_tests[0];
        assert_eq!(unit.path, RepoPath::new("src/lib.rs").unwrap());
        assert_eq!(test.provider, "rust");
        assert_eq!(
            test.harness.as_deref(),
            Some("Cargo.toml::tokio_test_inventory")
        );
        assert_eq!(unit.reachability, ArtifactReachability::Active);
    }

    #[test]
    fn rust_inventory_classifies_benches_and_examples_by_target_kind() {
        let temp = tempfile::tempdir().unwrap();
        for directory in ["src", "tests", "benches", "examples"] {
            fs::create_dir_all(temp.path().join(directory)).unwrap();
        }
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"harness-target-kinds\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\ncrate-type = [\"rlib\", \"cdylib\"]\ntest = false\nharness = false\n",
                "[[test]]\nname = \"custom-test\"\npath = \"tests/custom.rs\"\nharness = false\n",
                "[[bench]]\nname = \"standard-bench\"\npath = \"benches/standard.rs\"\n",
                "[[bench]]\nname = \"custom-bench\"\npath = \"benches/custom.rs\"\nharness = false\n",
                "[[example]]\nname = \"library-format-example\"\npath = \"examples/library_format.rs\"\ncrate-type = [\"rlib\"]\ntest = true\nharness = false\n",
            ),
        )
        .unwrap();
        fs::write(temp.path().join("src/lib.rs"), "pub fn api() {}\n").unwrap();
        fs::write(
            temp.path().join("tests/custom.rs"),
            "#[test]\nfn custom_test_case() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("benches/standard.rs"),
            "#[test]\nfn standard_bench_case() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("benches/custom.rs"),
            "#[test]\nfn custom_bench_case() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("examples/library_format.rs"),
            "#[test]\nfn custom_example_case() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let test_names = inventory
            .units
            .iter()
            .filter_map(|unit| unit.native_test.as_ref().map(|test| test.name.as_str()))
            .collect::<BTreeSet<_>>();

        assert!(test_names.contains("standard_bench_case"));
        assert!(!test_names.contains("custom_test_case"));
        assert!(!test_names.contains("custom_bench_case"));
        assert!(!test_names.contains("custom_example_case"));
        assert!(!test_names.contains("custom_library_case"));
        assert_eq!(
            inventory.incomplete_scopes,
            vec![InventoryScopeAssessment {
                provider: "rust".into(),
                scope: RepoPath::new("Cargo.toml").unwrap(),
                root: None,
                status: InventoryScopeStatus::Partial,
            }]
        );
    }

    #[test]
    fn excluded_custom_cargo_target_does_not_make_inventory_partial() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("tests")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"excluded-custom-harness\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("tests/custom.rs"),
            "#[test]\nfn unavailable_case() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec!["tests/custom.rs".into()],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();

        assert!(inventory.incomplete_scopes.is_empty());
        assert!(
            !inventory
                .units
                .iter()
                .any(|unit| unit.path == RepoPath::new("tests/custom.rs").unwrap())
        );
    }

    #[test]
    fn disabled_custom_cargo_bench_does_not_make_inventory_partial() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("benches")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"disabled-custom-bench\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[[bench]]\nname = \"custom\"\npath = \"benches/custom.rs\"\nbench = false\nharness = false\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("benches/custom.rs"),
            "#[test]\nfn disabled_bench_case() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();

        assert!(inventory.incomplete_scopes.is_empty());
        assert!(!inventory.units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "disabled_bench_case")
        }));
    }

    #[test]
    fn virtual_workspace_manifest_overlay_marks_native_tests_unknown() {
        let temp = tempfile::tempdir().unwrap();
        let workspace_root = temp.path().join("nested-workspace");
        let member = workspace_root.join("member");
        fs::create_dir_all(member.join("tests")).unwrap();
        fs::write(
            workspace_root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"member\"]\nresolver = \"2\"\n",
        )
        .unwrap();
        fs::write(
            member.join("Cargo.toml"),
            concat!(
                "[package]\nname = \"workspace-member\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[[test]]\nname = \"integration\"\npath = \"tests/integration.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            member.join("tests/integration.rs"),
            "#[test]\nfn workspace_member_test() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test").unwrap(),
            )]),
        };
        let staged_workspace_manifest = "[workspace]\nmembers = []\nresolver = \"2\"\n";
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::from([(
                    PathBuf::from("nested-workspace/Cargo.toml"),
                    staged_workspace_manifest.as_bytes().to_vec(),
                )]),
            },
            &profile,
        )
        .unwrap();

        assert_eq!(
            inventory.incomplete_scopes,
            vec![InventoryScopeAssessment {
                provider: "rust".into(),
                scope: RepoPath::new("nested-workspace/Cargo.toml").unwrap(),
                root: None,
                status: InventoryScopeStatus::Partial,
            }]
        );
        assert!(!inventory.units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "workspace_member_test")
        }));
    }

    #[test]
    fn rust_inventory_marks_unknown_build_script_cfg_incomplete_without_guessing_tests() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"build-cfg-sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\nbuild = \"build.rs\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("build.rs"),
            "fn main() { std::fs::write(\"build-ran\", \"yes\").unwrap(); println!(\"cargo:rustc-cfg=project_cfg\"); }\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "#[cfg(unix)]\n#[test]\nfn unix_test() {}\n",
                "#[cfg(windows)]\n#[test]\nfn windows_test() {}\n",
                "#[cfg_attr(unix, test)]\nfn unix_cfg_attr_test() {}\n",
                "#[cfg_attr(windows, test)]\nfn windows_cfg_attr_test() {}\n",
                "#[cfg_attr(project_cfg, test)]\nfn emitted_cfg_test() {}\n",
                "#[cfg(project_cfg)]\nmod conditional { #[test] fn conditional_test() {} }\n",
                "#[cfg(project_cfg)]\nmod possibly_missing;\n",
                "#[cfg(project_cfg)]\n#[path = \"missing_generated.rs\"]\nmod generated_module;\n",
                "#[cfg(project_cfg)]\ninclude!(concat!(env!(\"OUT_DIR\"), \"/generated.rs\"));\n",
                "#[cfg_attr(project_cfg, path = \"custom_path.rs\")]\nmod path_selected;\n",
                "#[cfg_attr(unix, path = \"unix_platform.rs\")]\nmod platform;\n",
                "#[cfg_attr(unix, cfg(windows))]\npub fn false_on_linux() {}\n",
                "#[cfg(not(project_cfg))]\npub fn unknown_under_negation() {}\n",
                "#[cfg(unix)]\npub fn active_on_linux() {}\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/conditional.rs"),
            "#[test]\nfn external_conditional_test() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/unix_platform.rs"),
            "pub fn unix_platform_symbol() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/custom_path.rs"),
            "pub fn custom_path_symbol() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/path_selected.rs"),
            "pub fn default_path_symbol() {}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\ntarget: x86_64-unknown-linux-gnu").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let native_tests = inventory
            .units
            .iter()
            .filter_map(|unit| {
                unit.native_test
                    .as_ref()
                    .map(|test| (test.name.as_str(), &unit.reachability))
            })
            .collect::<Vec<_>>();
        let active_names = native_tests
            .iter()
            .filter(|(_, reachability)| **reachability == ArtifactReachability::Active)
            .map(|(name, _)| *name)
            .collect::<BTreeSet<_>>();

        assert_eq!(
            inventory.incomplete_scopes,
            vec![InventoryScopeAssessment {
                provider: "rust".into(),
                scope: RepoPath::new("Cargo.toml").unwrap(),
                root: None,
                status: InventoryScopeStatus::Partial,
            }]
        );
        assert!(active_names.contains("unix_test"));
        assert!(active_names.contains("unix_cfg_attr_test"));
        assert!(!native_tests.iter().any(|(name, _)| {
            matches!(*name, "emitted_cfg_test" | "external_conditional_test")
        }));
        assert!(native_tests.iter().any(|(name, reachability)| {
            *name == "conditional::conditional_test"
                && matches!(reachability, ArtifactReachability::Conditional { .. })
        }));
        assert!(inventory.units.iter().any(|unit| {
            unit.path == RepoPath::new("src/unix_platform.rs").unwrap()
                && unit.identity.ends_with("::unix_platform_symbol")
        }));
        assert!(!inventory.units.iter().any(|unit| {
            unit.path == RepoPath::new("src/custom_path.rs").unwrap()
                || unit.path == RepoPath::new("src/path_selected.rs").unwrap()
        }));
        for name in ["false_on_linux", "unknown_under_negation"] {
            assert!(inventory.units.iter().any(|unit| {
                unit.identity.contains(&format!("::{name}"))
                    && matches!(unit.reachability, ArtifactReachability::Conditional { .. })
            }));
        }
        assert!(inventory.units.iter().any(|unit| {
            unit.identity.contains("::active_on_linux")
                && unit.reachability == ArtifactReachability::Active
        }));
        assert!(!temp.path().join("build-ran").exists());
    }

    #[test]
    fn known_build_cfg_conditions_resolve_without_partial_inventory() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"known-cfg-sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "#[cfg(unix)]\n#[test]\nfn unix_test() {}\n",
                "#[cfg(windows)]\n#[test]\nfn windows_test() {}\n",
                "#[cfg_attr(unix, test)]\nfn unix_cfg_attr_test() {}\n",
                "#[cfg_attr(windows, test)]\nfn windows_cfg_attr_test() {}\n",
                "#[cfg_attr(unix, path = \"unix_platform.rs\")]\nmod platform;\n",
                "#[cfg_attr(windows, path = \"windows_platform.rs\")]\nmod fallback;\n",
                "#[cfg(windows)]\n#[cfg_attr(unix, path = \"unused.rs\")]\n",
                "#[path = \"windows.rs\"]\nmod inactive_multi_path;\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/unix_platform.rs"),
            "pub fn unix_platform_symbol() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/fallback.rs"),
            "pub fn fallback_platform_symbol() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/windows_platform.rs"),
            "pub fn windows_platform_symbol() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/inactive_multi_path.rs"),
            "this is deliberately not valid Rust\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\ntarget: x86_64-unknown-linux-gnu").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let active_names = inventory
            .units
            .iter()
            .filter(|unit| unit.reachability == ArtifactReachability::Active)
            .filter_map(|unit| unit.native_test.as_ref().map(|test| test.name.as_str()))
            .collect::<BTreeSet<_>>();

        assert!(inventory.incomplete_scopes.is_empty());
        assert!(active_names.contains("unix_test"));
        assert!(active_names.contains("unix_cfg_attr_test"));
        assert!(!active_names.contains("windows_test"));
        assert!(!active_names.contains("windows_cfg_attr_test"));
        assert!(inventory.units.iter().any(|unit| {
            unit.path == RepoPath::new("src/unix_platform.rs").unwrap()
                && unit.identity.ends_with("::unix_platform_symbol")
        }));
        assert!(inventory.units.iter().any(|unit| {
            unit.path == RepoPath::new("src/fallback.rs").unwrap()
                && unit.identity.ends_with("::fallback_platform_symbol")
        }));
        assert!(
            !inventory
                .units
                .iter()
                .any(|unit| { unit.path == RepoPath::new("src/windows_platform.rs").unwrap() })
        );
    }

    #[test]
    fn target_cfg_families_and_architecture_aliases_follow_rustc() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"wasm-cfg-sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "#[cfg_attr(unix, test)]\nfn unix_test() {}\n",
                "#[cfg_attr(target_family = \"wasm\", test)]\nfn wasm_test() {}\n",
                "#[cfg(target_arch = \"x86\")]\npub fn x86_only() {}\n",
                "#[cfg(target_arch = \"i686\")]\npub fn i686_only() {}\n",
            ),
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\ntarget: wasm32-unknown-unknown").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let active_names = inventory
            .units
            .iter()
            .filter(|unit| unit.reachability == ArtifactReachability::Active)
            .filter_map(|unit| unit.native_test.as_ref().map(|test| test.name.as_str()))
            .collect::<BTreeSet<_>>();

        assert!(inventory.incomplete_scopes.is_empty());
        assert!(active_names.contains("wasm_test"));
        assert!(!active_names.contains("unix_test"));

        let emscripten_profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\ntarget: wasm32-unknown-emscripten").unwrap(),
            )]),
        };
        let emscripten_inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &emscripten_profile,
        )
        .unwrap();
        let emscripten_test_names = emscripten_inventory
            .units
            .iter()
            .filter(|unit| unit.reachability == ArtifactReachability::Active)
            .filter_map(|unit| unit.native_test.as_ref().map(|test| test.name.as_str()))
            .collect::<BTreeSet<_>>();
        assert!(emscripten_inventory.incomplete_scopes.is_empty());
        assert!(emscripten_test_names.contains("wasm_test"));
        assert!(emscripten_test_names.contains("unix_test"));

        let x86_profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("target: i686-unknown-linux-gnu").unwrap(),
            )]),
        };
        let x86_inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &x86_profile,
        )
        .unwrap();
        assert!(x86_inventory.incomplete_scopes.is_empty());
        assert!(x86_inventory.units.iter().any(|unit| {
            unit.identity.contains("::x86_only")
                && unit.reachability == ArtifactReachability::Active
        }));
        assert!(x86_inventory.units.iter().any(|unit| {
            unit.identity.contains("::i686_only")
                && matches!(unit.reachability, ArtifactReachability::Conditional { .. })
        }));

        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "#[cfg(target_arch = \"riscv32\")]\n#[test]\n",
                "fn riscv32_test() {}\n",
            ),
        )
        .unwrap();
        let riscv_profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\ntarget: riscv32imc-unknown-none-elf").unwrap(),
            )]),
        };
        let riscv_inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &riscv_profile,
        )
        .unwrap();
        assert!(riscv_inventory.incomplete_scopes.is_empty());
        assert!(riscv_inventory.units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "riscv32_test")
                && unit.reachability == ArtifactReachability::Active
        }));
    }

    #[test]
    fn source_symbols_use_cargo_resolved_feature_cfg() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"resolved-feature-cfg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
                "[features]\ndefault = [\"a\"]\na = []\nb = []\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "#[cfg(not(feature = \"a\"))]\npub fn excluded() {}\n",
                "#[cfg_attr(feature = \"a\", test)]\nfn default_feature_test() {}\n",
            ),
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\nfeatures: [b]").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();

        assert!(inventory.incomplete_scopes.is_empty());
        assert!(inventory.units.iter().any(|unit| {
            unit.identity.contains("::excluded")
                && matches!(unit.reachability, ArtifactReachability::Conditional { .. })
        }));
        assert!(!inventory.units.iter().any(|unit| {
            unit.identity.contains("::excluded")
                && unit.reachability == ArtifactReachability::Active
        }));
        assert!(inventory.units.iter().any(|unit| {
            unit.native_test
                .as_ref()
                .is_some_and(|test| test.name == "default_feature_test")
                && unit.reachability == ArtifactReachability::Active
        }));
    }

    #[test]
    fn unknown_target_architecture_cfg_remains_uncertain() {
        let settings = serde_yaml::from_str("target: mystery64-unknown-none-elf").unwrap();
        let cfg = cfg_context(&settings, false, "default", None);
        let file =
            syn::parse_file("#[cfg(target_arch = \"x86_64\")] pub fn arch_specific() {}").unwrap();

        assert!(!cfg.target_arch_known);
        assert_eq!(
            cfg_eval_known(&syn::parse_quote!(target_arch = "x86_64"), &cfg),
            None
        );
        assert!(rust_file_has_unknown_inventory_cfg(&file, &cfg, Some(true)));
    }

    #[test]
    fn source_identity_merge_preserves_distinct_declarations() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"duplicate-source-identity\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            "pub type VALUE = u8;\npub const VALUE: VALUE = 7;\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([("rust".into(), serde_yaml::Value::Null)]),
        };
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        let fragment = discover_rust(&context, &[], &serde_yaml::Value::Null).unwrap();
        let same_identity = fragment
            .units
            .iter()
            .filter(|unit| {
                unit.kind == ArtifactUnitKind::Symbol
                    && unit.path == RepoPath::new("src/lib.rs").unwrap()
                    && unit.identity.ends_with("::VALUE")
            })
            .collect::<Vec<_>>();

        assert_eq!(same_identity.len(), 2);
        assert_ne!(
            same_identity[0].span.byte_start,
            same_identity[1].span.byte_start
        );
        let error = InventoryRegistry::discover(&context, &profile).unwrap_err();
        assert!(error.to_string().contains("duplicate identities"));
        assert!(error.to_string().contains("rust:src/lib.rs::lib::VALUE"));
    }

    #[test]
    fn build_script_without_inventory_relevant_cfg_does_not_make_scope_partial() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"build-script-only\"\nversion = \"0.1.0\"\nedition = \"2024\"\nbuild = \"build.rs\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("build.rs"),
            "fn main() { std::fs::write(\"build-ran\", \"yes\").unwrap(); println!(\"cargo:rustc-cfg=unused_cfg\"); }\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/lib.rs"),
            concat!(
                "pub fn api() {}\n",
                "#[cfg(windows)]\n#[cfg(unused_cfg)]\n",
                "mod inactive { #[cfg(unused_cfg)] #[test] fn inactive_test() {} }\n",
                "#[cfg_attr(unused_cfg, cfg_attr(windows, test))]\n",
                "fn windows_only_test() {}\n",
            ),
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "rust".into(),
                serde_yaml::from_str("mode: test\ntarget: x86_64-unknown-linux-gnu").unwrap(),
            )]),
        };
        let inventory = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();

        assert!(inventory.incomplete_scopes.is_empty());
        assert!(!temp.path().join("build-ran").exists());
    }

    #[test]
    fn rust_native_test_discovery_recognizes_builtin_and_tokio_test_attributes() {
        let cfg = CfgContext {
            values: BTreeSet::from(["unix".into()]),
            target_arch_known: true,
            features_known: true,
            unknown_features: BTreeSet::new(),
        };
        let builtin: Vec<syn::Attribute> = syn::parse_quote!(#[test]);
        let tokio: Vec<syn::Attribute> = syn::parse_quote!(#[tokio::test]);
        let tokio_with_args: Vec<syn::Attribute> =
            syn::parse_quote!(#[tokio::test(flavor = "current_thread")]);
        let unrelated: Vec<syn::Attribute> = syn::parse_quote!(#[other::test]);
        let known_cfg_attr: Vec<syn::Attribute> = syn::parse_quote!(#[cfg_attr(unix, tokio::test)]);
        let unknown_cfg_attr: Vec<syn::Attribute> =
            syn::parse_quote!(#[cfg_attr(repository_test, tokio::test)]);

        assert_eq!(rust_test_attribute_status(&builtin, &cfg), Some(true));
        assert_eq!(rust_test_attribute_status(&tokio, &cfg), Some(true));
        assert_eq!(
            rust_test_attribute_status(&tokio_with_args, &cfg),
            Some(true)
        );
        assert_eq!(rust_test_attribute_status(&unrelated, &cfg), Some(false));
        assert_eq!(
            rust_test_attribute_status(&known_cfg_attr, &cfg),
            Some(true)
        );
        assert_eq!(rust_test_attribute_status(&unknown_cfg_attr, &cfg), None);

        let unknown_meta = &unknown_cfg_attr[0].meta;
        assert!(rust_meta_may_affect_inventory(unknown_meta, &cfg));
    }

    #[test]
    fn language_aware_profile_discovers_each_supported_semantic_boundary() {
        let temp = tempfile::tempdir().unwrap();
        for directory in ["src", "web", "api", "docs", "schema"] {
            fs::create_dir_all(temp.path().join(directory)).unwrap();
        }
        fs::write(
            temp.path().join("Cargo.toml"),
            "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        fs::write(temp.path().join("src/lib.rs"), "pub fn rust_api() {}\n").unwrap();
        fs::write(
            temp.path().join("web/app.js"),
            "export function javascriptApi() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("web/app.ts"),
            "export interface TypeScriptApi { value: string }\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("api/openapi.yaml"),
            "openapi: 3.1.0\npaths:\n  /users:\n    get:\n      responses: {}\n",
        )
        .unwrap();
        fs::write(temp.path().join("docs/guide.md"), "# Semantic guide\n").unwrap();
        fs::write(
            temp.path().join("schema/data.json"),
            r#"{"user":{"name":"Ada"}}"#,
        )
        .unwrap();
        fs::write(temp.path().join("schema/data.yaml"), "user:\n  name: Ada\n").unwrap();
        fs::write(
            temp.path().join("schema/model.schema.json"),
            r#"{"properties":{"user":{"type":"string"}}}"#,
        )
        .unwrap();
        let roots = |value: &str| {
            serde_yaml::from_str::<serde_yaml::Value>(&format!("{{ roots: [{value}] }}")).unwrap()
        };
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([
                ("rust".into(), serde_yaml::Value::Null),
                ("javascript".into(), roots("web/app.js")),
                ("typescript".into(), roots("web/app.ts")),
                ("openapi".into(), roots("api/openapi.yaml")),
                ("markdown".into(), roots("docs/guide.md")),
                ("json".into(), roots("schema/data.json")),
                ("yaml".into(), roots("schema/data.yaml")),
                ("json-schema".into(), roots("schema/model.schema.json")),
            ]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let units = units.units;
        for expected in [
            "rust:src/lib.rs::lib::rust_api",
            "javascript:web/app.js::javascriptApi",
            "typescript:web/app.ts::TypeScriptApi",
            "openapi:api/openapi.yaml::GET /users",
            "markdown:docs/guide.md::heading::Semantic guide",
            "json:schema/data.json::pointer::/user/name",
            "yaml:schema/data.yaml::pointer::/user/name",
            "json-schema:schema/model.schema.json::pointer::/properties/user/type",
        ] {
            assert!(
                units.iter().any(|unit| unit.identity == expected),
                "missing {expected}"
            );
        }
    }

    #[test]
    fn text_language_inventory_exposes_qualified_symbols_and_tests() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::create_dir_all(temp.path().join("tests")).unwrap();
        fs::write(
            temp.path().join("src/service.py"),
            "class Service:\n    def submit(self):\n        return True\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/service.go"),
            "type Service struct{}\nfunc (s *Service) Submit() {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("tests/service_test.go"),
            "func TestService(t *testing.T) {}\n",
        )
        .unwrap();
        fs::write(
            temp.path().join("src/service.sh"),
            "function run_service {\n  echo ok\n}\n",
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([
                ("python".into(), serde_yaml::Value::Null),
                ("go".into(), serde_yaml::Value::Null),
                ("shell".into(), serde_yaml::Value::Null),
            ]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let units = units.units;
        for expected in [
            "python:src/service.py::Service",
            "python:src/service.py::Service::submit",
            "go:src/service.go::Service",
            "go:src/service.go::Service::Submit",
            "go:tests/service_test.go::TestService",
            "shell:src/service.sh::run_service",
        ] {
            assert!(
                units.iter().any(|unit| unit.identity == expected),
                "missing {expected}"
            );
        }
        assert!(units.iter().any(|unit| {
            unit.identity == "go:tests/service_test.go::TestService"
                && unit.exposure == ArtifactExposure::Test
        }));
    }

    #[test]
    fn native_test_identity_resolution_preserves_titles_and_rejects_duplicates() {
        let source = concat!(
            "import { it, test } from \"vitest\";\n",
            "it(\"keyword-first\", async () => {\n",
            "  expect(true).toBe(true);\n",
            "});\n",
            "test(\"other\", () => {});\n",
            "Deno.test(\"deno-native\", () => {});\n",
        );
        let tests = discover_tests("typescript", source).expect("tests");
        assert_eq!(
            tests
                .iter()
                .map(|test| test.identity.as_str())
                .collect::<Vec<_>>(),
            ["keyword-first", "other", "deno-native"]
        );
        assert!(tests[0].byte_end > tests[0].byte_start);
        assert_eq!(tests[0].line_start, 2);
        assert_eq!(tests[0].line_end, 4);

        let inactive = concat!(
            "import { describe, it, test } from \"vitest\";\n",
            "describe.skip(\"blocked suite\", () => {\n",
            "  test(\"nested skipped test\", () => {});\n",
            "});\n",
            "xdescribe(\"also blocked\", () => { it(\"nested x test\", () => {}); });\n",
            "test.skip(\"direct skipped test\", () => {});\n",
            "it.skip(\"direct skipped spec\", () => {});\n",
            "test(\"active test\", () => {});\n",
        );
        let active = discover_tests("typescript", inactive).expect("inactive test filtering");
        assert_eq!(
            active
                .iter()
                .map(|test| test.identity.as_str())
                .collect::<Vec<_>>(),
            ["active test"]
        );

        let rust = "#[test]\nfn exact_test() {}\nfn helper() {}\n";
        let resolved = resolve_test("rust", rust, "exact_test").expect("Rust test");
        assert_eq!(resolved.identity, "exact_test");
        assert_eq!(resolved.line_start, 1);
        assert_eq!(resolved.line_end, 2);
        let ignored_rust = "#[test]\n#[ignore]\nfn inactive_test() {}\n";
        assert!(resolve_test("rust", ignored_rust, "inactive_test").is_err());
        let cfg_attr_ignored =
            "#[test]\n#[cfg_attr(feature = \"slow\", ignore)]\nfn inactive_test() {}\n";
        assert!(resolve_test("rust", cfg_attr_ignored, "inactive_test").is_ok());

        let duplicate =
            r#"import { it } from "vitest"; it("duplicate", () => {}); it("duplicate", () => {});"#;
        let error = resolve_test("javascript", duplicate, "duplicate")
            .expect_err("duplicate titles must not resolve");
        assert!(error.to_string().contains("ambiguous"));

        let duplicate_deno =
            r#"Deno.test("duplicate", () => {}); Deno.test("duplicate", () => {});"#;
        let error = resolve_test("typescript", duplicate_deno, "duplicate")
            .expect_err("duplicate Deno.test titles must not resolve");
        assert!(error.to_string().contains("ambiguous"));

        let escaped = r#"import { it } from "vitest"; it("unicode \u{1f600}", () => {});"#;
        let resolved =
            resolve_test("javascript", escaped, "unicode 😀").expect("Unicode test title escape");
        assert_eq!(resolved.identity, "unicode 😀");

        let surrogate = r#"import { it } from "vitest"; it("surrogate \uD83D\uDE00", () => {});"#;
        let resolved = resolve_test("javascript", surrogate, "surrogate 😀")
            .expect("surrogate pair test title escape");
        assert_eq!(resolved.identity, "surrogate 😀");

        let non_escape = r#"import { it } from "vitest"; it("non-escape \a \z \&", () => {});"#;
        let resolved = resolve_test("javascript", non_escape, "non-escape a z &")
            .expect("ECMAScript non-escape title");
        assert_eq!(resolved.identity, "non-escape a z &");
    }

    #[test]
    fn javascript_inventory_rejects_duplicate_test_identities() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join("package.json"),
            r#"{"private":true,"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"^2.1.8"}}"#,
        )
        .unwrap();
        let path = temp.path().join("search.test.ts");
        fs::write(
            &path,
            "import { it } from \"vitest\";\nit(\"duplicate\", () => {});\nit(\"duplicate\", () => {});\n",
        )
        .unwrap();
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };

        let tests = source_symbol_units(&context, path, "typescript")
            .unwrap()
            .into_iter()
            .filter(|unit| unit.exposure == ArtifactExposure::Test)
            .collect::<Vec<_>>();
        assert_eq!(tests.len(), 2);
        assert_eq!(tests[0].identity, tests[1].identity);
    }

    #[test]
    fn openapi_semantic_diff_tracks_operation_content_and_path_renames() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("openapi.yaml");
        let context = InventoryContext {
            workspace_root: temp.path().into(),
            profile: "default".into(),
            settings: serde_yaml::Value::Null,
            excludes: vec![],
            overlays: BTreeMap::new(),
        };
        fs::write(
            &path,
            "paths:\n  /old:\n    get:\n      summary: Read user\n",
        )
        .unwrap();
        let before = openapi_operations(&context, path.clone()).unwrap();
        fs::write(
            &path,
            "paths:\n  /old:\n    get:\n      summary: Read account\n",
        )
        .unwrap();
        let modified = openapi_operations(&context, path.clone()).unwrap();
        assert!(
            semantic_diff(&before, &modified)
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Modification)
        );

        fs::write(
            &path,
            "paths:\n  /new:\n    get:\n      summary: Read account\n",
        )
        .unwrap();
        let renamed = openapi_operations(&context, path).unwrap();
        assert!(
            semantic_diff(&modified, &renamed)
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Rename)
        );

        fs::write(
            temp.path().join("openapi.yaml"),
            "paths:\n  /new:\n    delete:\n      summary: Read account\n",
        )
        .unwrap();
        let method_changed =
            openapi_operations(&context, temp.path().join("openapi.yaml")).unwrap();
        let method_changes = semantic_diff(&renamed, &method_changed);
        assert!(
            method_changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Deletion)
        );
        assert!(
            method_changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::PublicAddition)
        );
        assert!(
            !method_changes
                .iter()
                .any(|change| change.kind == SemanticChangeKind::Rename)
        );
    }

    #[test]
    fn json_schema_provider_discovers_exact_pointer_identities() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join("schema.json"),
            r#"{"properties":{"user":{"type":"string"}}}"#,
        )
        .unwrap();
        let profile = InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "json-schema".into(),
                serde_yaml::from_str("{ roots: [schema.json] }").unwrap(),
            )]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: temp.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .unwrap();
        let units = units.units;
        assert!(units.iter().any(|unit| {
            unit.kind == ArtifactUnitKind::SchemaNode
                && unit.identity == "json-schema:schema.json::pointer::/properties/user/type"
                && unit.exposure == ArtifactExposure::Public
        }));
    }
}
