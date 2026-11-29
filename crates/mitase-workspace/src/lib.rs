#![forbid(unsafe_code)]
use anyhow::{Context, Result, bail};
use globset::{Glob, GlobSet, GlobSetBuilder};
use mitase_authoring::{AUTHORING_SCHEMA, AuthoringDocument};
use mitase_code_intel::resolve_symbol;
use mitase_inventory::{
    ArtifactUnit, ArtifactUnitKind, InventoryContext, InventoryRegistry, TestResolution,
    discover_tests_in_path, resolve_test_from_tests, resolve_test_in_path,
};
use mitase_project_model::{CONFIG_SCHEMA, EffectiveProjectConfig, ProjectConfig};
use mitase_spec_model::format_sha256;
use mitase_spec_model::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct LoadedDocument {
    pub path: PathBuf,
    pub document: SemanticDocument,
    pub authoring_metrics: AuthoringMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthoringMetrics {
    pub nonblank_lines: usize,
    pub top_level_items: usize,
}

impl AuthoringMetrics {
    fn from_source(source: &str, document: &SemanticDocument) -> Self {
        let nonblank_lines = source
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count();
        let top_level_items = match document {
            SemanticDocument::Philosophies { philosophies, .. } => philosophies.len(),
            SemanticDocument::Policies { policies, .. } => policies.len(),
            SemanticDocument::Requirements { requirements, .. } => requirements.len(),
            SemanticDocument::Features { features, .. } => features.len(),
        };
        Self {
            nonblank_lines,
            top_level_items,
        }
    }
}

/// Legacy schema marker recognized only to route explicit migration guidance.
/// Normal loading never parses this shape; see MITASE-SOURCE-001.
const LEGACY_SOURCE_SCHEMA: &str = "mitase/spec/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontendSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendDiagnostic {
    pub code: String,
    pub severity: FrontendSeverity,
    pub message: String,
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub end_line: Option<u32>,
    pub end_column: Option<u32>,
    pub label: Option<String>,
    pub candidates: Vec<String>,
    pub help: Option<String>,
}

impl FrontendDiagnostic {
    fn error(code: impl Into<String>, message: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            severity: FrontendSeverity::Error,
            message: message.into(),
            path: path.into(),
            line: None,
            column: None,
            end_line: None,
            end_column: None,
            label: None,
            candidates: Vec::new(),
            help: None,
        }
    }

    fn info(code: impl Into<String>, message: impl Into<String>, path: impl Into<String>) -> Self {
        let mut diagnostic = Self::error(code, message, path);
        diagnostic.severity = FrontendSeverity::Info;
        diagnostic
    }

    fn with_span(mut self, line: u32, column: u32, end_line: u32, end_column: u32) -> Self {
        self.line = Some(line);
        self.column = Some(column);
        self.end_line = Some(end_line);
        self.end_column = Some(end_column);
        self
    }

    fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn with_candidates(mut self, candidates: impl IntoIterator<Item = String>) -> Self {
        self.candidates = candidates.into_iter().collect();
        self
    }

    fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendDiagnosticError {
    pub diagnostic: FrontendDiagnostic,
}

impl std::fmt::Display for FrontendDiagnosticError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let diagnostic = &self.diagnostic;
        write!(formatter, "{}", diagnostic.path)?;
        if let (Some(line), Some(column)) = (diagnostic.line, diagnostic.column) {
            write!(formatter, ":{line}:{column}")?;
        }
        write!(formatter, ": {}", diagnostic.message)?;
        if !diagnostic.candidates.is_empty() {
            write!(
                formatter,
                " [candidates: {}]",
                diagnostic.candidates.join(", ")
            )?;
        }
        if let Some(help) = &diagnostic.help {
            write!(formatter, " [suggested action: {help}]")?;
        }
        Ok(())
    }
}

impl std::error::Error for FrontendDiagnosticError {}

#[derive(Clone)]
pub struct SpecWorkspace {
    pub root: PathBuf,
    pub config: EffectiveProjectConfig,
    pub documents: Vec<LoadedDocument>,
    /// Frontend information produced while resolving repository conventions.
    /// These diagnostics are informational and are rendered alongside
    /// validation diagnostics by CLI and LSP consumers.
    pub frontend_diagnostics: Vec<FrontendDiagnostic>,
    matcher: WorkspaceMatcher,
}
#[derive(Debug, Clone)]
struct WorkspaceMatcher {
    spec_roots: Vec<RepoPath>,
    excludes: Option<GlobSet>,
}

#[derive(Debug, Clone, Default)]
pub struct SpecIndex {
    pub anchors: BTreeMap<SpecAnchor, AnchorValue>,
    pub bindings: BTreeMap<SpecAnchor, ArtifactBinding>,
    /// Status for status-bearing specification items. Planned items are kept
    /// in the graph for discovery, but their ownership must not govern the
    /// current workspace.
    pub item_status: BTreeMap<SpecId, ItemStatus>,
    pub contracts: BTreeMap<SpecAnchor, Contract>,
    pub criteria_to_implementations: BTreeMap<SpecAnchor, Vec<SpecAnchor>>,
    pub criteria_to_verifications: BTreeMap<SpecAnchor, Vec<SpecAnchor>>,
    pub criteria_to_rules: BTreeMap<SpecAnchor, Vec<SpecAnchor>>,
    pub rules_to_principles: BTreeMap<SpecAnchor, Vec<SpecAnchor>>,
    /// Reverse governance relations derived from authored Rule `governed_by`
    /// anchors. Source documents must not duplicate this relation.
    pub principles_to_rules: BTreeMap<SpecAnchor, Vec<SpecAnchor>>,
    pub binding_to_contracts: BTreeMap<SpecAnchor, Vec<SpecAnchor>>,
    pub item_anchors: BTreeMap<SpecId, Vec<SpecAnchor>>,
    pub item_paths: BTreeMap<SpecId, PathBuf>,
    pub path_to_targets: BTreeMap<String, Vec<BoundTargetRef>>,
    pub criterion_status: BTreeMap<SpecAnchor, ItemStatus>,
    pub artifact_units: Vec<ArtifactUnit>,
    pub artifact_owners: BTreeMap<String, Vec<OwnershipRef>>,
    /// Authored exact target identities, including planned items and targets
    /// whose lifecycle is absent. This is catalog context, not current proof
    /// evidence.
    pub all_target_to_artifact: BTreeMap<BoundTargetRef, String>,
    /// Current exact target identities from non-planned, present, uniquely
    /// resolved targets.
    pub target_to_artifact: BTreeMap<BoundTargetRef, String>,
    /// Current implementation claims from non-planned, present, and uniquely
    /// resolved targets.
    pub criteria_to_implementation_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Current verification claims from non-planned, present, and uniquely
    /// resolved targets.
    pub criteria_to_verification_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Full implementation graph, including planned catalog entries.
    pub all_criteria_to_implementation_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Full verification graph, including planned catalog entries.
    pub all_criteria_to_verification_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    pub contracts_by_target: BTreeMap<BoundTargetRef, Vec<SpecAnchor>>,
    /// Current exact verification coverage from non-planned, present, and
    /// uniquely resolved implementation and verification targets.
    pub verification_by_target: BTreeMap<BoundTargetRef, Vec<BoundTargetRef>>,
    /// Full authored verification coverage, including planned and absent
    /// catalog entries. These relations are not current proof evidence.
    pub all_verification_by_target: BTreeMap<BoundTargetRef, Vec<BoundTargetRef>>,
    /// Generated target -> exact source targets.
    pub generated_from: BTreeMap<BoundTargetRef, Vec<BoundTargetRef>>,
    /// Exact source target -> generated targets derived from it.
    pub generated_by_source: BTreeMap<BoundTargetRef, Vec<BoundTargetRef>>,
    /// Public governance targets mapped to the capability boundary they expose.
    pub exposes_by_target: BTreeMap<BoundTargetRef, BoundTargetRef>,
    pub inventory_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OwnershipRef {
    pub binding: SpecAnchor,
    pub scope_id: LocalId,
    pub target_id: Option<LocalId>,
}
#[derive(Debug, Clone)]
pub enum AnchorValue {
    Principle(Principle),
    Rule(Rule),
    Criterion(Criterion),
    Binding(ArtifactBinding),
    Contract(Contract),
}

impl SpecWorkspace {
    pub fn load(start: impl AsRef<Path>) -> Result<Self> {
        let root = find_root(start.as_ref())?;
        let config_path = root.join("mitase.yaml");
        let config_source = fs::read_to_string(&config_path)
            .with_context(|| format!("read {}", config_path.display()))?;
        let effective_config = match EffectiveProjectConfig::from_source(&root, &config_source) {
            Ok(config) => config,
            Err(_) if is_obsolete_pre_release_config(&config_source) => {
                return Err(frontend_error(
                    FrontendDiagnostic::error(
                        "MITASE-CONFIG-001",
                        "configuration uses an obsolete pre-release mitase/config/v1 shape",
                        config_path.to_string_lossy(),
                    )
                    .with_span(1, 1, 1, 1)
                    .with_candidates([CONFIG_SCHEMA.to_string()])
                    .with_help("rewrite mitase.yaml using the current mitase/config/v1 model"),
                ));
            }
            Err(error) => {
                return Err(frontend_error(config_parse_diagnostic(
                    &config_path,
                    &config_source,
                    &error,
                )));
            }
        };
        if effective_config.schema != CONFIG_SCHEMA {
            bail!("config schema must be {CONFIG_SCHEMA}");
        }
        let matcher = WorkspaceMatcher::build(&effective_config.config)?;
        let mut paths = Vec::new();
        for spec_root in &effective_config.workspace.spec_roots {
            collect_yaml(&root, spec_root.as_path(), &mut paths)?;
        }
        paths.sort();
        let mut documents = Vec::new();
        for path in paths {
            let source = fs::read_to_string(&path)?;
            let document = load_spec_document(&source, &path)?;
            let authoring_metrics = AuthoringMetrics::from_source(&source, &document);
            documents.push(LoadedDocument {
                path,
                document,
                authoring_metrics,
            });
        }
        let frontend_diagnostics = effective_config
            .applied_conventions
            .iter()
            .map(|convention| config_convention_diagnostic(&config_path, convention))
            .collect();
        Ok(Self {
            root,
            config: effective_config,
            documents,
            frontend_diagnostics,
            matcher,
        })
    }
    pub fn index(&self) -> Result<SpecIndex> {
        SpecIndex::build(self)
    }

    pub fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
        Ok(fs::read(path)?)
    }

    pub fn read_to_string(&self, path: &Path) -> Result<String> {
        Ok(String::from_utf8(self.read_bytes(path)?)?)
    }
    pub fn path_is_spec(&self, path: &Path) -> bool {
        self.matcher.contains(&self.matcher.spec_roots, path)
    }
    pub fn path_is_artifact(&self, path: &Path) -> bool {
        !path.is_absolute() && !self.path_is_excluded(path)
    }
    pub fn path_is_excluded(&self, path: &Path) -> bool {
        self.matcher.is_excluded(path)
    }
}

fn load_spec_document(source: &str, path: &Path) -> Result<SemanticDocument> {
    match declared_schema(source).as_deref() {
        Some(schema) if schema == LEGACY_SOURCE_SCHEMA => {
            return Err(frontend_error(
                FrontendDiagnostic::error(
                    "MITASE-SOURCE-001",
                    "legacy mitase/spec/v1 source is not accepted as workspace authoring input",
                    path.to_string_lossy(),
                )
                .with_span(schema_span(source).0, schema_span(source).1, schema_span(source).0, schema_span(source).1 + 1)
                .with_candidates([AUTHORING_SCHEMA.to_string()])
                .with_help(format!(
                    "run `mitase migrate {} --stdout` and save the result as mitase/authoring/v2 source",
                    path.display()
                )),
            ));
        }
        Some(AUTHORING_SCHEMA) => {
            let authoring = AuthoringDocument::parse(source).map_err(|error| {
                frontend_error(
                    FrontendDiagnostic::error(
                        "MITASE-AUTHORING-001",
                        format!("authoring document is invalid: {error}"),
                        path.to_string_lossy(),
                    )
                    .with_span(
                        error_span(source, &error).0,
                        error_span(source, &error).1,
                        error_span(source, &error).0,
                        error_span(source, &error).1 + 1,
                    )
                    .with_candidates([AUTHORING_SCHEMA.to_string()])
                    .with_help(
                        "fix the YAML and keep the document schema set to mitase/authoring/v2",
                    ),
                )
            })?;
            return authoring
                .normalize()
                .map(|normalized| normalized.semantic)
                .map_err(|error| frontend_error(normalization_diagnostic(source, path, &error)));
        }
        _ => {}
    }

    if is_obsolete_pre_release_spec(source) {
        return Err(frontend_error(
            FrontendDiagnostic::error(
                "MITASE-SOURCE-003",
                "document uses an obsolete pre-release specification shape",
                path.to_string_lossy(),
            )
            .with_span(1, 1, 1, 1)
            .with_candidates([AUTHORING_SCHEMA.to_string()])
            .with_help("rewrite the document using the mitase/authoring/v2 schema"),
        ));
    }
    match serde_yaml::from_str::<serde_yaml::Value>(source) {
        Ok(_) => Err(frontend_error(
            FrontendDiagnostic::error(
                "MITASE-SOURCE-004",
                "specification document declares an unknown schema",
                path.to_string_lossy(),
            )
            .with_span(
                schema_span(source).0,
                schema_span(source).1,
                schema_span(source).0,
                schema_span(source).1 + 1,
            )
            .with_candidates([AUTHORING_SCHEMA.to_string()])
            .with_help("fix the YAML and declare mitase/authoring/v2"),
        )),
        Err(error) => Err(frontend_error(
            FrontendDiagnostic::error(
                "MITASE-SOURCE-004",
                format!("specification document is not valid YAML: {error}"),
                path.to_string_lossy(),
            )
            .with_span(
                error_span(source, &error.to_string()).0,
                error_span(source, &error.to_string()).1,
                error_span(source, &error.to_string()).0,
                error_span(source, &error.to_string()).1 + 1,
            )
            .with_candidates([AUTHORING_SCHEMA.to_string()])
            .with_help("fix the YAML and declare mitase/authoring/v2"),
        )),
    }
}

fn frontend_error(diagnostic: FrontendDiagnostic) -> anyhow::Error {
    anyhow::Error::new(FrontendDiagnosticError { diagnostic })
}

fn config_parse_diagnostic(path: &Path, source: &str, error: &str) -> FrontendDiagnostic {
    FrontendDiagnostic::error(
        "MITASE-CONFIG-002",
        format!("configuration is invalid: {error}"),
        path.to_string_lossy(),
    )
    .with_span(
        error_span(source, error).0,
        error_span(source, error).1,
        error_span(source, error).0,
        error_span(source, error).1 + 1,
    )
    .with_candidates([CONFIG_SCHEMA.to_string()])
    .with_help("fix mitase.yaml and keep its schema set to mitase/config/v1")
}

fn config_convention_diagnostic(path: &Path, convention: &str) -> FrontendDiagnostic {
    let key = convention.split('=').next().unwrap_or(convention);
    FrontendDiagnostic::info(
        "MITASE-CONFIG-003",
        format!("applied repository configuration convention: {convention}"),
        path.to_string_lossy(),
    )
    .with_span(1, 1, 1, 1)
    .with_label(key)
    .with_candidates([convention.to_string()])
    .with_help(format!(
        "keep this convention or set {key} explicitly in mitase.yaml"
    ))
}

fn normalization_diagnostic(
    source: &str,
    path: &Path,
    error: &mitase_authoring::NormalizationError,
) -> FrontendDiagnostic {
    let (code, candidates, help, field) = match error {
        mitase_authoring::NormalizationError::NoCandidates { field } => (
            "MITASE-AUTHORING-002",
            Vec::new(),
            format!("set {field} explicitly; inference has no unique candidate"),
            field.as_str(),
        ),
        mitase_authoring::NormalizationError::Ambiguous { field, candidates } => (
            "MITASE-AUTHORING-003",
            candidates.clone(),
            format!("set {field} explicitly to one exact candidate"),
            field.as_str(),
        ),
        mitase_authoring::NormalizationError::UnknownReference { field, value } => (
            "MITASE-AUTHORING-004",
            vec![value.clone()],
            format!("replace {value} with the exact local reference expected by {field}"),
            field.as_str(),
        ),
    };
    let mut diagnostic = FrontendDiagnostic::error(
        code,
        format!("normalize authoring document: {error}"),
        path.to_string_lossy(),
    )
    .with_label(field)
    .with_candidates(candidates)
    .with_help(help);
    if let Some((line, column)) = field_span(source, field) {
        diagnostic = diagnostic.with_span(line, column, line, column + 1);
    }
    diagnostic
}

fn schema_span(source: &str) -> (u32, u32) {
    source
        .lines()
        .enumerate()
        .find(|(_, line)| line.trim_start().starts_with("schema:"))
        .map(|(line, value)| {
            (
                line as u32 + 1,
                value.find("schema").unwrap_or(0) as u32 + 1,
            )
        })
        .unwrap_or((1, 1))
}

fn error_span(source: &str, error: &str) -> (u32, u32) {
    let line = error
        .split("line ")
        .nth(1)
        .and_then(|value| value.split_whitespace().next())
        .and_then(|value| value.trim_end_matches(',').parse::<u32>().ok());
    let column = error
        .split("column ")
        .nth(1)
        .and_then(|value| value.split_whitespace().next())
        .and_then(|value| value.trim_end_matches([',', '.']).parse::<u32>().ok());
    match (line, column) {
        (Some(line), Some(column)) => (line, column),
        _ => schema_span(source),
    }
}

fn field_span(source: &str, field: &str) -> Option<(u32, u32)> {
    let fields = field.split('.').collect::<Vec<_>>();
    let mut stack = Vec::<(&str, usize)>::new();
    let mut best = None;
    for (line, value) in source.lines().enumerate() {
        let trimmed = value.trim_start();
        let Some(separator) = trimmed.find(':') else {
            continue;
        };
        let key = trimmed[..separator].trim();
        if key.is_empty() || key.contains(char::is_whitespace) {
            continue;
        }
        let indent = value.len() - trimmed.len();
        while stack
            .last()
            .is_some_and(|(_, parent_indent)| *parent_indent >= indent)
        {
            stack.pop();
        }
        if stack.len() < fields.len() && fields[stack.len()] == key {
            let column = indent + trimmed.find(key).unwrap_or(0) + 1;
            stack.push((key, indent));
            best = Some((line as u32 + 1, column as u32));
            if stack.len() == fields.len() {
                return best;
            }
        }
    }
    best
}

fn declared_schema(source: &str) -> Option<String> {
    serde_yaml::from_str::<serde_yaml::Value>(source)
        .ok()
        .and_then(|value| {
            value
                .get("schema")
                .and_then(serde_yaml::Value::as_str)
                .map(str::to_owned)
        })
}

fn is_obsolete_pre_release_spec(source: &str) -> bool {
    [
        "satisfies:",
        "verifies:",
        "documents:",
        "enforces:",
        "generated_from:",
        "evidences:",
        "names:",
        "binding:",
    ]
    .iter()
    .any(|field| {
        source
            .lines()
            .any(|line| line.trim_start().starts_with(field))
    })
}

fn is_obsolete_pre_release_config(source: &str) -> bool {
    ["version:", "spec:", "validate:"]
        .iter()
        .any(|field| source.lines().any(|line| line.starts_with(field)))
}

impl SpecIndex {
    pub fn build(workspace: &SpecWorkspace) -> Result<Self> {
        let mut out = Self::default();
        let mut ids = BTreeSet::new();
        for loaded in &workspace.documents {
            match &loaded.document {
                SemanticDocument::Philosophies { philosophies, .. } => {
                    for item in philosophies {
                        unique_item(&mut ids, &item.id)?;
                        out.item_paths.insert(item.id.clone(), loaded.path.clone());
                        for p in &item.principles {
                            out.insert(
                                item.id.clone(),
                                LocalAnchorKind::Principle,
                                p.id.clone(),
                                AnchorValue::Principle(p.clone()),
                            )?;
                        }
                        for b in &item.bindings {
                            out.insert_binding(&item.id, b)?;
                        }
                    }
                }
                SemanticDocument::Policies { policies, .. } => {
                    for item in policies {
                        unique_item(&mut ids, &item.id)?;
                        out.item_paths.insert(item.id.clone(), loaded.path.clone());
                        for rule in &item.rules {
                            let anchor = out.insert(
                                item.id.clone(),
                                LocalAnchorKind::Rule,
                                rule.id.clone(),
                                AnchorValue::Rule(rule.clone()),
                            )?;
                            out.rules_to_principles
                                .insert(anchor, rule.governed_by.clone());
                        }
                        for b in &item.bindings {
                            out.insert_binding(&item.id, b)?;
                        }
                    }
                }
                SemanticDocument::Requirements { requirements, .. } => {
                    for item in requirements {
                        unique_item(&mut ids, &item.id)?;
                        out.item_status.insert(item.id.clone(), item.status);
                        out.item_paths.insert(item.id.clone(), loaded.path.clone());
                        for criterion in &item.criteria {
                            let anchor = out.insert(
                                item.id.clone(),
                                LocalAnchorKind::Criterion,
                                criterion.id.clone(),
                                AnchorValue::Criterion(criterion.clone()),
                            )?;
                            out.criterion_status.insert(anchor.clone(), item.status);
                            out.criteria_to_rules
                                .insert(anchor, criterion.governed_by.clone());
                        }
                        for b in &item.bindings {
                            out.insert_binding(&item.id, b)?;
                        }
                    }
                }
                SemanticDocument::Features { features, .. } => {
                    for item in features {
                        unique_item(&mut ids, &item.id)?;
                        out.item_status.insert(item.id.clone(), item.status);
                        out.item_paths.insert(item.id.clone(), loaded.path.clone());
                        for b in &item.bindings {
                            out.insert_binding(&item.id, b)?;
                        }
                        for contract in &item.contracts {
                            let anchor = out.insert(
                                item.id.clone(),
                                LocalAnchorKind::Contract,
                                contract.id.clone(),
                                AnchorValue::Contract(contract.clone()),
                            )?;
                            out.contracts.insert(anchor.clone(), contract.clone());
                            for p in &contract.participants {
                                out.binding_to_contracts
                                    .entry(p.target.binding.clone())
                                    .or_default()
                                    .push(anchor.clone());
                            }
                        }
                    }
                }
            }
        }
        for (anchor, binding) in &out.bindings {
            for target in &binding.targets {
                if !workspace.path_is_artifact(target.path.as_path()) {
                    bail!(
                        "target path {} is excluded from inventory",
                        target.path.display()
                    );
                }
                if workspace.path_is_excluded(target.path.as_path()) {
                    bail!(
                        "target path {} is excluded by workspace.excludes",
                        target.path.display()
                    );
                }
                out.path_to_targets
                    .entry(target.path.to_string_lossy().into_owned())
                    .or_default()
                    .push(BoundTargetRef {
                        binding: anchor.clone(),
                        target_id: target.id.clone(),
                    });
                for claim in &target.claims {
                    match (binding.role, claim) {
                        (BindingRole::Implementation, TargetClaim::Satisfies { criterion }) => out
                            .criteria_to_implementations
                            .entry(criterion.clone())
                            .or_default()
                            .push(anchor.clone()),
                        (BindingRole::Verification, TargetClaim::Verifies { criterion, .. }) => out
                            .criteria_to_verifications
                            .entry(criterion.clone())
                            .or_default()
                            .push(anchor.clone()),
                        _ => {}
                    }
                }
            }
        }
        for values in out
            .criteria_to_implementations
            .values_mut()
            .chain(out.criteria_to_verifications.values_mut())
            .chain(out.binding_to_contracts.values_mut())
        {
            values.sort();
            values.dedup();
        }
        for (rule, principles) in &out.rules_to_principles {
            for principle in principles {
                out.principles_to_rules
                    .entry(principle.clone())
                    .or_default()
                    .push(rule.clone());
            }
        }
        for values in out.principles_to_rules.values_mut() {
            values.sort();
            values.dedup();
        }
        let profile = workspace
            .config
            .inventory
            .profiles
            .iter()
            .find(|profile| profile.id == workspace.config.inventory.active_profile)
            .ok_or_else(|| anyhow::anyhow!("active inventory profile is not defined"))?;
        match InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: workspace.root.clone(),
                profile: profile.id.clone(),
                settings: serde_yaml::Value::Null,
                excludes: workspace
                    .config
                    .workspace
                    .excludes
                    .iter()
                    .map(|p| p.0.clone())
                    .collect(),
                overlays: BTreeMap::new(),
            },
            profile,
        ) {
            Ok(units) => out.artifact_units = units,
            Err(error) => out.inventory_error = Some(error.to_string()),
        }
        // A current relation is evidence only when both its owner and its
        // exact ArtifactTarget are current. Keep the authored relation maps
        // separate so planned and retired targets remain queryable without
        // accidentally becoming current proof coverage.
        let units_by_path = inventory_units_by_path(&out.artifact_units);
        let mut current_target_refs = BTreeSet::new();
        let mut current_implementation_target_refs = BTreeSet::new();
        let mut current_verification_target_refs = BTreeSet::new();
        for (binding_anchor, binding) in &out.bindings {
            let active_binding = !matches!(
                out.item_status.get(&binding_anchor.item),
                Some(ItemStatus::Planned)
            );
            for target in &binding.targets {
                if !active_binding || target.lifecycle == ArtifactTargetLifecycle::Absent {
                    continue;
                }
                let target_ref = BoundTargetRef {
                    binding: binding_anchor.clone(),
                    target_id: target.id.clone(),
                };
                if artifact_identities_for_target(units_by_path.get(&target.path), target).len()
                    != 1
                {
                    continue;
                }
                current_target_refs.insert(target_ref.clone());
                match binding.role {
                    BindingRole::Implementation => {
                        current_implementation_target_refs.insert(target_ref);
                    }
                    BindingRole::Verification => {
                        current_verification_target_refs.insert(target_ref);
                    }
                    _ => {}
                }
            }
        }
        for (binding_anchor, binding) in &out.bindings {
            let active_binding = !matches!(
                out.item_status.get(&binding_anchor.item),
                Some(ItemStatus::Planned)
            );
            for target in &binding.targets {
                let current_target = target.lifecycle != ArtifactTargetLifecycle::Absent;
                let target_ref = BoundTargetRef {
                    binding: binding_anchor.clone(),
                    target_id: target.id.clone(),
                };
                let identities =
                    artifact_identities_for_target(units_by_path.get(&target.path), target);
                if identities.len() == 1 {
                    let identity = &identities[0];
                    out.all_target_to_artifact
                        .insert(target_ref.clone(), identity.clone());
                    if active_binding && current_target {
                        out.target_to_artifact
                            .insert(target_ref.clone(), identity.clone());
                        current_target_refs.insert(target_ref.clone());
                        match binding.role {
                            BindingRole::Implementation => {
                                current_implementation_target_refs.insert(target_ref.clone());
                            }
                            BindingRole::Verification => {
                                current_verification_target_refs.insert(target_ref.clone());
                            }
                            _ => {}
                        }
                    }
                }
                if identities.len() == 1
                    && current_target
                    && matches!(
                        binding.role,
                        BindingRole::Implementation | BindingRole::Verification
                    )
                    && !matches!(
                        out.item_status.get(&binding_anchor.item),
                        Some(ItemStatus::Planned)
                    )
                {
                    let identity = &identities[0];
                    out.artifact_owners
                        .entry(identity.clone())
                        .or_default()
                        .push(OwnershipRef {
                            binding: binding_anchor.clone(),
                            scope_id: target.id.clone(),
                            target_id: Some(target.id.clone()),
                        });
                }
                for claim in &target.claims {
                    match (binding.role, claim) {
                        (BindingRole::Implementation, TargetClaim::Satisfies { criterion }) => {
                            out.all_criteria_to_implementation_targets
                                .entry(criterion.clone())
                                .or_default()
                                .push(target_ref.clone());
                            if current_implementation_target_refs.contains(&target_ref) {
                                out.criteria_to_implementation_targets
                                    .entry(criterion.clone())
                                    .or_default()
                                    .push(target_ref.clone());
                            }
                        }
                        (
                            BindingRole::Verification,
                            TargetClaim::Verifies {
                                criterion, covers, ..
                            },
                        ) => {
                            out.all_criteria_to_verification_targets
                                .entry(criterion.clone())
                                .or_default()
                                .push(target_ref.clone());
                            for covered in covers {
                                out.all_verification_by_target
                                    .entry(covered.clone())
                                    .or_default()
                                    .push(target_ref.clone());
                            }
                            if active_binding
                                && current_verification_target_refs.contains(&target_ref)
                            {
                                out.criteria_to_verification_targets
                                    .entry(criterion.clone())
                                    .or_default()
                                    .push(target_ref.clone());
                                for covered in covers {
                                    let covered_satisfies_criterion =
                                        out.target(covered).is_some_and(|covered_target| {
                                            covered_target.claims.iter().any(|claim| {
                                                matches!(
                                                    claim,
                                                    TargetClaim::Satisfies {
                                                        criterion: actual
                                                    } if actual == criterion
                                                )
                                            })
                                        });
                                    if current_implementation_target_refs.contains(covered)
                                        && covered_satisfies_criterion
                                        && matches!(
                                            out.anchors.get(criterion),
                                            Some(AnchorValue::Criterion(_))
                                        )
                                    {
                                        out.verification_by_target
                                            .entry(covered.clone())
                                            .or_default()
                                            .push(target_ref.clone());
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    match claim {
                        TargetClaim::Exposes { target }
                            if active_binding && current_target_refs.contains(&target_ref) =>
                        {
                            out.exposes_by_target
                                .insert(target_ref.clone(), target.clone());
                        }
                        TargetClaim::GeneratedFrom { targets }
                            if active_binding && current_target_refs.contains(&target_ref) =>
                        {
                            out.generated_from
                                .entry(target_ref.clone())
                                .or_default()
                                .extend(targets.iter().cloned());
                            for source in targets {
                                out.generated_by_source
                                    .entry(source.clone())
                                    .or_default()
                                    .push(target_ref.clone());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        for (binding_anchor, binding) in &out.bindings {
            if matches!(
                out.item_status.get(&binding_anchor.item),
                Some(ItemStatus::Planned)
            ) {
                continue;
            }
            for scope in &binding.owns {
                for unit in &out.artifact_units {
                    if scope_matches(scope, unit) {
                        let exact_owner_exists = out
                            .artifact_owners
                            .get(&unit.identity)
                            .is_some_and(|owners| {
                                owners.iter().any(|owner| owner.target_id.is_some())
                            });
                        // Exact target ownership has an explicit precedence rule.
                        // Overlapping scopes belonging to different bindings remain
                        // visible as multiple OwnershipRefs and are ambiguous.
                        if exact_owner_exists {
                            continue;
                        }
                        out.artifact_owners
                            .entry(unit.identity.clone())
                            .or_default()
                            .push(OwnershipRef {
                                binding: binding_anchor.clone(),
                                scope_id: scope.id.clone(),
                                target_id: None,
                            });
                    }
                }
            }
        }
        for (contract_anchor, contract) in &out.contracts {
            out.contracts_by_target
                .entry(contract.source.clone())
                .or_default()
                .push(contract_anchor.clone());
            for participant in &contract.participants {
                out.contracts_by_target
                    .entry(participant.target.clone())
                    .or_default()
                    .push(contract_anchor.clone());
            }
        }
        for values in out
            .criteria_to_implementation_targets
            .values_mut()
            .chain(out.criteria_to_verification_targets.values_mut())
            .chain(out.verification_by_target.values_mut())
        {
            values.retain(|reference| current_target_refs.contains(reference));
        }
        out.verification_by_target
            .retain(|reference, _| current_target_refs.contains(reference));
        out.exposes_by_target
            .retain(|reference, _| current_target_refs.contains(reference));
        out.generated_from
            .retain(|reference, _| current_target_refs.contains(reference));
        out.generated_by_source
            .values_mut()
            .for_each(|values| values.retain(|reference| current_target_refs.contains(reference)));
        for values in out.artifact_owners.values_mut() {
            values.sort();
            values.dedup();
        }
        for values in out
            .criteria_to_implementation_targets
            .values_mut()
            .chain(out.criteria_to_verification_targets.values_mut())
            .chain(out.verification_by_target.values_mut())
            .chain(out.all_criteria_to_implementation_targets.values_mut())
            .chain(out.all_criteria_to_verification_targets.values_mut())
            .chain(out.all_verification_by_target.values_mut())
            .chain(out.generated_from.values_mut())
            .chain(out.generated_by_source.values_mut())
        {
            values.sort();
            values.dedup();
        }
        for values in out.contracts_by_target.values_mut() {
            values.sort();
            values.dedup();
        }
        for values in out.path_to_targets.values_mut() {
            values.sort();
            values.dedup();
        }
        Ok(out)
    }

    fn insert(
        &mut self,
        item: SpecId,
        kind: LocalAnchorKind,
        local_id: LocalId,
        value: AnchorValue,
    ) -> Result<SpecAnchor> {
        let anchor = SpecAnchor {
            item: item.clone(),
            kind,
            local_id,
        };
        if self.anchors.insert(anchor.clone(), value).is_some() {
            bail!("duplicate local anchor {anchor}");
        }
        self.item_anchors
            .entry(item)
            .or_default()
            .push(anchor.clone());
        Ok(anchor)
    }
    fn insert_binding(&mut self, item: &SpecId, binding: &ArtifactBinding) -> Result<()> {
        let anchor = self.insert(
            item.clone(),
            LocalAnchorKind::Binding,
            binding.id.clone(),
            AnchorValue::Binding(binding.clone()),
        )?;
        self.bindings.insert(anchor, binding.clone());
        Ok(())
    }
    pub fn target(&self, reference: &BoundTargetRef) -> Option<&ArtifactTarget> {
        self.bindings
            .get(&reference.binding)?
            .targets
            .iter()
            .find(|t| t.id == reference.target_id)
    }
    pub fn anchor(&self, anchor: &SpecAnchor) -> Option<&AnchorValue> {
        self.anchors.get(anchor)
    }
}

fn inventory_units_by_path(units: &[ArtifactUnit]) -> BTreeMap<&RepoPath, Vec<&ArtifactUnit>> {
    let mut by_path = BTreeMap::<_, Vec<_>>::new();
    for unit in units {
        by_path.entry(&unit.path).or_default().push(unit);
    }
    by_path
}

fn artifact_identities_for_target(
    units: Option<&Vec<&ArtifactUnit>>,
    target: &ArtifactTarget,
) -> Vec<String> {
    units
        .into_iter()
        .flatten()
        .filter(|unit| {
            if unit.adapter != target.adapter
                || unit.path != target.path
                || !matches!(
                    unit.reachability,
                    mitase_inventory::ArtifactReachability::Active
                )
            {
                return false;
            }
            artifact_unit_matches_selector(unit, &target.selector)
        })
        .map(|unit| unit.identity.clone())
        .collect()
}

fn artifact_unit_matches_selector(unit: &ArtifactUnit, selector: &Selector) -> bool {
    if matches!(selector, Selector::File) {
        return unit.kind == ArtifactUnitKind::File;
    }
    let Some(identity) = unit_semantic_identity(unit) else {
        return false;
    };
    match selector {
        Selector::File => unreachable!("file selectors return before semantic identity parsing"),
        Selector::Symbol { name } => {
            unit.kind == ArtifactUnitKind::Symbol
                && !identity.starts_with("test::")
                && symbol_identity_matches(identity, name)
        }
        Selector::Test { name } => {
            unit.kind == ArtifactUnitKind::Symbol
                && unit.exposure == mitase_inventory::ArtifactExposure::Test
                && structured_identity_matches(identity, "test::", name)
        }
        Selector::Operation { method, path } => {
            unit.kind == ArtifactUnitKind::Operation
                && operation_identity_matches(identity, method, path)
        }
        Selector::Heading { value } => {
            unit.kind == ArtifactUnitKind::Heading
                && identity.starts_with("heading::")
                && structured_identity_matches(identity, "heading::", value)
        }
        Selector::JsonPointer { value } => {
            unit.kind == ArtifactUnitKind::SchemaNode
                && identity.starts_with("pointer::")
                && structured_identity_matches(identity, "pointer::", value)
        }
        Selector::Marker { value } => {
            unit.kind == ArtifactUnitKind::Marker
                && identity.starts_with("marker::")
                && marker_identity_matches(identity, value)
        }
    }
}

fn unit_semantic_identity(unit: &ArtifactUnit) -> Option<&str> {
    let prefix = format!("{}:{}::", unit.adapter, unit.path.to_string_lossy());
    unit.identity.strip_prefix(&prefix)
}

/// A bare symbol selects an exact leaf name within the target file; a
/// qualified name selects the exact trailing semantic path. This is a
/// deliberate shorthand, not a substring search: path separators and the
/// optional inventory metadata suffix are parsed as identity boundaries.
fn symbol_identity_matches(identity: &str, name: &str) -> bool {
    let identity = identity.split_once('[').map_or(identity, |(base, _)| base);
    identity == name
        || identity.ends_with(&format!("::{name}"))
        || name.rsplit_once("::").is_some_and(|(container, leaf)| {
            identity.ends_with(&format!("::impl({container})::{leaf}"))
        })
}

fn operation_identity_matches(identity: &str, method: &str, path: &str) -> bool {
    let Some((actual_method, actual_path)) = identity.split_once(' ') else {
        return false;
    };
    actual_method.eq_ignore_ascii_case(method) && actual_path == path
}

fn structured_identity_matches(identity: &str, marker: &str, value: &str) -> bool {
    let Some(actual) = identity.strip_prefix(marker) else {
        return false;
    };
    let base = actual
        .rsplit_once('@')
        .filter(|(_, occurrence)| {
            !occurrence.is_empty() && occurrence.chars().all(|c| c.is_ascii_digit())
        })
        .map_or(actual, |(base, _)| base);
    base == value
}

fn marker_identity_matches(identity: &str, value: &str) -> bool {
    let Some(actual) = identity.strip_prefix("marker::") else {
        return false;
    };
    let actual = actual
        .rsplit_once('@')
        .map_or(actual, |(marker, occurrence)| {
            if occurrence
                .chars()
                .all(|character| character.is_ascii_digit())
            {
                marker
            } else {
                actual
            }
        });
    actual == value
}

fn scope_matches(scope: &OwnershipScope, unit: &ArtifactUnit) -> bool {
    if scope.adapter != unit.adapter
        || !matches!(
            unit.reachability,
            mitase_inventory::ArtifactReachability::Active
        )
    {
        return false;
    }
    match &scope.selector {
        OwnershipSelector::File => scope.path == unit.path && unit.kind == ArtifactUnitKind::File,
        OwnershipSelector::Module { name } => {
            scope.path == unit.path
                && (name == "*"
                    || unit.identity.contains(&format!("::{name}::"))
                    || unit.identity.ends_with(&format!("::{name}")))
        }
        OwnershipSelector::PathPrefix { value } => unit.path.as_path().starts_with(value.as_path()),
    }
}

fn unique_item(ids: &mut BTreeSet<SpecId>, id: &SpecId) -> Result<()> {
    if !ids.insert(id.clone()) {
        bail!("duplicate item id {id}");
    }
    Ok(())
}

fn find_root(start: &Path) -> Result<PathBuf> {
    let mut current = if start.is_file() {
        start.parent().unwrap_or(start).to_path_buf()
    } else {
        start.to_path_buf()
    };
    if current.is_relative() {
        current = std::env::current_dir()?.join(current);
    }
    loop {
        if current.join("mitase.yaml").is_file() {
            return Ok(current);
        }
        if !current.pop() {
            bail!("could not find mitase.yaml");
        }
    }
}
fn collect_yaml(root: &Path, relative: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let candidate = root.join(relative);
    let canonical_root = root.canonicalize()?;
    let canonical = candidate
        .canonicalize()
        .with_context(|| format!("spec root does not exist: {}", relative.display()))?;
    if !canonical.starts_with(&canonical_root) {
        bail!("spec root escapes workspace: {}", relative.display());
    }
    if canonical.is_file() {
        if matches!(
            canonical.extension().and_then(|v| v.to_str()),
            Some("yaml" | "yml")
        ) {
            out.push(canonical);
            return Ok(());
        }
        bail!("spec root is not a yaml file: {}", relative.display());
    }
    for entry in fs::read_dir(canonical)? {
        let path = entry?.path();
        if path.is_dir() {
            let relative = path
                .strip_prefix(&canonical_root)
                .context("spec path must stay relative to the workspace")?;
            collect_yaml(root, relative, out)?;
        } else if matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("yaml" | "yml")
        ) {
            out.push(path);
        }
    }
    Ok(())
}

impl WorkspaceMatcher {
    fn build(config: &ProjectConfig) -> Result<Self> {
        let excludes = compile_excludes(&config.workspace.excludes)?;
        Ok(Self {
            spec_roots: config.workspace.spec_roots.clone(),
            excludes,
        })
    }
    fn contains(&self, roots: &[RepoPath], path: &Path) -> bool {
        roots
            .iter()
            .any(|root| path == root.as_path() || path.starts_with(root.as_path()))
    }
    fn is_excluded(&self, path: &Path) -> bool {
        self.excludes.as_ref().is_some_and(|set| set.is_match(path))
    }
}

fn compile_excludes(patterns: &[mitase_project_model::RepoPathPattern]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(
            Glob::new(&pattern.0)
                .with_context(|| format!("invalid workspace exclude pattern {}", pattern.0))?,
        );
    }
    Ok(Some(builder.build()?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SelectorKind {
    File,
    Symbol,
    Test,
    Operation,
    Heading,
    JsonPointer,
    Marker,
}

impl SelectorKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Symbol => "symbol",
            Self::Test => "test",
            Self::Operation => "operation",
            Self::Heading => "heading",
            Self::JsonPointer => "json-pointer",
            Self::Marker => "marker",
        }
    }
}

pub fn selector_kind(selector: &Selector) -> SelectorKind {
    match selector {
        Selector::File => SelectorKind::File,
        Selector::Symbol { .. } => SelectorKind::Symbol,
        Selector::Test { .. } => SelectorKind::Test,
        Selector::Operation { .. } => SelectorKind::Operation,
        Selector::Heading { .. } => SelectorKind::Heading,
        Selector::JsonPointer { .. } => SelectorKind::JsonPointer,
        Selector::Marker { .. } => SelectorKind::Marker,
    }
}

const FILE_SELECTORS: &[SelectorKind] = &[SelectorKind::File];
const SYMBOL_SELECTORS: &[SelectorKind] = &[SelectorKind::File, SelectorKind::Symbol];
const TEST_SELECTORS: &[SelectorKind] =
    &[SelectorKind::File, SelectorKind::Symbol, SelectorKind::Test];
const MARKDOWN_SELECTORS: &[SelectorKind] = &[SelectorKind::File, SelectorKind::Heading];
const OPENAPI_SELECTORS: &[SelectorKind] = &[SelectorKind::File, SelectorKind::Operation];
const STRUCTURED_SELECTORS: &[SelectorKind] = &[SelectorKind::File, SelectorKind::JsonPointer];
const HTML_SELECTORS: &[SelectorKind] = &[SelectorKind::File, SelectorKind::Marker];

/// The authoritative adapter × exact-selector compatibility matrix.
pub fn supported_selector_kinds(adapter: &str) -> &'static [SelectorKind] {
    match adapter {
        "rust" | "typescript" | "javascript" => TEST_SELECTORS,
        "shell" | "python" | "go" => SYMBOL_SELECTORS,
        "markdown" => MARKDOWN_SELECTORS,
        "openapi" => OPENAPI_SELECTORS,
        "json" | "json-schema" => STRUCTURED_SELECTORS,
        "yaml" => FILE_SELECTORS,
        "html" => HTML_SELECTORS,
        "declared" => FILE_SELECTORS,
        _ => &[],
    }
}

pub fn selector_supports_adapter(adapter: &str, selector: &Selector) -> bool {
    supported_selector_kinds(adapter).contains(&selector_kind(selector))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionFailure {
    pub adapter: String,
    pub selector: SelectorKind,
    pub message: String,
    pub candidates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactResolution {
    Resolved(ResolvedTarget),
    Unresolved(ResolutionFailure),
    Ambiguous(ResolutionFailure),
    Unsupported(ResolutionFailure),
}

impl ArtifactResolution {
    pub fn resolved(&self) -> Option<&ResolvedTarget> {
        match self {
            Self::Resolved(target) => Some(target),
            Self::Unresolved(_) | Self::Ambiguous(_) | Self::Unsupported(_) => None,
        }
    }

    pub fn failure(&self) -> Option<&ResolutionFailure> {
        match self {
            Self::Resolved(_) => None,
            Self::Unresolved(failure) | Self::Ambiguous(failure) | Self::Unsupported(failure) => {
                Some(failure)
            }
        }
    }

    pub const fn status(&self) -> &'static str {
        match self {
            Self::Resolved(_) => "resolved",
            Self::Unresolved(_) => "unresolved",
            Self::Ambiguous(_) => "ambiguous",
            Self::Unsupported(_) => "unsupported",
        }
    }

    pub fn message(&self) -> Option<&str> {
        self.failure().map(|failure| failure.message.as_str())
    }

    /// Preserve the convenient assertion style used by callers while keeping
    /// semantic resolution states explicit in the return type.
    pub fn expect(self, message: &str) -> ResolvedTarget {
        match self {
            Self::Resolved(target) => target,
            other => panic!("{message}: {}", other.message().unwrap_or(other.status())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    /// Stable semantic identity. Source offsets below are derived metadata and
    /// must not be used as the target's persisted identity.
    pub identity: String,
    pub path: PathBuf,
    pub description: String,
    pub symbols: Vec<String>,
    pub content_hash: String,
    pub bytes: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub line_start: usize,
    pub line_end: usize,
    pub excerpt: String,
    pub excerpt_hash: String,
}
pub fn resolve_target(root: &Path, target: &ArtifactTarget) -> ArtifactResolution {
    resolve_target_with_adapters(root, target, std::slice::from_ref(&target.adapter))
}

pub fn resolve_target_in_workspace(
    workspace: &SpecWorkspace,
    target: &ArtifactTarget,
) -> ArtifactResolution {
    if supported_selector_kinds(&target.adapter).is_empty() {
        return ArtifactResolution::Unsupported(failure(
            target,
            format!("unknown adapter {}", target.adapter),
            vec![],
        ));
    }
    if !selector_supports_adapter(&target.adapter, &target.selector) {
        return ArtifactResolution::Unsupported(failure(
            target,
            format!(
                "adapter {} does not support {} selectors",
                target.adapter,
                selector_kind(&target.selector).as_str()
            ),
            vec![],
        ));
    }
    if !workspace
        .config
        .inventory
        .profiles
        .iter()
        .find(|profile| profile.id == workspace.config.inventory.active_profile)
        .is_some_and(|profile| profile.providers.contains_key(&target.adapter))
    {
        return ArtifactResolution::Unsupported(failure(
            target,
            format!("adapter {} is disabled", target.adapter),
            vec![],
        ));
    }
    let canonical_root = match workspace.root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure(
                target,
                format!("workspace root could not be canonicalized: {error}"),
                vec![],
            ));
        }
    };
    let path = workspace.root.join(target.path.as_path());
    let canonical_path = path
        .canonicalize()
        .with_context(|| format!("target path does not exist: {}", target.path.display()));
    let canonical_path = match canonical_path {
        Ok(path) => path,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure(target, error.to_string(), vec![]));
        }
    };
    if !canonical_path.starts_with(&canonical_root) {
        return ArtifactResolution::Unsupported(failure(
            target,
            "target path escapes workspace through a symlink".into(),
            vec![],
        ));
    }
    let profile = workspace
        .config
        .inventory
        .profiles
        .iter()
        .find(|profile| profile.id == workspace.config.inventory.active_profile)
        .expect("checked active inventory profile");
    let units = match InventoryRegistry::discover(
        &InventoryContext {
            workspace_root: workspace.root.clone(),
            profile: profile.id.clone(),
            settings: serde_yaml::Value::Null,
            excludes: workspace
                .config
                .workspace
                .excludes
                .iter()
                .map(|pattern| pattern.0.clone())
                .collect(),
            overlays: BTreeMap::new(),
        },
        profile,
    ) {
        Ok(units) => units,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure(
                target,
                format!("inventory could not resolve target: {error}"),
                vec![],
            ));
        }
    };
    resolve_target_against_inventory(workspace, target, &units)
}

/// Resolve an active semantic inventory unit to its exact source range. The
/// inventory may keep coarse spans (notably OpenAPI operations and JSON
/// pointer nodes), so callers receive the exact source range rather than a
/// coarse inventory span.
pub fn resolve_artifact_unit(workspace: &SpecWorkspace, unit: &ArtifactUnit) -> ArtifactResolution {
    if !matches!(
        unit.reachability,
        mitase_inventory::ArtifactReachability::Active
    ) {
        return ArtifactResolution::Unresolved(ResolutionFailure {
            adapter: unit.adapter.clone(),
            selector: artifact_unit_kind_selector(&unit.kind),
            message: format!("semantic artifact {} is not active", unit.identity),
            candidates: vec![],
        });
    }
    if unit.identity.contains("::test::") {
        return resolve_test_unit(workspace, unit);
    }
    if unit.kind == ArtifactUnitKind::Symbol
        && matches!(unit.adapter.as_str(), "python" | "go" | "shell")
    {
        return resolve_text_symbol_unit(workspace, unit);
    }
    let selector = match unit.kind {
        ArtifactUnitKind::Operation => {
            let operation = unit
                .identity
                .strip_prefix(&format!(
                    "{}:{}::",
                    unit.adapter,
                    unit.path.to_string_lossy()
                ))
                .ok_or_else(|| format!("operation identity is malformed: {}", unit.identity));
            let operation = match operation {
                Ok(operation) => operation,
                Err(message) => {
                    return ArtifactResolution::Unresolved(failure_for_unit(unit, message, vec![]));
                }
            };
            let (method, path) = match operation.split_once(' ') {
                Some(parts) => parts,
                None => {
                    return ArtifactResolution::Unresolved(failure_for_unit(
                        unit,
                        format!("operation identity is malformed: {}", unit.identity),
                        vec![],
                    ));
                }
            };
            Selector::Operation {
                method: method.into(),
                path: path.into(),
            }
        }
        ArtifactUnitKind::SchemaNode => {
            let pointer = unit
                .identity
                .strip_prefix(&format!(
                    "{}:{}::pointer::",
                    unit.adapter,
                    unit.path.to_string_lossy()
                ))
                .ok_or_else(|| format!("schema identity is malformed: {}", unit.identity));
            let pointer = match pointer {
                Ok(pointer) => pointer,
                Err(message) => {
                    return ArtifactResolution::Unresolved(failure_for_unit(unit, message, vec![]));
                }
            };
            Selector::JsonPointer {
                value: pointer.into(),
            }
        }
        _ => {
            // File, symbol, heading, and marker inventory spans are source-
            // derived already. Preserve those exact spans instead of
            // attempting to recover a declared target from a potentially
            // broader owner. Only structured units above need source-aware
            // range recovery because their inventory spans are intentionally
            // coarse.
            let bytes = match workspace.read_bytes(&workspace.root.join(unit.path.as_path())) {
                Ok(bytes) => bytes,
                Err(error) => {
                    return ArtifactResolution::Unresolved(failure_for_unit(
                        unit,
                        format!("read inventory target source: {error}"),
                        vec![],
                    ));
                }
            };
            let text = match std::str::from_utf8(&bytes) {
                Ok(text) => text,
                Err(error) => {
                    return ArtifactResolution::Unresolved(failure_for_unit(
                        unit,
                        format!("inventory target source is not UTF-8: {error}"),
                        vec![],
                    ));
                }
            };
            let start = unit.span.byte_start.min(bytes.len());
            let end = unit.span.byte_end.min(bytes.len()).max(start);
            let excerpt = match text.get(start..end) {
                Some(excerpt) => excerpt,
                None => {
                    return ArtifactResolution::Unresolved(failure_for_unit(
                        unit,
                        format!(
                            "inventory span is not on UTF-8 boundaries: {}",
                            unit.identity
                        ),
                        vec![],
                    ));
                }
            };
            return ArtifactResolution::Resolved(ResolvedTarget {
                identity: unit.identity.clone(),
                path: unit.path.as_path().to_path_buf(),
                description: format!("semantic artifact {}", unit.identity),
                symbols: if matches!(unit.kind, ArtifactUnitKind::File) {
                    vec![]
                } else {
                    vec![
                        unit.identity
                            .rsplit("::")
                            .next()
                            .unwrap_or(&unit.identity)
                            .into(),
                    ]
                },
                content_hash: hash_bytes(&bytes),
                bytes: bytes.len(),
                byte_start: start,
                byte_end: end,
                line_start: unit.span.line_start,
                line_end: unit.span.line_end,
                excerpt: excerpt.into(),
                excerpt_hash: hash_bytes(excerpt.as_bytes()),
            });
        }
    };
    let target = ArtifactTarget {
        id: LocalId::from("semantic-unit"),
        adapter: unit.adapter.clone(),
        path: unit.path.clone(),
        selector,
        lifecycle: mitase_spec_model::ArtifactTargetLifecycle::Present,
        claims: vec![],
    };
    let content = match workspace.read_bytes(&workspace.root.join(unit.path.as_path())) {
        Ok(content) => content,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure_for_unit(
                unit,
                format!("read inventory target source: {error}"),
                vec![],
            ));
        }
    };
    match resolve_target_from_content(&target, content) {
        Ok(mut resolved) => {
            resolved.identity = unit.identity.clone();
            ArtifactResolution::Resolved(resolved)
        }
        Err(error) => {
            ArtifactResolution::Unresolved(failure_for_unit(unit, error.to_string(), vec![]))
        }
    }
}

fn resolve_test_unit(workspace: &SpecWorkspace, unit: &ArtifactUnit) -> ArtifactResolution {
    resolve_test_unit_with(workspace, unit, None)
}

fn resolve_test_unit_with(
    workspace: &SpecWorkspace,
    unit: &ArtifactUnit,
    parsed: Option<(&[u8], &[TestResolution])>,
) -> ArtifactResolution {
    let raw_name =
        match unit_semantic_identity(unit).and_then(|identity| identity.strip_prefix("test::")) {
            Some(name) if !name.is_empty() => name,
            _ => {
                return ArtifactResolution::Unresolved(failure_for_unit(
                    unit,
                    format!("test identity is malformed: {}", unit.identity),
                    vec![],
                ));
            }
        };
    let content = match parsed
        .map(|(content, _)| Ok(content.to_vec()))
        .unwrap_or_else(|| workspace.read_bytes(&workspace.root.join(unit.path.as_path())))
    {
        Ok(content) => content,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure_for_unit(
                unit,
                format!("read inventory target source: {error}"),
                vec![],
            ));
        }
    };
    let name = raw_name
        .rsplit_once('@')
        .filter(|(_, occurrence)| {
            !occurrence.is_empty() && occurrence.chars().all(|c| c.is_ascii_digit())
        })
        .map_or(raw_name, |(base, _)| base);
    let target = ArtifactTarget {
        id: LocalId::from("semantic-test"),
        adapter: unit.adapter.clone(),
        path: unit.path.clone(),
        selector: Selector::Test {
            name: name.to_owned(),
        },
        lifecycle: mitase_spec_model::ArtifactTargetLifecycle::Present,
        claims: vec![],
    };
    match resolve_target_from_content_with_tests(&target, content, parsed.map(|(_, tests)| tests)) {
        Ok(mut resolved) => {
            resolved.identity = unit.identity.clone();
            ArtifactResolution::Resolved(resolved)
        }
        Err(error) => classify_content_error(&target, error),
    }
}

fn resolve_text_symbol_unit(workspace: &SpecWorkspace, unit: &ArtifactUnit) -> ArtifactResolution {
    let name = match unit_semantic_identity(unit) {
        Some(name) if !name.is_empty() => name,
        _ => {
            return ArtifactResolution::Unresolved(failure_for_unit(
                unit,
                format!("symbol identity is malformed: {}", unit.identity),
                vec![],
            ));
        }
    };
    let content = match workspace.read_bytes(&workspace.root.join(unit.path.as_path())) {
        Ok(content) => content,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure_for_unit(
                unit,
                format!("read inventory target source: {error}"),
                vec![],
            ));
        }
    };
    let target = ArtifactTarget {
        id: LocalId::from("semantic-unit"),
        adapter: unit.adapter.clone(),
        path: unit.path.clone(),
        selector: Selector::Symbol {
            name: name.to_owned(),
        },
        lifecycle: mitase_spec_model::ArtifactTargetLifecycle::Present,
        claims: vec![],
    };
    match resolve_target_from_content(&target, content) {
        Ok(mut resolved) => {
            resolved.identity = unit.identity.clone();
            ArtifactResolution::Resolved(resolved)
        }
        Err(error) => classify_content_error(&target, error),
    }
}

/// Resolve a target against a previously discovered inventory. Validation and
/// indexing use this entrypoint so every consumer observes the same match set.
pub fn resolve_target_against_inventory(
    workspace: &SpecWorkspace,
    target: &ArtifactTarget,
    units: &[ArtifactUnit],
) -> ArtifactResolution {
    match matching_inventory_unit(workspace, target, units.iter()) {
        Ok(unit) => resolve_artifact_unit(workspace, unit),
        Err(resolution) => *resolution,
    }
}

/// Resolve a batch in input order, parsing each valid native test source once.
/// Parsed sources live only for the duration of their file's group. The mapper
/// can discard successful payloads immediately when only failures are needed.
pub fn map_target_resolutions<T>(
    workspace: &SpecWorkspace,
    targets: &[&ArtifactTarget],
    units: &[ArtifactUnit],
    mut map: impl FnMut(ArtifactResolution) -> T,
) -> Vec<T> {
    let mut results = (0..targets.len()).map(|_| None).collect::<Vec<_>>();
    let units_by_path = inventory_units_by_path(units);
    let mut test_groups = BTreeMap::<_, Vec<_>>::new();
    for (position, target) in targets.iter().enumerate() {
        match matching_inventory_unit(
            workspace,
            target,
            units_by_path
                .get(&target.path)
                .into_iter()
                .flatten()
                .copied(),
        ) {
            Ok(unit) if unit.identity.contains("::test::") => {
                test_groups
                    .entry((&unit.adapter, &unit.path))
                    .or_default()
                    .push((position, unit));
            }
            Ok(unit) => results[position] = Some(map(resolve_artifact_unit(workspace, unit))),
            Err(resolution) => results[position] = Some(map(*resolution)),
        }
    }
    for ((adapter, path), group) in test_groups {
        let parsed = workspace
            .read_bytes(&workspace.root.join(path.as_path()))
            .and_then(|content| {
                let tests =
                    discover_tests_in_path(adapter, path, &String::from_utf8_lossy(&content))?;
                Ok((content, tests))
            });
        for (position, unit) in group {
            // On a read or parse failure, retain the single-target error path
            // so error classification and messages stay identical.
            results[position] = Some(map(resolve_test_unit_with(
                workspace,
                unit,
                parsed
                    .as_ref()
                    .ok()
                    .map(|(content, tests)| (content.as_slice(), tests.as_slice())),
            )));
        }
    }
    results
        .into_iter()
        .map(|result| result.expect("every target was resolved"))
        .collect()
}

fn matching_inventory_unit<'a>(
    workspace: &SpecWorkspace,
    target: &ArtifactTarget,
    units: impl Iterator<Item = &'a ArtifactUnit>,
) -> std::result::Result<&'a ArtifactUnit, Box<ArtifactResolution>> {
    if !selector_supports_adapter(&target.adapter, &target.selector) {
        return Err(Box::new(ArtifactResolution::Unsupported(failure(
            target,
            format!(
                "adapter {} does not support {} selectors",
                target.adapter,
                selector_kind(&target.selector).as_str()
            ),
            vec![],
        ))));
    }
    if !workspace
        .config
        .inventory
        .profiles
        .iter()
        .find(|profile| profile.id == workspace.config.inventory.active_profile)
        .is_some_and(|profile| profile.providers.contains_key(&target.adapter))
    {
        return Err(Box::new(ArtifactResolution::Unsupported(failure(
            target,
            format!("adapter {} is disabled", target.adapter),
            vec![],
        ))));
    }
    let matches = units
        .filter(|unit| {
            unit.adapter == target.adapter
                && unit.path == target.path
                && matches!(
                    unit.reachability,
                    mitase_inventory::ArtifactReachability::Active
                )
                && artifact_unit_matches_selector(unit, &target.selector)
        })
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [] => Err(Box::new(ArtifactResolution::Unresolved(failure(
            target,
            unresolved_message(target),
            vec![],
        )))),
        [unit] => Ok(unit),
        _ => Err(Box::new(ArtifactResolution::Ambiguous(failure(
            target,
            ambiguous_message(target, matches.len()),
            matches.iter().map(|unit| unit.identity.clone()).collect(),
        )))),
    }
}

pub fn resolve_target_with_adapters(
    root: &Path,
    target: &ArtifactTarget,
    enabled: &[String],
) -> ArtifactResolution {
    if supported_selector_kinds(&target.adapter).is_empty() {
        return ArtifactResolution::Unsupported(failure(
            target,
            format!("unknown adapter {}", target.adapter),
            vec![],
        ));
    }
    if !selector_supports_adapter(&target.adapter, &target.selector) {
        return ArtifactResolution::Unsupported(failure(
            target,
            format!(
                "adapter {} does not support {} selectors",
                target.adapter,
                selector_kind(&target.selector).as_str()
            ),
            vec![],
        ));
    }
    if !enabled.contains(&target.adapter) {
        return ArtifactResolution::Unsupported(failure(
            target,
            format!("adapter {} is disabled", target.adapter),
            vec![],
        ));
    }
    let canonical_root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure(
                target,
                format!("workspace root could not be canonicalized: {error}"),
                vec![],
            ));
        }
    };
    let path = root.join(target.path.as_path());
    let canonical_path = path
        .canonicalize()
        .with_context(|| format!("target path does not exist: {}", target.path.display()));
    let canonical_path = match canonical_path {
        Ok(path) => path,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure(target, error.to_string(), vec![]));
        }
    };
    if !canonical_path.starts_with(&canonical_root) {
        return ArtifactResolution::Unsupported(failure(
            target,
            "target path escapes workspace through a symlink".into(),
            vec![],
        ));
    }
    let content = match fs::read(&canonical_path) {
        Ok(content) => content,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure(
                target,
                format!("read target: {error}"),
                vec![],
            ));
        }
    };
    match resolve_target_from_content(target, content) {
        Ok(resolved) => ArtifactResolution::Resolved(resolved),
        Err(error) => classify_content_error(target, error),
    }
}

fn resolve_target_from_content(
    target: &ArtifactTarget,
    content: Vec<u8>,
) -> Result<ResolvedTarget> {
    resolve_target_from_content_with_tests(target, content, None)
}

fn resolve_target_from_content_with_tests(
    target: &ArtifactTarget,
    content: Vec<u8>,
    tests: Option<&[TestResolution]>,
) -> Result<ResolvedTarget> {
    let text = String::from_utf8_lossy(&content);
    let (description, symbols, byte_start, byte_end, line_start, line_end, excerpt, excerpt_hash) =
        match &target.selector {
            Selector::File => {
                let excerpt = text.to_string();
                (
                    "file".into(),
                    vec![],
                    0,
                    content.len(),
                    1,
                    text.lines().count().max(1),
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
            Selector::Symbol { name } => {
                if name.trim().is_empty() {
                    bail!("symbol selector must not be empty");
                }
                let resolved = resolve_symbol(&target.adapter, &text, name)?;
                let start = resolved.byte_start;
                let end = resolved.byte_end;
                let excerpt = text[start..end].to_string();
                (
                    format!("symbol {name}"),
                    vec![name.clone()],
                    start,
                    end,
                    resolved.line_start,
                    resolved.line_end,
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
            Selector::Test { name } => {
                let resolved = match tests {
                    Some(tests) => resolve_test_from_tests(tests, name)?,
                    None => resolve_test_in_path(&target.adapter, &target.path, &text, name)?,
                };
                let start = resolved.byte_start;
                let end = resolved.byte_end;
                let excerpt = text[start..end].to_string();
                (
                    format!("test {name}"),
                    vec![name.clone()],
                    start,
                    end,
                    resolved.line_start,
                    resolved.line_end,
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
            Selector::Operation { method, path } => {
                if method.trim().is_empty() || path.trim().is_empty() {
                    bail!("operation selector must not be empty");
                }
                let (byte_start, byte_end, line_start, line_end, excerpt) =
                    if is_json_document(&text) {
                        let json: serde_json::Value = serde_json::from_slice(&content)?;
                        let method = method.to_ascii_lowercase();
                        let exists = json
                            .get("paths")
                            .and_then(|value| value.get(path))
                            .and_then(|value| value.get(&method))
                            .is_some();
                        if !exists {
                            bail!("operation {method} {path} not found");
                        }
                        let pointer = format!(
                            "/paths/{}/{}",
                            path.replace('~', "~0").replace('/', "~1"),
                            method
                        );
                        json_pointer_span(&text, &pointer)?
                    } else {
                        let yaml: serde_yaml::Value = serde_yaml::from_slice(&content)?;
                        let exists = yaml
                            .get("paths")
                            .and_then(|value| value.get(path))
                            .and_then(|value| value.get(method.to_ascii_lowercase()))
                            .is_some();
                        if !exists {
                            bail!("operation {method} {path} not found");
                        }
                        openapi_operation_span(&text, method, path).ok_or_else(|| {
                            anyhow::anyhow!(
                                "operation {method} {path} has no unambiguous source span"
                            )
                        })?
                    };
                (
                    format!("operation {} {path}", method.to_ascii_uppercase()),
                    vec![],
                    byte_start,
                    byte_end,
                    line_start,
                    line_end,
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
            Selector::Heading { value } => {
                if value.trim().is_empty() {
                    bail!("heading selector must not be empty");
                }
                let heading_matches = text
                    .lines()
                    .filter(|line| {
                        let trimmed = line.trim_start();
                        trimmed.starts_with('#') && trimmed.trim_start_matches('#').trim() == value
                    })
                    .count();
                if heading_matches == 0 {
                    bail!("heading {value} not found");
                }
                if heading_matches > 1 {
                    bail!("heading {value} is ambiguous");
                }
                let (byte_start, byte_end, line_start, line_end, excerpt) =
                    extract_heading_block(&text, value).unwrap_or_else(|| {
                        let excerpt = text.to_string();
                        (0, content.len(), 1, text.lines().count(), excerpt)
                    });
                (
                    format!("heading {value}"),
                    vec![],
                    byte_start,
                    byte_end,
                    line_start,
                    line_end,
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
            Selector::JsonPointer { value } => {
                if value.trim().is_empty() {
                    bail!("json pointer selector must not be empty");
                }
                if target.adapter != "json" && target.adapter != "json-schema" {
                    bail!("pointer {value} requires a source-location-aware JSON document");
                }
                let (byte_start, byte_end, line_start, line_end, excerpt) =
                    json_pointer_span(&text, value)?;
                (
                    format!("json pointer {value}"),
                    vec![],
                    byte_start,
                    byte_end,
                    line_start,
                    line_end,
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
            Selector::Marker { value } => {
                if value.trim().is_empty() {
                    bail!("marker selector must not be empty");
                }
                let matches = html_marker_matches(&text, value);
                if matches.is_empty() {
                    bail!("marker {value} not found");
                }
                if matches.len() > 1 {
                    bail!("marker {value} is ambiguous");
                }
                let (byte_start, byte_end, _marker_index) = matches[0];
                let line_start = text[..byte_start]
                    .bytes()
                    .filter(|byte| *byte == b'\n')
                    .count()
                    + 1;
                let line_end = text[..byte_end]
                    .bytes()
                    .filter(|byte| *byte == b'\n')
                    .count()
                    + 1;
                let excerpt = text[byte_start..byte_end].to_owned();
                (
                    format!("marker {value}"),
                    vec![],
                    byte_start,
                    byte_end,
                    line_start,
                    line_end,
                    excerpt.clone(),
                    hash_bytes(excerpt.as_bytes()),
                )
            }
        };
    let mut hash = Sha256::new();
    hash.update(&content);
    Ok(ResolvedTarget {
        identity: target_identity(target, &text, byte_start),
        path: target.path.as_path().to_path_buf(),
        description,
        symbols,
        content_hash: format_sha256(hash.finalize()),
        bytes: content.len(),
        byte_start,
        byte_end,
        line_start,
        line_end,
        excerpt,
        excerpt_hash,
    })
}

fn failure(target: &ArtifactTarget, message: String, candidates: Vec<String>) -> ResolutionFailure {
    ResolutionFailure {
        adapter: target.adapter.clone(),
        selector: selector_kind(&target.selector),
        message,
        candidates,
    }
}

fn failure_for_unit(
    unit: &ArtifactUnit,
    message: String,
    candidates: Vec<String>,
) -> ResolutionFailure {
    ResolutionFailure {
        adapter: unit.adapter.clone(),
        selector: if unit.identity.contains("::test::") {
            SelectorKind::Test
        } else {
            artifact_unit_kind_selector(&unit.kind)
        },
        message,
        candidates,
    }
}

fn artifact_unit_kind_selector(kind: &ArtifactUnitKind) -> SelectorKind {
    match kind {
        ArtifactUnitKind::File | ArtifactUnitKind::Generated => SelectorKind::File,
        ArtifactUnitKind::Symbol => SelectorKind::Symbol,
        ArtifactUnitKind::Marker => SelectorKind::Marker,
        ArtifactUnitKind::Operation => SelectorKind::Operation,
        ArtifactUnitKind::Heading => SelectorKind::Heading,
        ArtifactUnitKind::SchemaNode => SelectorKind::JsonPointer,
    }
}

fn unresolved_message(target: &ArtifactTarget) -> String {
    match &target.selector {
        Selector::Symbol { name } => format!("symbol {name} not found"),
        Selector::Test { name } => format!("test {name} not found"),
        Selector::Operation { method, path } => {
            format!("operation {} {path} not found", method.to_ascii_uppercase())
        }
        Selector::Heading { value } => format!("heading {value} not found"),
        Selector::JsonPointer { value } => format!("pointer {value} not found"),
        Selector::Marker { value } => format!("marker {value} not found"),
        Selector::File => format!("file {} not found", target.path.display()),
    }
}

fn ambiguous_message(target: &ArtifactTarget, matches: usize) -> String {
    let subject = match &target.selector {
        Selector::Symbol { name } => format!("symbol {name}"),
        Selector::Test { name } => format!("test {name}"),
        Selector::Operation { method, path } => {
            format!("operation {} {path}", method.to_ascii_uppercase())
        }
        Selector::Heading { value } => format!("heading {value}"),
        Selector::JsonPointer { value } => format!("pointer {value}"),
        Selector::Marker { value } => format!("marker {value}"),
        Selector::File => format!("file {}", target.path.display()),
    };
    format!("{subject} is ambiguous ({matches} active matches)")
}

fn classify_content_error(target: &ArtifactTarget, error: anyhow::Error) -> ArtifactResolution {
    let message = error.to_string();
    if message.to_ascii_lowercase().contains("ambiguous") {
        ArtifactResolution::Ambiguous(failure(target, message, vec![]))
    } else {
        ArtifactResolution::Unresolved(failure(target, message, vec![]))
    }
}

fn target_identity(target: &ArtifactTarget, text: &str, byte_start: usize) -> String {
    let path = target.path.to_string_lossy();
    match &target.selector {
        Selector::File => format!("{}:{path}", target.adapter),
        Selector::Symbol { name } => format!("{}:{path}::{name}", target.adapter),
        Selector::Test { name } => format!("{}:{path}::test::{name}", target.adapter),
        Selector::Operation {
            method,
            path: route,
        } => format!(
            "{}:{path}::{} {route}",
            target.adapter,
            method.to_ascii_uppercase()
        ),
        Selector::Heading { value } => format!("{}:{path}::heading::{value}", target.adapter),
        Selector::JsonPointer { value } => format!("{}:{path}::pointer::{value}", target.adapter),
        Selector::Marker { value } => {
            let occurrence = html_marker_matches(text, value)
                .into_iter()
                .find(|(start, _, _)| *start == byte_start)
                .map(|(_, _, occurrence)| occurrence)
                .unwrap_or(0);
            format!("{}:{path}::marker::{value}@{occurrence}", target.adapter)
        }
    }
}

fn html_marker_matches(text: &str, value: &str) -> Vec<(usize, usize, usize)> {
    let mut occurrences = BTreeMap::<String, usize>::new();
    let mut matches = Vec::new();
    for (start, _) in text.match_indices("data-") {
        if !is_html_attribute_start(text, start) {
            continue;
        }
        let name_end = source_attribute_name_end(text, start);
        let equals_start = name_end
            + text[name_end..]
                .find(|character: char| !character.is_ascii_whitespace())
                .unwrap_or(0);
        if text.as_bytes().get(equals_start) != Some(&b'=') {
            continue;
        }
        let value_start = equals_start
            + 1
            + text[equals_start + 1..]
                .find(|character: char| !character.is_ascii_whitespace())
                .unwrap_or(0);
        let Some(quote @ (b'"' | b'\'')) = text.as_bytes().get(value_start).copied() else {
            continue;
        };
        let content_start = value_start + 1;
        let Some(content_end_offset) = text.as_bytes()[content_start..]
            .iter()
            .position(|byte| *byte == quote)
        else {
            continue;
        };
        let end = content_start + content_end_offset + 1;
        let marker = &text[start..end];
        let occurrence = occurrences.entry(marker.to_owned()).or_insert(0);
        if marker == value {
            matches.push((start, end, *occurrence));
        }
        *occurrence += 1;
    }
    matches
}

fn is_html_attribute_start(text: &str, start: usize) -> bool {
    let Some(tag_start) = text[..start].rfind('<') else {
        return false;
    };
    if matches!(text.as_bytes().get(tag_start + 1), Some(b'/' | b'!' | b'?'))
        || text[tag_start..start].contains('>')
    {
        return false;
    }
    text[..start]
        .chars()
        .next_back()
        .is_some_and(char::is_whitespace)
}

fn source_attribute_name_end(text: &str, start: usize) -> usize {
    text[start..]
        .find(|character: char| {
            character.is_ascii_whitespace() || matches!(character, '=' | '>' | '/')
        })
        .map(|offset| start + offset)
        .unwrap_or(text.len())
}

fn is_json_document(text: &str) -> bool {
    matches!(text.trim_start().as_bytes().first(), Some(b'{' | b'['))
}

pub fn selector_supports_editable(selector: &Selector) -> bool {
    matches!(
        selector,
        Selector::File
            | Selector::Symbol { .. }
            | Selector::Operation { .. }
            | Selector::Heading { .. }
            | Selector::JsonPointer { .. }
            | Selector::Marker { .. }
    )
}

/// Return an exact source span for a JSON Pointer without serializing the
/// document again. `serde_json::Value` deliberately does not retain locations,
/// so this small CST walk keeps the original byte ranges while using
/// `serde_json` to validate string decoding.
fn json_pointer_span(text: &str, pointer: &str) -> Result<(usize, usize, usize, usize, String)> {
    if !pointer.starts_with('/') {
        bail!("json pointer must start with '/'");
    }
    serde_json::from_str::<serde_json::Value>(text).context("parse JSON document")?;
    let mut parser = JsonSpanParser {
        source: text,
        offset: 0,
        pointer,
        span: None,
    };
    parser.parse_value("")?;
    let Some((start, end)) = parser.span else {
        bail!("pointer {pointer} not found");
    };
    exact_span(text, start, end)
}

struct JsonSpanParser<'a> {
    source: &'a str,
    offset: usize,
    pointer: &'a str,
    span: Option<(usize, usize)>,
}

impl JsonSpanParser<'_> {
    fn skip_whitespace(&mut self) {
        while self
            .source
            .as_bytes()
            .get(self.offset)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.offset += 1;
        }
    }

    fn parse_value(&mut self, pointer: &str) -> Result<()> {
        self.skip_whitespace();
        let start = self.offset;
        if pointer != self.pointer
            && !self
                .pointer
                .strip_prefix(pointer)
                .is_some_and(|suffix| suffix.starts_with('/'))
        {
            // The complete document was validated above. Skip branches outside
            // the requested path without constructing pointers or span entries.
            let mut stream = serde_json::Deserializer::from_str(&self.source[self.offset..])
                .into_iter::<serde::de::IgnoredAny>();
            stream.next().context("unexpected end of JSON")??;
            self.offset += stream.byte_offset();
            return Ok(());
        }
        match self.source.as_bytes().get(self.offset) {
            Some(b'{') => {
                self.offset += 1;
                self.skip_whitespace();
                while self.source.as_bytes().get(self.offset) != Some(&b'}') {
                    let (key_start, key_end) = self.parse_string()?;
                    let key: String = serde_json::from_str(&self.source[key_start..key_end])?;
                    self.skip_whitespace();
                    if self.source.as_bytes().get(self.offset) != Some(&b':') {
                        bail!("invalid JSON object separator");
                    }
                    self.offset += 1;
                    let child = format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"));
                    self.parse_value(&child)?;
                    self.skip_whitespace();
                    match self.source.as_bytes().get(self.offset) {
                        Some(b',') => {
                            self.offset += 1;
                            self.skip_whitespace();
                        }
                        Some(b'}') => {}
                        _ => bail!("invalid JSON object"),
                    }
                }
                self.offset += 1;
            }
            Some(b'[') => {
                self.offset += 1;
                self.skip_whitespace();
                let mut index = 0usize;
                while self.source.as_bytes().get(self.offset) != Some(&b']') {
                    self.parse_value(&format!("{pointer}/{index}"))?;
                    index += 1;
                    self.skip_whitespace();
                    match self.source.as_bytes().get(self.offset) {
                        Some(b',') => {
                            self.offset += 1;
                            self.skip_whitespace();
                        }
                        Some(b']') => {}
                        _ => bail!("invalid JSON array"),
                    }
                }
                self.offset += 1;
            }
            Some(b'"') => {
                self.parse_string()?;
            }
            Some(_) => {
                while self.source.as_bytes().get(self.offset).is_some_and(|byte| {
                    !byte.is_ascii_whitespace() && !matches!(byte, b',' | b']' | b'}')
                }) {
                    self.offset += 1;
                }
            }
            None => bail!("unexpected end of JSON"),
        }
        if pointer == self.pointer {
            self.span = Some((start, self.offset));
        }
        Ok(())
    }

    fn parse_string(&mut self) -> Result<(usize, usize)> {
        let start = self.offset;
        if self.source.as_bytes().get(self.offset) != Some(&b'"') {
            bail!("expected JSON string");
        }
        self.offset += 1;
        while let Some(byte) = self.source.as_bytes().get(self.offset) {
            match byte {
                b'\\' => self.offset += 2,
                b'"' => {
                    self.offset += 1;
                    return Ok((start, self.offset));
                }
                _ => self.offset += 1,
            }
        }
        bail!("unterminated JSON string")
    }
}

fn openapi_operation_span(
    text: &str,
    method: &str,
    path: &str,
) -> Option<(usize, usize, usize, usize, String)> {
    let lines = text
        .split_inclusive('\n')
        .scan(0usize, |offset, line| {
            let start = *offset;
            *offset += line.len();
            // Git checkouts on Windows may present this YAML with CRLF line
            // endings. Keep the key parser independent of the line ending so
            // the same OpenAPI selector resolves on every runner.
            Some((start, line.trim_end_matches(['\r', '\n'])))
        })
        .collect::<Vec<_>>();
    let paths_index = lines
        .iter()
        .position(|(_, line)| yaml_key(line) == Some("paths"))?;
    let paths_indent = indentation(lines[paths_index].1)?;
    let path_index = lines
        .iter()
        .enumerate()
        .skip(paths_index + 1)
        .take_while(|(_, (_, line))| {
            line.trim().is_empty() || indentation(line).is_some_and(|indent| indent > paths_indent)
        })
        .find_map(|(index, (_, line))| {
            (indentation(line).is_some_and(|indent| indent > paths_indent)
                && yaml_key(line) == Some(path))
            .then_some(index)
        })?;
    let path_indent = indentation(lines[path_index].1)?;
    let method = method.to_ascii_lowercase();
    let method_index = lines
        .iter()
        .enumerate()
        .skip(path_index + 1)
        .take_while(|(_, (_, line))| {
            line.trim().is_empty() || indentation(line).is_some_and(|indent| indent > path_indent)
        })
        .find_map(|(index, (_, line))| {
            (indentation(line).is_some_and(|indent| indent > path_indent)
                && yaml_key(line) == Some(method.as_str()))
            .then_some(index)
        })?;
    let method_indent = indentation(lines[method_index].1)?;
    let end_index = lines
        .iter()
        .enumerate()
        .skip(method_index + 1)
        .find_map(|(index, (_, line))| {
            (!line.trim().is_empty()
                && indentation(line).is_some_and(|indent| indent <= method_indent))
            .then_some(index)
        })
        .unwrap_or(lines.len());
    exact_span(
        text,
        lines[method_index].0,
        lines.get(end_index).map_or(text.len(), |line| line.0),
    )
    .ok()
}

fn indentation(line: &str) -> Option<usize> {
    (!line.starts_with('\t')).then_some(line.len() - line.trim_start_matches(' ').len())
}

fn yaml_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let key = trimmed
        .strip_suffix(':')
        .or_else(|| trimmed.split_once(": #").map(|(key, _)| key))?;
    Some(key.trim_matches('"').trim_matches('\''))
}

fn exact_span(
    text: &str,
    start: usize,
    end: usize,
) -> Result<(usize, usize, usize, usize, String)> {
    let excerpt = text
        .get(start..end)
        .context("source span is not on UTF-8 boundaries")?
        .to_owned();
    let line_start = text[..start].bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_end = line_start + excerpt.bytes().filter(|byte| *byte == b'\n').count();
    Ok((start, end, line_start, line_end.max(line_start), excerpt))
}

fn hash_bytes(value: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(value);
    format_sha256(hash.finalize())
}

fn extract_heading_block(
    text: &str,
    heading: &str,
) -> Option<(usize, usize, usize, usize, String)> {
    let mut start = None;
    let mut end = None;
    let mut byte = 0usize;
    let mut level = 0usize;
    for (index, line) in text.lines().enumerate() {
        let line_no = index + 1;
        let trimmed = line.trim_start();
        if start.is_none()
            && trimmed.starts_with('#')
            && trimmed.trim_start_matches('#').trim() == heading
        {
            level = trimmed.chars().take_while(|c| *c == '#').count();
            start = Some((byte, line_no));
        } else if start.is_some() {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                let next_level = trimmed.chars().take_while(|c| *c == '#').count();
                if next_level <= level {
                    end = Some((byte, line_no.saturating_sub(1)));
                    break;
                }
            }
        }
        byte += line.len() + 1;
    }
    let (start_byte, start_line) = start?;
    let (end_byte, end_line) = end.unwrap_or((text.len(), text.lines().count()));
    Some((
        start_byte,
        end_byte.max(start_byte),
        start_line,
        end_line.max(start_line),
        text[start_byte..end_byte.max(start_byte)].to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn write_workspace(root: &Path) {
        fs::create_dir_all(root.join("src")).expect("src dir");
        fs::write(
            root.join("src/doc.md"),
            concat!(
                "# Shared\n",
                "marker: ::dup::\n",
                "## Shared\n",
                "marker: ::dup::\n",
            ),
        )
        .expect("doc");
    }

    fn target(adapter: &str, path: &str, selector: Selector) -> mitase_spec_model::ArtifactTarget {
        mitase_spec_model::ArtifactTarget {
            id: "doc".into(),
            adapter: adapter.into(),
            path: RepoPath::new(path).expect("path"),
            selector,
            lifecycle: mitase_spec_model::ArtifactTargetLifecycle::Present,
            claims: vec![],
        }
    }

    #[test]
    fn heading_selectors_reject_ambiguity() {
        let tempdir = tempdir().expect("tempdir");
        write_workspace(tempdir.path());
        let result = resolve_target_with_adapters(
            tempdir.path(),
            &target(
                "markdown",
                "src/doc.md",
                Selector::Heading {
                    value: "Shared".into(),
                },
            ),
            &["markdown".into()],
        );
        assert!(matches!(result, ArtifactResolution::Ambiguous(_)));
        assert!(
            result
                .message()
                .is_some_and(|message| message.contains("heading Shared is ambiguous"))
        );
    }

    #[test]
    fn marker_selectors_reject_ambiguity() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("src")).expect("src dir");
        fs::write(
            tempdir.path().join("src/doc.html"),
            r#"<main data-page="one"></main><aside data-page="one"></aside>"#,
        )
        .expect("html");
        let result = resolve_target_with_adapters(
            tempdir.path(),
            &target(
                "html",
                "src/doc.html",
                Selector::Marker {
                    value: "data-page=\"one\"".into(),
                },
            ),
            &["html".into()],
        );
        assert!(matches!(result, ArtifactResolution::Ambiguous(_)));
        assert!(
            result
                .message()
                .is_some_and(|message| message.contains("marker data-page=\"one\" is ambiguous"))
        );
    }

    #[test]
    fn json_pointer_and_openapi_operation_spans_are_exact() {
        let json =
            "{\n  \"editable\": { \"name\": \"one\" },\n  \"readonly\": { \"name\": \"two\" }\n}\n";
        let (start, end, _, _, excerpt) = json_pointer_span(json, "/editable").unwrap();
        assert_eq!(excerpt, "{ \"name\": \"one\" }");
        assert!(json[start..end].contains("one"));
        assert!(!json[start..end].contains("two"));

        let openapi = concat!(
            "paths:\n",
            "  /items:\n",
            "    get:\n",
            "      responses: {}\n",
            "    post:\n",
            "      responses: {}\n",
        );
        let (_, _, _, _, excerpt) = openapi_operation_span(openapi, "get", "/items").unwrap();
        assert!(excerpt.contains("get:"));
        assert!(!excerpt.contains("post:"));
    }

    #[test]
    fn openapi_operation_span_accepts_crlf_line_endings() {
        let openapi = "paths:\r\n  /sessions:\r\n    post:\r\n      responses: {}\r\n";
        let (_, _, _, _, excerpt) = openapi_operation_span(openapi, "post", "/sessions").unwrap();
        assert!(excerpt.contains("post:"));
    }

    #[test]
    fn json_openapi_operations_resolve_to_their_exact_escaped_pointer_span() {
        let tempdir = tempdir().expect("tempdir");
        let source = concat!(
            "{\n",
            "  \"paths\": {\n",
            "    \"/users/~current\": {\n",
            "      \"get\": { \"summary\": \"current\" },\n",
            "      \"post\": { \"summary\": \"other method\" }\n",
            "    },\n",
            "    \"/users\": {\n",
            "      \"get\": { \"summary\": \"other path\" }\n",
            "    }\n",
            "  }\n",
            "}\n",
        );
        fs::write(tempdir.path().join("openapi.json"), source).expect("openapi");
        let target = ArtifactTarget {
            id: "operation".into(),
            adapter: "openapi".into(),
            path: RepoPath::new("openapi.json").expect("repo path"),
            selector: Selector::Operation {
                method: "GET".into(),
                path: "/users/~current".into(),
            },
            lifecycle: mitase_spec_model::ArtifactTargetLifecycle::Present,
            claims: vec![],
        };
        let resolved = resolve_target(tempdir.path(), &target).expect("exact JSON operation");
        assert!(resolved.excerpt.contains("current"));
        assert!(!resolved.excerpt.contains("other method"));
        assert!(!resolved.excerpt.contains("other path"));
        assert_eq!(resolved.line_start, 4);
        assert_eq!(resolved.line_end, 4);
    }

    #[test]
    fn selector_matrix_and_resolution_outcomes_are_explicit() {
        assert!(selector_supports_adapter(
            "rust",
            &Selector::Symbol { name: "run".into() }
        ));
        assert!(selector_supports_adapter(
            "openapi",
            &Selector::Operation {
                method: "GET".into(),
                path: "/items".into(),
            }
        ));
        assert!(selector_supports_adapter(
            "json-schema",
            &Selector::JsonPointer {
                value: "/properties/id".into(),
            }
        ));
        assert!(!selector_supports_adapter(
            "openapi",
            &Selector::JsonPointer {
                value: "/paths".into(),
            }
        ));
        assert!(!selector_supports_adapter(
            "rust",
            &Selector::Heading {
                value: "Overview".into(),
            }
        ));
        assert!(selector_supports_adapter(
            "typescript",
            &Selector::Test {
                name: "keyword-first".into(),
            }
        ));
        assert!(!selector_supports_adapter(
            "markdown",
            &Selector::Test {
                name: "keyword-first".into(),
            }
        ));

        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("src")).expect("src dir");
        fs::write(tempdir.path().join("src/lib.rs"), "fn run() {}\n").expect("source");
        let resolved = resolve_target(
            tempdir.path(),
            &target(
                "rust",
                "src/lib.rs",
                Selector::Symbol { name: "run".into() },
            ),
        );
        assert!(matches!(resolved, ArtifactResolution::Resolved(_)));
        let identity = resolved.resolved().expect("resolved").identity.clone();

        fs::write(tempdir.path().join("src/lib.rs"), "\nfn run() {}\n").expect("moved source");
        let moved = resolve_target(
            tempdir.path(),
            &target(
                "rust",
                "src/lib.rs",
                Selector::Symbol { name: "run".into() },
            ),
        );
        assert_eq!(moved.resolved().expect("resolved").identity, identity);

        let unresolved = resolve_target(
            tempdir.path(),
            &target(
                "rust",
                "src/lib.rs",
                Selector::Symbol {
                    name: "missing".into(),
                },
            ),
        );
        assert!(matches!(unresolved, ArtifactResolution::Unresolved(_)));

        fs::write(
            tempdir.path().join("src/doc.md"),
            "# Shared\ntext\n## Shared\nmore\n",
        )
        .expect("markdown");
        let ambiguous = resolve_target_with_adapters(
            tempdir.path(),
            &target(
                "markdown",
                "src/doc.md",
                Selector::Heading {
                    value: "Shared".into(),
                },
            ),
            &["markdown".into()],
        );
        assert!(matches!(ambiguous, ArtifactResolution::Ambiguous(_)));

        let unsupported = resolve_target_with_adapters(
            tempdir.path(),
            &target(
                "openapi",
                "src/lib.rs",
                Selector::JsonPointer {
                    value: "/paths".into(),
                },
            ),
            &["openapi".into()],
        );
        assert!(matches!(unsupported, ArtifactResolution::Unsupported(_)));
    }

    #[test]
    fn batch_resolution_preserves_single_target_results_and_source_changes() {
        let temp = tempdir().unwrap();
        fs::create_dir_all(temp.path().join("docs/mitase")).unwrap();
        fs::write(
            temp.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v1\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { roots: [native.rs], mode: test }\n",
                "        declared: { roots: [other.txt] }\n",
                "        typescript: { roots: [native.test.tsx] }\n",
            ),
        )
        .unwrap();
        fs::write(
            temp.path().join("package.json"),
            r#"{"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"3.0.0"}}"#,
        )
        .unwrap();
        fs::write(
            temp.path().join("native.rs"),
            "mod suite { #[test] fn first() { assert!(true); } }\n#[test] fn second() {}\n",
        )
        .unwrap();
        let tsx = "import { it } from 'vitest';\nit('日本語', () => { const view = <main />; });\nit('duplicate', () => {});\nit('duplicate', () => {});\n";
        fs::write(temp.path().join("native.test.tsx"), tsx).unwrap();
        fs::write(temp.path().join("other.txt"), "another file\n").unwrap();
        let workspace = SpecWorkspace::load(temp.path()).unwrap();
        let index = workspace.index().unwrap();
        assert_eq!(index.inventory_error, None);
        let targets = vec![
            target(
                "typescript",
                "native.test.tsx",
                Selector::Test {
                    name: "日本語".into(),
                },
            ),
            target(
                "rust",
                "native.rs",
                Selector::Test {
                    name: "suite::first".into(),
                },
            ),
            target(
                "typescript",
                "native.test.tsx",
                Selector::Test {
                    name: "duplicate".into(),
                },
            ),
            target(
                "rust",
                "native.rs",
                Selector::Test {
                    name: "second".into(),
                },
            ),
            target(
                "rust",
                "native.rs",
                Selector::Test {
                    name: "missing".into(),
                },
            ),
            target(
                "markdown",
                "native.rs",
                Selector::Test {
                    name: "second".into(),
                },
            ),
            target("rust", "native.rs", Selector::File),
            target("declared", "other.txt", Selector::File),
            target("declared", "native.rs", Selector::File),
        ];
        let targets = targets.iter().collect::<Vec<_>>();
        let compare = |units: &[ArtifactUnit]| {
            let single = targets
                .iter()
                .map(|target| resolve_target_against_inventory(&workspace, target, units))
                .collect::<Vec<_>>();
            let batch = map_target_resolutions(&workspace, &targets, units, std::convert::identity);
            assert_eq!(batch, single);
            batch
        };
        let results = compare(&index.artifact_units);
        assert!(matches!(results[0], ArtifactResolution::Resolved(_)));
        assert!(matches!(results[1], ArtifactResolution::Resolved(_)));
        assert!(matches!(results[2], ArtifactResolution::Ambiguous(_)));
        assert!(matches!(results[4], ArtifactResolution::Unresolved(_)));
        assert!(matches!(results[5], ArtifactResolution::Unsupported(_)));
        assert!(matches!(results[7], ArtifactResolution::Resolved(_)));
        assert!(matches!(results[8], ArtifactResolution::Unresolved(_)));
        assert!(
            map_target_resolutions(
                &workspace,
                &[],
                &index.artifact_units,
                std::convert::identity
            )
            .is_empty()
        );

        let mut units = index.artifact_units.clone();
        units.extend(
            index
                .artifact_units
                .iter()
                .filter(|unit| unit.identity.contains("::test::second@"))
                .cloned(),
        );
        // Interleaved duplicates retain the same ambiguity candidates and order.
        units.reverse();
        assert!(matches!(
            compare(&units)[3],
            ArtifactResolution::Ambiguous(_)
        ));
        for unit in &mut units {
            unit.reachability = mitase_inventory::ArtifactReachability::Inactive;
        }
        assert!(matches!(
            compare(&units)[1],
            ArtifactResolution::Unresolved(_)
        ));

        // The inventory is deliberately retained while sources change. A batch
        // must re-read and parse current bytes, including invalid or missing files.
        fs::write(
            temp.path().join("native.rs"),
            "#[test] fn second() { assert_eq!(2, 2); }\n",
        )
        .unwrap();
        assert!(matches!(
            compare(&index.artifact_units)[1],
            ArtifactResolution::Unresolved(_)
        ));
        fs::write(
            temp.path().join("native.test.tsx"),
            "it('日本語', () => {\n",
        )
        .unwrap();
        compare(&index.artifact_units);
        fs::remove_file(temp.path().join("native.rs")).unwrap();
        compare(&index.artifact_units);
    }

    #[test]
    fn json_pointer_spans_preserve_exact_paths_and_validate_skipped_branches() {
        let text = r#"{"a/b":{"~key":[null,{"名前":"値"}]},"a":{"unused":[true,false]},"ab":123}"#;
        for (pointer, excerpt) in [
            ("/a~1b/~0key/0", "null"),
            ("/a~1b/~0key/1", r#"{"名前":"値"}"#),
            ("/a~1b/~0key/1/名前", r#""値""#),
            ("/a/unused", "[true,false]"),
            ("/ab", "123"),
        ] {
            let start = text.find(excerpt).unwrap();
            assert_eq!(
                json_pointer_span(text, pointer).unwrap(),
                exact_span(text, start, start + excerpt.len()).unwrap()
            );
        }
        for pointer in [
            "/a~1b/~0key/01",
            "/a/unused/2",
            "/a/missing",
            "/missing",
            "/",
        ] {
            assert_eq!(
                json_pointer_span(text, pointer).unwrap_err().to_string(),
                format!("pointer {pointer} not found")
            );
        }
        let duplicate = r#"{"key":{"value":1},"key":{"value":2}}"#;
        assert_eq!(json_pointer_span(duplicate, "/key/value").unwrap().4, "2");
        // Preserve the previous span walk's behavior for repeated ancestor keys.
        let duplicate = r#"{"key":{"value":1},"key":{}}"#;
        assert_eq!(json_pointer_span(duplicate, "/key/value").unwrap().4, "1");
        for invalid in [r#"{"wanted":1,"other":[}"#, r#"{"other":[},"wanted":1}"#] {
            assert_eq!(
                json_pointer_span(invalid, "/wanted")
                    .unwrap_err()
                    .to_string(),
                "parse JSON document"
            );
        }
    }

    #[test]
    fn test_selectors_resolve_native_javascript_tests_without_helper_symbols() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("src")).expect("src dir");
        fs::write(
            tempdir.path().join("package.json"),
            r#"{"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"3.0.0"}}"#,
        )
        .expect("package manifest");
        fs::write(
            tempdir.path().join("src/search.test.tsx"),
            "import { it } from 'vitest';\nit(\"keyword-first\", async () => {\n  expect(true).toBe(true);\n});\nit(\"suite::keyword-first\", () => {});\nconst View = () => <main />;\n",
        )
        .expect("test source");

        let resolved = resolve_target(
            tempdir.path(),
            &target(
                "typescript",
                "src/search.test.tsx",
                Selector::Test {
                    name: "keyword-first".into(),
                },
            ),
        );
        let resolved = resolved.resolved().expect("native test resolves");
        assert_eq!(
            resolved.identity,
            "typescript:src/search.test.tsx::test::keyword-first"
        );
        assert!(resolved.excerpt.contains("expect(true).toBe(true)"));

        fs::write(
            tempdir.path().join("src/search.test.tsx"),
            "import { it } from 'vitest';\nit(\"duplicate\", () => {});\nit(\"duplicate\", () => {});\n",
        )
        .expect("duplicate test source");
        let ambiguous = resolve_target(
            tempdir.path(),
            &target(
                "typescript",
                "src/search.test.tsx",
                Selector::Test {
                    name: "duplicate".into(),
                },
            ),
        );
        assert!(matches!(ambiguous, ArtifactResolution::Ambiguous(_)));
    }

    #[test]
    fn inventory_headings_are_exact_and_duplicate_titles_are_ambiguous() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs")).expect("docs dir");
        fs::write(
            tempdir.path().join("docs/guide.md"),
            "# Shared\ntext\n## Shared\nmore\n",
        )
        .expect("markdown");
        let profile = mitase_project_model::InventoryProfile {
            id: "default".into(),
            providers: BTreeMap::from([(
                "markdown".into(),
                serde_yaml::from_str("{ roots: [docs/guide.md] }").unwrap(),
            )]),
        };
        let units = InventoryRegistry::discover(
            &InventoryContext {
                workspace_root: tempdir.path().into(),
                profile: "default".into(),
                settings: serde_yaml::Value::Null,
                excludes: vec![],
                overlays: BTreeMap::new(),
            },
            &profile,
        )
        .expect("inventory");
        let headings = units
            .iter()
            .filter(|unit| unit.kind == ArtifactUnitKind::Heading)
            .collect::<Vec<_>>();
        assert_eq!(headings.len(), 2);
        assert_ne!(headings[0].identity, headings[1].identity);
        assert!(headings.iter().all(|unit| unit.identity.contains("Shared")));
    }

    #[test]
    fn nested_spec_directories_load_from_noncanonical_workspace_roots() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec/requirements")).expect("nested spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v1\n",
                "workspace:\n",
                "  spec_roots: [spec]\n",
                "  excludes: []\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers: { rust: {} }\n",
                "validation:\n",
                "  preset: strict\n",
                "  readiness:\n",
                "    target: verifiable\n",
                "    limits: { max_ownership_scope_units: 64 }\n",
                "  changed:\n",
                "    baseline:\n",
                "      strategy: merge-base\n",
                "      against: origin/main\n",
                "    require_owned_changes: true\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("spec/requirements/req-new.yaml"),
            concat!(
                "schema: mitase/authoring/v2\n",
                "kind: requirements\n",
                "namespace: test\n",
                "category: Test\n",
                "requirements:\n",
                "  - id: REQ-NEW-001\n",
                "    title: New requirement\n",
                "    description: Nested spec file\n",
                "    priority: medium\n",
                "    status: planned\n",
                "    criteria:\n",
                "      - id: acceptance\n",
                "        kind: behavior\n",
                "        statement: Loads from nested directory\n",
                "        governed_by: []\n",
                "    bindings: []\n",
            ),
        )
        .expect("spec");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        assert_eq!(workspace.documents.len(), 1);
    }

    #[test]
    fn authoring_documents_normalize_before_entering_the_workspace_graph() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v1\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles: [{ id: default, providers: { rust: {} } }]\n",
                "validation:\n",
                "  preset: strict\n",
                "  readiness: { target: 'off', limits: { max_ownership_scope_units: 64 } }\n",
                "  changed: { require_owned_changes: false }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir
                .path()
                .join("docs/mitase/authoring-requirement.yaml"),
            concat!(
                "schema: mitase/authoring/v2\n",
                "kind: requirement\n",
                "namespace: test\n",
                "category: Test\n",
                "requirement:\n",
                "  id: REQ-AUTHORING-001\n",
                "  title: Authoring requirement\n",
                "  description: A requirement loaded through the authoring frontend.\n",
                "  priority: medium\n",
                "  status: planned\n",
                "  criterion:\n",
                "    id: behavior\n",
                "    kind: behavior\n",
                "    statement: The authoring document is normalized.\n",
                "    governed_by: []\n",
                "  implementation:\n",
                "    facet: delivery\n",
                "    responsibility: Own the exact implementation.\n",
                "    target:\n",
                "      adapter: rust\n",
                "      path: src/lib.rs\n",
                "      satisfies: behavior\n",
                "  verification:\n",
                "    facet: verification\n",
                "    responsibility: Verify the exact behavior.\n",
                "    target:\n",
                "      adapter: rust\n",
                "      path: src/lib.rs\n",
                "      verifies:\n",
                "        criterion: behavior\n",
                "        covers: [source]\n",
            ),
        )
        .expect("authoring requirement");
        for (filename, kind, collection) in [
            (
                "authoring-philosophies.yaml",
                "philosophies",
                "philosophies",
            ),
            ("authoring-policies.yaml", "policies", "policies"),
            (
                "authoring-requirements.yaml",
                "requirements",
                "requirements",
            ),
            ("authoring-features.yaml", "features", "features"),
        ] {
            fs::write(
                tempdir.path().join(format!("docs/mitase/{filename}")),
                format!(
                    "schema: mitase/authoring/v2\nkind: {kind}\nnamespace: test\ncategory: Test\n{collection}: []\n"
                ),
            )
            .expect("authoring document");
        }
        fs::write(
            tempdir.path().join("docs/mitase/canonical-feature.yaml"),
            concat!(
                "schema: mitase/authoring/v2\n",
                "kind: features\n",
                "namespace: test\n",
                "category: Test\n",
                "features: []\n",
            ),
        )
        .expect("canonical feature");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");

        assert_eq!(workspace.documents.len(), 6);
        assert!(workspace.documents.iter().all(|loaded| {
            let namespace = match &loaded.document {
                SemanticDocument::Philosophies { namespace, .. }
                | SemanticDocument::Policies { namespace, .. }
                | SemanticDocument::Requirements { namespace, .. }
                | SemanticDocument::Features { namespace, .. } => namespace,
            };
            namespace == "test"
        }));
        let requirement = workspace
            .documents
            .iter()
            .find_map(|loaded| match &loaded.document {
                SemanticDocument::Requirements { requirements, .. } => requirements.first(),
                _ => None,
            })
            .expect("normalized requirement");
        assert_eq!(requirement.id, "REQ-AUTHORING-001".into());
        assert_eq!(requirement.bindings.len(), 2);
        assert_eq!(requirement.bindings[0].targets[0].adapter, "rust");
        assert_eq!(
            requirement.bindings[0].targets[0].selector,
            ExactSelector::File
        );

        let invalid_source = concat!(
            "schema: mitase/authoring/v2\n",
            "kind: requirement\n",
            "namespace: test\n",
            "category: Test\n",
            "requirement:\n",
            "  id: REQ-AUTHORING-INVALID-001\n",
            "  title: Invalid authoring requirement\n",
            "  description: The adapter must be explicit for an unknown extension.\n",
            "  priority: medium\n",
            "  status: planned\n",
            "  criterion: { id: behavior, kind: behavior, statement: Explicit meaning, governed_by: [] }\n",
            "  implementation:\n",
            "    facet: delivery\n",
            "    responsibility: Own the exact implementation.\n",
            "    target: { path: src/example.txt, satisfies: behavior }\n",
            "  verification:\n",
            "    facet: verification\n",
            "    responsibility: Verify the exact behavior.\n",
            "    target:\n",
            "      adapter: rust\n",
            "      path: src/lib.rs\n",
            "      verifies: { criterion: behavior, covers: [source] }\n",
        );
        fs::write(
            tempdir
                .path()
                .join("docs/mitase/authoring-requirement.yaml"),
            invalid_source,
        )
        .expect("invalid authoring requirement");
        let error = SpecWorkspace::load(tempdir.path())
            .err()
            .expect("normalization error");
        let diagnostic = error
            .downcast_ref::<FrontendDiagnosticError>()
            .expect("normalization should retain its structured diagnostic");
        assert_eq!(diagnostic.diagnostic.code, "MITASE-AUTHORING-002");
        assert_eq!(diagnostic.diagnostic.line, Some(15));
        assert_eq!(diagnostic.diagnostic.column, Some(5));
        assert!(diagnostic.diagnostic.help.is_some());
        let error = format!("{error:#}");
        assert!(error.contains("docs/mitase/authoring-requirement.yaml"));
        assert!(error.contains("normalize authoring document"));
        assert!(error.contains("cannot infer requirement.implementation.target.adapter"));
    }

    #[test]
    fn authoring_metrics_count_nonblank_source_and_normalized_short_requirements() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase/nested")).expect("spec directory");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v1\n",
        )
        .expect("minimal config");
        let source = concat!(
            "# leading comment\n",
            "schema: mitase/authoring/v2\n",
            "kind: requirement\n",
            "namespace: test\n",
            "category: Test\n",
            "\n",
            "# before item\n",
            "requirement:\n",
            "  id: REQ-METRIC-001\n",
            "  title: Count the short requirement\n",
            "  description: A short-form requirement is one semantic item.\n",
            "  priority: medium\n",
            "  status: planned\n",
            "  criterion:\n",
            "    id: behavior\n",
            "    kind: behavior\n",
            "    statement: The normalized document contains one requirement.\n",
            "    governed_by: []\n",
            "  implementation:\n",
            "    facet: delivery\n",
            "    responsibility: Implement the requirement.\n",
            "    target:\n",
            "      adapter: rust\n",
            "      path: src/lib.rs\n",
            "      satisfies: behavior\n",
            "  verification:\n",
            "    facet: verification\n",
            "    responsibility: Verify the requirement.\n",
            "    target:\n",
            "      adapter: rust\n",
            "      path: tests/example.rs\n",
            "      verifies:\n",
            "        criterion: behavior\n",
            "        covers: [source]\n",
            "\n",
        );
        let path = tempdir
            .path()
            .join("docs/mitase/nested/short-requirement.yaml");
        fs::write(&path, source).expect("authoring document");
        let path = path.canonicalize().expect("canonical authoring path");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let loaded = workspace
            .documents
            .iter()
            .find(|loaded| loaded.path == path)
            .expect("nested authoring document");
        assert_eq!(
            loaded.authoring_metrics,
            AuthoringMetrics {
                nonblank_lines: 33,
                top_level_items: 1,
            }
        );

        let collection_source = concat!(
            "schema: mitase/authoring/v2\n",
            "kind: features\n",
            "namespace: test\n",
            "category: Test\n",
            "features:\n",
            "  - id: FEAT-METRIC-001\n",
            "    title: First feature\n",
            "    summary: First semantic item.\n",
            "    status: planned\n",
            "    bindings: []\n",
            "  - id: FEAT-METRIC-002\n",
            "    title: Second feature\n",
            "    summary: Second semantic item.\n",
            "    status: planned\n",
            "    bindings: []\n",
        );
        let collection_path = tempdir.path().join("docs/mitase/nested/features.yaml");
        fs::write(&collection_path, collection_source).expect("feature collection");
        let collection_path = collection_path
            .canonicalize()
            .expect("canonical feature collection path");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace with collection");
        let collection = workspace
            .documents
            .iter()
            .find(|loaded| loaded.path == collection_path)
            .expect("nested feature collection");
        assert_eq!(collection.authoring_metrics.top_level_items, 2);
    }

    #[test]
    fn workspace_rejects_legacy_v1_with_an_explicit_migration_action() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v1\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles: [{ id: default, providers: { rust: {} } }]\n",
                "validation:\n",
                "  preset: strict\n",
                "  readiness: { target: 'off', limits: { max_ownership_scope_units: 64 } }\n",
                "  changed: { require_owned_changes: false }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/legacy.yaml"),
            concat!(
                "schema: mitase/spec/v1\n",
                "kind: features\n",
                "namespace: test\n",
                "category: Test\n",
                "features: []\n",
            ),
        )
        .expect("canonical source");

        let error = SpecWorkspace::load(tempdir.path())
            .err()
            .expect("legacy source rejection");
        let diagnostic = error
            .downcast_ref::<FrontendDiagnosticError>()
            .expect("legacy rejection should retain its structured diagnostic");
        assert_eq!(diagnostic.diagnostic.code, "MITASE-SOURCE-001");
        assert_eq!(
            diagnostic.diagnostic.candidates,
            vec![AUTHORING_SCHEMA.to_string()]
        );
        assert!(diagnostic.diagnostic.help.is_some());
        let error = format!("{error:#}");
        assert!(error.contains("docs/mitase/legacy.yaml"));
        assert!(error.contains("not accepted as workspace authoring input"));
        assert!(error.contains("mitase migrate"));
    }

    #[test]
    fn workspace_exposes_repository_conventions_as_shared_diagnostics() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v1\n",
        )
        .expect("minimal config");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        assert!(!workspace.frontend_diagnostics.is_empty());
        assert!(workspace.frontend_diagnostics.iter().all(|diagnostic| {
            diagnostic.code == "MITASE-CONFIG-003"
                && diagnostic.severity == FrontendSeverity::Info
                && diagnostic.path.ends_with("mitase.yaml")
                && diagnostic.line.is_some()
                && diagnostic.help.is_some()
        }));
    }

    #[test]
    fn planned_features_do_not_own_active_artifacts() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::write(tempdir.path().join("src/lib.rs"), "pub fn api() {}\n").expect("source");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v1\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles: [{ id: default, providers: { rust: {} } }]\n",
                "validation:\n",
                "  preset: strict\n",
                "  readiness:\n",
                "    target: 'off'\n",
                "    limits: { max_ownership_scope_units: 64 }\n",
                "  changed: { require_owned_changes: false }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/planned.yaml"),
            concat!(
                "schema: mitase/authoring/v2\n",
                "kind: features\n",
                "namespace: test\n",
                "category: Test\n",
                "features:\n",
                "  - id: FEAT-TEST-001\n",
                "    title: Absent target\n",
                "    summary: Preserve an explicit removed target.\n",
                "    status: implemented\n",
                "    bindings:\n",
                "      - id: implementation\n",
                "        role: implementation\n",
                "        facet: test\n",
                "        responsibility: Describe future work.\n",
                "        owns:\n",
                "          - { id: module, adapter: rust, path: src/lib.rs, selector: { kind: module, name: lib } }\n",
                "        targets:\n",
                "          - { id: api, adapter: rust, path: src/lib.rs, selector: { kind: symbol, name: api }, lifecycle: absent, claims: [{ kind: satisfies, criterion: REQ-TEST-001#criterion.api }] }\n",
                "      - id: verification\n",
                "        role: verification\n",
                "        facet: test\n",
                "        responsibility: Describe future verification.\n",
                "        targets:\n",
                "          - id: api-test\n",
                "            adapter: rust\n",
                "            path: src/lib.rs\n",
                "            selector: { kind: symbol, name: api }\n",
                "            claims:\n",
                "              - kind: verifies\n",
                "                criterion: REQ-TEST-001#criterion.api\n",
                "                covers: [FEAT-TEST-001#binding.implementation/target.api]\n",
            ),
        )
        .expect("feature");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let identity = "rust:src/lib.rs::lib::api";
        assert!(
            index
                .artifact_units
                .iter()
                .any(|unit| unit.identity == identity)
        );
        assert!(index.artifact_owners.get(identity).is_none_or(|owners| {
            owners.iter().all(|owner| {
                owner
                    .target_id
                    .as_ref()
                    .is_none_or(|target_id| target_id.0 != "api")
            })
        }));
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.api".parse().expect("criterion");
        let implementation: BoundTargetRef = "FEAT-TEST-001#binding.implementation/target.api"
            .parse()
            .expect("implementation target");
        let verification: BoundTargetRef = "FEAT-TEST-001#binding.verification/target.api-test"
            .parse()
            .expect("verification target");
        assert!(
            index
                .all_criteria_to_implementation_targets
                .get(&criterion)
                .is_some_and(|targets| targets.contains(&implementation))
        );
        assert!(
            index
                .all_criteria_to_verification_targets
                .get(&criterion)
                .is_some_and(|targets| targets.contains(&verification))
        );
        assert!(
            index
                .all_verification_by_target
                .get(&implementation)
                .is_some_and(|targets| targets.contains(&verification))
        );
        assert!(
            index
                .criteria_to_implementation_targets
                .get(&criterion)
                .is_none_or(Vec::is_empty)
        );
        assert!(
            index
                .criteria_to_verification_targets
                .get(&criterion)
                .is_some_and(|targets| targets.contains(&verification))
        );
        assert!(
            index
                .verification_by_target
                .get(&implementation)
                .is_none_or(Vec::is_empty)
        );
    }

    #[test]
    fn text_symbol_resolution_uses_inventory_identity_and_full_source_span() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("src dir");
        fs::write(
            tempdir.path().join("src/service.py"),
            "class Service:\n    def submit(self):\n        return True\n",
        )
        .expect("source");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v1\n",
                "workspace:\n",
                "  spec_roots: [spec]\n",
                "  excludes: []\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers: { python: { roots: [src] } }\n",
                "validation:\n",
                "  preset: standard\n",
                "  readiness: { target: off, limits: { max_ownership_scope_units: 64 } }\n",
                "  changed: { require_owned_changes: false }\n",
            ),
        )
        .expect("config");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let target = target(
            "python",
            "src/service.py",
            Selector::Symbol {
                name: "Service::submit".into(),
            },
        );
        let resolution = resolve_target_in_workspace(&workspace, &target);
        let resolved = resolution.resolved().expect("resolved symbol");
        assert_eq!(resolved.identity, "python:src/service.py::Service::submit");
        assert!(resolved.excerpt.contains("return True"));
        assert_eq!(resolved.line_start, 2);
        assert_eq!(resolved.line_end, 3);
    }
}
