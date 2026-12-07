#![forbid(unsafe_code)]
use anyhow::{Context, Result, bail};
use globset::{Glob, GlobSet, GlobSetBuilder};
use mitase_authoring::{AUTHORING_SCHEMA, AuthoringDocument};
use mitase_code_intel::resolve_symbol;
use mitase_inventory::{
    ArtifactReachability, ArtifactUnit, ArtifactUnitKind, CheckerEntrypointRelation,
    ExternalTestInventory, InventoryContext, InventoryRegistry, InventoryScopeAssessment,
    InventoryScopeStatus, ResolvedCheckerEvidence, explicit_marker_units, literal_marker_spans,
    required_external_inventory_scopes,
};
use mitase_project_model::{
    CONFIG_SCHEMA, EffectiveProjectConfig, NATIVE_TEST_AUDIT_SCHEMA, NativeTestAuditManifest,
    ProjectConfig, is_legacy_config_source,
};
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
}

struct LoadedNativeTestAudit {
    manifest: NativeTestAuditManifest,
    canonical_path: PathBuf,
}

impl AuthoringMetrics {
    fn from_source(source: &str) -> Self {
        let nonblank_lines = source
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count();
        Self { nonblank_lines }
    }
}

/// Unsupported pre-v1 schema marker retained only to produce a precise source
/// rejection. Normal loading never parses this shape.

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
    pub native_test_audit: Option<NativeTestAuditManifest>,
    external_test_inventory: Option<ExternalTestInventory>,
    external_test_inventory_revision: Option<String>,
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
    /// Item IDs whose canonical owner kind is Feature.
    pub feature_items: BTreeSet<SpecId>,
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
    /// Whether each Criterion applies to the workspace's active inventory
    /// profile. Conditional Criteria remain in the catalog when false.
    pub criterion_applicability: BTreeMap<SpecAnchor, bool>,
    pub artifact_units: Vec<ArtifactUnit>,
    pub artifact_owners: BTreeMap<String, Vec<OwnershipRef>>,
    /// Scope expansion is atomic: an over-limit scope contributes no owners.
    pub ownership_scope_limits: Vec<OwnershipScopeLimit>,
    /// Derived configured-runner coverage. Missing discovery is distinct
    /// from a complete empty collection.
    pub inventory_scopes: Vec<InventoryScopeAssessment>,
    /// Exact checker task, manifest, collector-reported entrypoint, and
    /// relation basis. Kept paired so same-manifest checkers cannot collapse.
    pub checker_evidence: Vec<ResolvedCheckerEvidence>,
    /// Distinct Features that claim canonical ownership of one exact artifact.
    pub ownership_conflicts: Vec<OwnershipConflict>,
    /// Authored exact target identities, including planned items and targets
    /// whose lifecycle is absent. This is catalog context, not current proof
    /// evidence.
    pub all_target_to_artifact: BTreeMap<BoundTargetRef, String>,
    /// Exact targets that resolve uniquely but only under conditional reachability.
    pub conditional_target_to_artifact: BTreeMap<BoundTargetRef, String>,
    /// Current exact target identities from non-planned, present, uniquely
    /// resolved targets.
    pub target_to_artifact: BTreeMap<BoundTargetRef, String>,
    /// Current implementation claims from non-planned, present, and uniquely
    /// resolved targets.
    pub criteria_to_implementation_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Current verification claims from non-planned, present, and uniquely
    /// resolved targets.
    pub criteria_to_verification_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Current exact verification owners grouped by their proof obligation.
    pub proofs_to_verification_targets: BTreeMap<ProofRef, Vec<BoundTargetRef>>,
    /// Full implementation graph, including planned catalog entries.
    pub all_criteria_to_implementation_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Full verification graph, including planned catalog entries.
    pub all_criteria_to_verification_targets: BTreeMap<SpecAnchor, Vec<BoundTargetRef>>,
    /// Full proof-owner graph, including planned and absent catalog entries.
    pub all_proofs_to_verification_targets: BTreeMap<ProofRef, Vec<BoundTargetRef>>,
    pub contracts_by_target: BTreeMap<BoundTargetRef, Vec<SpecAnchor>>,
    /// Generated target -> exact source targets.
    pub generated_from: BTreeMap<BoundTargetRef, Vec<BoundTargetRef>>,
    /// Exact source target -> generated targets derived from it.
    pub generated_by_source: BTreeMap<BoundTargetRef, Vec<BoundTargetRef>>,
    /// Public governance targets mapped to the capability boundary they expose.
    pub exposes_by_target: BTreeMap<BoundTargetRef, BoundTargetRef>,
    pub inventory_error: Option<String>,
    pub active_inventory_profile: String,
    pub inventory_profile_ids: BTreeSet<String>,
    pub native_test_audit: Option<NativeTestAuditManifest>,
}

impl SpecIndex {
    /// Whether a machine projection is incomplete for this snapshot.
    pub fn assessment_is_partial(&self) -> bool {
        self.inventory_error.is_some()
            || self
                .inventory_scopes
                .iter()
                .any(|scope| scope.status != InventoryScopeStatus::Complete)
            || !self.ownership_scope_limits.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnershipScopeLimit {
    pub binding: SpecAnchor,
    pub scope_id: mitase_spec_model::LocalId,
    pub matched_units: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnershipConflict {
    pub identity: String,
    pub owners: Vec<OwnershipRef>,
    pub feature_ids: Vec<SpecId>,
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
        Self::load_with_test_inventory(start, None, None)
    }

    /// Load one repository snapshot with an externally collected test
    /// inventory. The inventory contains runner observations only; it cannot
    /// add specification relations or test outcomes.
    pub fn load_with_test_inventory(
        start: impl AsRef<Path>,
        inventory: Option<ExternalTestInventory>,
        revision: Option<String>,
    ) -> Result<Self> {
        let root = find_root(start.as_ref())?;
        let config_path = root.join("mitase.yaml");
        let config_source = fs::read_to_string(&config_path)
            .with_context(|| format!("read {}", config_path.display()))?;
        let mut effective_config = match EffectiveProjectConfig::from_source(&root, &config_source)
        {
            Ok(config) => config,
            Err(_) if is_legacy_config_source(&config_source) => {
                return Err(frontend_error(
                    FrontendDiagnostic::error(
                        "MITASE-CONFIG-001",
                        "configuration uses an obsolete pre-release or v0.2 schema",
                        config_path.to_string_lossy(),
                    )
                    .with_span(1, 1, 1, 1)
                    .with_candidates([CONFIG_SCHEMA.to_string()])
                    .with_help("rewrite mitase.yaml using the current mitase/config/v2 model"),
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
        let loaded_native_test_audit = load_native_test_audit(
            &root,
            effective_config.validation.native_test_audit.as_ref(),
        )?;
        let matcher = WorkspaceMatcher::build(&effective_config.config)?;
        let mut paths = Vec::new();
        for spec_root in &effective_config.workspace.spec_roots {
            collect_yaml(&root, spec_root.as_path(), &mut paths)?;
        }
        if let Some(audit) = &loaded_native_test_audit {
            paths.retain(|path| match path.canonicalize() {
                Ok(canonical_path) => canonical_path != audit.canonical_path,
                Err(_) => true,
            });
        }
        paths.sort();
        let mut authored = Vec::new();
        let mut origins: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
        for path in paths {
            let source = fs::read_to_string(&path)?;
            let document = parse_spec_document(&source, &path)?;
            for (_, id) in document.source_items() {
                origins.insert(id, (path.clone(), source.clone()));
            }
            authored.push(document);
        }
        let combined = AuthoringDocument::combine(authored).map_err(|error| {
            let path = origins
                .values()
                .next()
                .map(|(path, _)| path.as_path())
                .unwrap_or(&config_path);
            frontend_error(normalization_diagnostic("", path, &error))
        })?;
        let normalized = combined.normalize().map_err(|error| {
            let path = origins
                .values()
                .next()
                .map(|(path, _)| path.as_path())
                .unwrap_or(&config_path);
            frontend_error(normalization_diagnostic("", path, &error))
        })?;
        let documents = split_semantic_documents(normalized.semantic, &origins);
        add_explicit_declared_targets(&mut effective_config, &documents, &matcher);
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
            native_test_audit: loaded_native_test_audit.map(|audit| audit.manifest),
            external_test_inventory: inventory,
            external_test_inventory_revision: revision,
            matcher,
        })
    }
    pub fn index(&self) -> Result<SpecIndex> {
        SpecIndex::build(self)
    }

    /// Project the shared authored graph through one configured inventory
    /// profile. `active_profile` selects an inventory projection; it does not
    /// rewrite the specification or become a second authority.
    pub fn for_inventory_profile(&self, profile: &str) -> Result<Self> {
        if !self
            .config
            .inventory
            .profiles
            .iter()
            .any(|candidate| candidate.id == profile)
        {
            bail!("inventory profile is not defined: {profile}");
        }
        let mut projected = self.clone();
        projected.config.inventory.active_profile = profile.to_owned();
        add_explicit_declared_targets(
            &mut projected.config,
            &projected.documents,
            &projected.matcher,
        );
        Ok(projected)
    }

    /// Return the same authored workspace projected through every configured
    /// inventory profile, in stable profile-id order.
    pub fn inventory_profile_workspaces(&self) -> Result<Vec<Self>> {
        let mut profiles = self
            .config
            .inventory
            .profiles
            .iter()
            .map(|profile| profile.id.clone())
            .collect::<Vec<_>>();
        profiles.sort();
        profiles
            .iter()
            .map(|profile| self.for_inventory_profile(profile))
            .collect()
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

fn add_explicit_declared_targets(
    config: &mut EffectiveProjectConfig,
    documents: &[LoadedDocument],
    matcher: &WorkspaceMatcher,
) {
    let active_profile = config.inventory.active_profile.clone();
    let Some(profile) = config
        .inventory
        .profiles
        .iter_mut()
        .find(|profile| profile.id == active_profile)
    else {
        return;
    };
    let provider = profile
        .providers
        .entry("declared".into())
        .or_insert_with(|| serde_yaml::Value::Mapping(Default::default()));
    let Some(mapping) = provider.as_mapping_mut() else {
        return;
    };
    let roots_key = serde_yaml::Value::String("roots".into());
    let roots = mapping
        .entry(roots_key)
        .or_insert_with(|| serde_yaml::Value::Sequence(Vec::new()));
    let Some(roots) = roots.as_sequence_mut() else {
        return;
    };
    let mut seen = roots
        .iter()
        .filter_map(serde_yaml::Value::as_str)
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    for document in documents {
        for target in semantic_targets(&document.document) {
            if target.adapter == "declared"
                && !matcher.is_excluded(target.path.as_path())
                && seen.insert(target.path.to_string_lossy().into_owned())
            {
                roots.push(serde_yaml::Value::String(
                    target.path.to_string_lossy().into_owned(),
                ));
            }
        }
    }
}

fn semantic_targets(document: &SemanticDocument) -> Vec<&ArtifactTarget> {
    let bindings: Vec<&ArtifactBinding> = match document {
        SemanticDocument::Philosophies { philosophies, .. } => philosophies
            .iter()
            .flat_map(|item| &item.bindings)
            .collect(),
        SemanticDocument::Policies { policies, .. } => {
            policies.iter().flat_map(|item| &item.bindings).collect()
        }
        SemanticDocument::Requirements { requirements, .. } => requirements
            .iter()
            .flat_map(|item| &item.bindings)
            .collect(),
        SemanticDocument::Features { features, .. } => {
            features.iter().flat_map(|item| &item.bindings).collect()
        }
    };
    bindings
        .into_iter()
        .flat_map(|binding| &binding.targets)
        .collect()
}

struct WorkspaceInventory {
    units: Vec<ArtifactUnit>,
    scopes: Vec<InventoryScopeAssessment>,
    checker_evidence: Vec<ResolvedCheckerEvidence>,
}

fn discover_workspace_inventory(workspace: &SpecWorkspace) -> Result<WorkspaceInventory> {
    let profile = workspace
        .config
        .inventory
        .profiles
        .iter()
        .find(|profile| profile.id == workspace.config.inventory.active_profile)
        .ok_or_else(|| anyhow::anyhow!("active inventory profile is not defined"))?;
    let context = InventoryContext {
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
    };
    let discovered = InventoryRegistry::discover(&context, profile)?;
    let mut units = discovered.units;
    let static_incomplete_scopes = discovered.incomplete_scopes;
    let required_scopes = required_external_inventory_scopes(&context, profile, &units)?;
    let mut scopes = static_incomplete_scopes.clone();
    scopes.extend(
        required_scopes
            .iter()
            .map(|required| InventoryScopeAssessment {
                provider: required.provider.clone(),
                scope: required.scope.clone(),
                root: required.root.clone(),
                status: InventoryScopeStatus::Missing,
            }),
    );
    let mut checker_evidence = Vec::new();
    if let Some(external) = &workspace.external_test_inventory {
        let source_files = units
            .iter()
            .filter(|unit| {
                unit.kind == ArtifactUnitKind::File
                    && matches!(unit.adapter.as_str(), "javascript" | "typescript")
            })
            .map(|unit| unit.path.clone())
            .collect::<BTreeSet<_>>();
        let resolved = external.resolve(
            &workspace.root,
            &workspace.config.inventory.active_profile,
            workspace.external_test_inventory_revision.as_deref(),
            &source_files,
            &required_scopes,
            |path| workspace.path_is_excluded(path.as_path()),
        )?;
        scopes = resolved.scopes;
        scopes.extend(static_incomplete_scopes);
        units = merge_inventory_units(units, resolved.units)?;
        validate_checker_evidence(&units, &resolved.checker_evidence)?;
        checker_evidence = resolved.checker_evidence;
    }
    let active_files = units
        .iter()
        .filter(|unit| unit.kind == ArtifactUnitKind::File)
        .map(|unit| (unit.adapter.clone(), unit.path.clone()))
        .collect::<BTreeSet<_>>();
    let mut requested_markers = BTreeMap::<(String, RepoPath), BTreeSet<String>>::new();
    for loaded in &workspace.documents {
        for target in semantic_targets(&loaded.document) {
            if let Selector::Marker { value } = &target.selector {
                requested_markers
                    .entry((target.adapter.clone(), target.path.clone()))
                    .or_default()
                    .insert(value.clone());
            }
        }
    }
    for ((adapter, path), markers) in requested_markers {
        // A marker is resolvable only inside a file already admitted by the
        // active provider/profile. Explicit refs do not bypass inventory
        // boundaries or exclusions. HTML markers are discovered by their
        // language-specific provider.
        if adapter == "html" || !active_files.contains(&(adapter.clone(), path.clone())) {
            continue;
        }
        units.extend(explicit_marker_units(&context, &adapter, &path, &markers)?);
    }
    scopes.sort();
    scopes.dedup();
    Ok(WorkspaceInventory {
        units,
        scopes,
        checker_evidence,
    })
}

/// Merge provider output by canonical artifact identity. A path and an
/// optional native-test payload are not an identity: several distinct
/// checkers may live in one manifest, and a checker is not the manifest file.
fn merge_inventory_units(
    existing: Vec<ArtifactUnit>,
    external: Vec<ArtifactUnit>,
) -> Result<Vec<ArtifactUnit>> {
    let mut by_identity = BTreeMap::<String, ArtifactUnit>::new();
    for unit in existing {
        if let Some(previous) = by_identity.insert(unit.identity.clone(), unit.clone())
            && previous != unit
        {
            bail!(
                "inventory providers disagree on artifact identity {}",
                unit.identity
            );
        }
    }
    for unit in external {
        if let Some(previous) = by_identity.get(&unit.identity)
            && (previous.kind != unit.kind || previous.native_test != unit.native_test)
        {
            bail!(
                "external inventory identity {} conflicts with an existing artifact identity",
                unit.identity
            );
        }
        // External native discovery is authoritative for exact identity and
        // applicability. It may replace a static alias with richer metadata.
        by_identity.insert(unit.identity.clone(), unit);
    }
    Ok(by_identity.into_values().collect())
}

fn validate_checker_evidence(
    units: &[ArtifactUnit],
    checkers: &[ResolvedCheckerEvidence],
) -> Result<()> {
    let mut identities = BTreeSet::new();
    for checker in checkers {
        if !identities.insert(checker.identity.as_str()) {
            bail!(
                "external checker evidence repeats identity {}",
                checker.identity
            );
        }
        let expected_identity = format!(
            "declared:{}::check::{}",
            checker.manifest.to_string_lossy(),
            checker.task
        );
        if checker.identity != expected_identity
            || !units.iter().any(|unit| {
                unit.identity == checker.identity
                    && unit.path == checker.manifest
                    && unit.kind == ArtifactUnitKind::Checker
                    && unit.adapter == "declared"
            })
        {
            bail!(
                "external checker evidence does not resolve to its exact registered task identity {}",
                checker.identity
            );
        }
        match checker.entrypoint_relation {
            CheckerEntrypointRelation::ManifestDirectScript
            | CheckerEntrypointRelation::ExternalCollector => {}
        }
        let entrypoint = &checker.entrypoint;
        let matches = units
            .iter()
            .filter(|unit| {
                unit.adapter == entrypoint.adapter
                    && unit.path == entrypoint.path
                    && unit.reachability == ArtifactReachability::Active
                    && artifact_unit_matches_selector(unit, &entrypoint.selector)
            })
            .count();
        if matches != 1 {
            bail!(
                "external checker source entrypoint {}#{} resolves to {matches} active artifacts; exactly one is required",
                entrypoint.path.to_string_lossy(),
                selector_kind(&entrypoint.selector).as_str(),
            );
        }
    }
    Ok(())
}

fn parse_spec_document(source: &str, path: &Path) -> Result<AuthoringDocument> {
    if declared_schema(source).is_some() {
        return Err(frontend_error(FrontendDiagnostic::error(
            "MITASE-AUTHORING-001",
            "per-document schema and legacy authoring shapes are not accepted in authoring v3",
            path.to_string_lossy(),
        ).with_span(schema_span(source).0, schema_span(source).1, schema_span(source).0, schema_span(source).1 + 1)
         .with_candidates([AUTHORING_SCHEMA.to_string()])
         .with_help("rewrite the document using typed root collections such as requirements and features")));
    }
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
            .with_help("fix the YAML and use typed ID-keyed collections"),
        )
    })?;
    Ok(authoring)
}

fn split_semantic_documents(
    semantic: Vec<SemanticDocument>,
    origins: &BTreeMap<String, (PathBuf, String)>,
) -> Vec<LoadedDocument> {
    let mut result = Vec::new();
    let mut measured_paths = BTreeSet::new();
    let mut add = |path: PathBuf, source: String, document: SemanticDocument| {
        let metrics = if measured_paths.insert(path.clone()) {
            AuthoringMetrics::from_source(&source)
        } else {
            AuthoringMetrics { nonblank_lines: 0 }
        };
        result.push(LoadedDocument {
            path,
            document,
            authoring_metrics: metrics,
        });
    };
    for document in semantic {
        match document {
            SemanticDocument::Philosophies {
                namespace,
                category,
                philosophies,
            } => {
                for item in philosophies {
                    let Some((path, source)) = origins.get(&item.id.to_string()) else {
                        continue;
                    };
                    add(
                        path.clone(),
                        source.clone(),
                        SemanticDocument::Philosophies {
                            namespace: namespace.clone(),
                            category: category.clone(),
                            philosophies: vec![item],
                        },
                    );
                }
            }
            SemanticDocument::Policies {
                namespace,
                category,
                policies,
            } => {
                for item in policies {
                    let Some((path, source)) = origins.get(&item.id.to_string()) else {
                        continue;
                    };
                    add(
                        path.clone(),
                        source.clone(),
                        SemanticDocument::Policies {
                            namespace: namespace.clone(),
                            category: category.clone(),
                            policies: vec![item],
                        },
                    );
                }
            }
            SemanticDocument::Requirements {
                namespace,
                category,
                requirements,
            } => {
                for item in requirements {
                    let Some((path, source)) = origins.get(&item.id.to_string()) else {
                        continue;
                    };
                    add(
                        path.clone(),
                        source.clone(),
                        SemanticDocument::Requirements {
                            namespace: namespace.clone(),
                            category: category.clone(),
                            requirements: vec![item],
                        },
                    );
                }
            }
            SemanticDocument::Features {
                namespace,
                category,
                features,
            } => {
                for item in features {
                    let direct_origin = item
                        .bindings
                        .iter()
                        .flat_map(|binding| &binding.targets)
                        .flat_map(|target| &target.claims)
                        .find_map(|claim| match claim {
                            TargetClaim::Satisfies { criterion } => {
                                origins.get(&criterion.item.to_string())
                            }
                            _ => None,
                        });
                    let origin = origins.get(&item.id.to_string()).or(direct_origin);
                    let Some((path, source)) = origin else {
                        continue;
                    };
                    add(
                        path.clone(),
                        source.clone(),
                        SemanticDocument::Features {
                            namespace: namespace.clone(),
                            category: category.clone(),
                            features: vec![item],
                        },
                    );
                }
            }
        }
    }
    result
}

fn frontend_error(diagnostic: FrontendDiagnostic) -> anyhow::Error {
    anyhow::Error::new(FrontendDiagnosticError { diagnostic })
}

fn load_native_test_audit(
    root: &Path,
    configured_path: Option<&RepoPath>,
) -> Result<Option<LoadedNativeTestAudit>> {
    let Some(configured_path) = configured_path else {
        return Ok(None);
    };
    let root = root.canonicalize()?;
    let path = root.join(configured_path.as_path());
    let canonical_path = path.canonicalize().map_err(|error| {
        frontend_error(native_test_audit_diagnostic(
            &path,
            &format!("could not read the configured audit manifest: {error}"),
        ))
    })?;
    if !canonical_path.starts_with(&root) {
        return Err(frontend_error(native_test_audit_diagnostic(
            &path,
            "the configured audit manifest resolves outside the workspace",
        )));
    }
    let source = fs::read_to_string(&canonical_path).map_err(|error| {
        frontend_error(native_test_audit_diagnostic(
            &canonical_path,
            &format!("could not read the configured audit manifest: {error}"),
        ))
    })?;
    let manifest = serde_yaml::from_str::<NativeTestAuditManifest>(&source).map_err(|error| {
        frontend_error(native_test_audit_diagnostic(
            &canonical_path,
            &format!("native test audit manifest is invalid: {error}"),
        ))
    })?;
    if manifest.schema != NATIVE_TEST_AUDIT_SCHEMA {
        return Err(frontend_error(native_test_audit_diagnostic(
            &canonical_path,
            &format!(
                "native test audit schema must be {NATIVE_TEST_AUDIT_SCHEMA}, got {}",
                manifest.schema
            ),
        )));
    }
    Ok(Some(LoadedNativeTestAudit {
        manifest,
        canonical_path,
    }))
}

fn native_test_audit_diagnostic(path: &Path, message: &str) -> FrontendDiagnostic {
    FrontendDiagnostic::error("MITASE-TEST-003", message, path.to_string_lossy())
        .with_span(1, 1, 1, 1)
        .with_help("fix the configured native test audit manifest or remove its configuration")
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
    .with_help("fix mitase.yaml and keep its schema set to mitase/config/v2")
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
        mitase_authoring::NormalizationError::Invalid { message } => (
            "MITASE-AUTHORING-004",
            Vec::new(),
            "correct the invalid semantic field or exact reference".into(),
            message.as_str(),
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

impl SpecIndex {
    pub fn build(workspace: &SpecWorkspace) -> Result<Self> {
        Self::build_with_inventory(workspace, None)
    }

    fn build_with_inventory(
        workspace: &SpecWorkspace,
        inventory: Option<Result<Vec<ArtifactUnit>>>,
    ) -> Result<Self> {
        let mut out = Self {
            native_test_audit: workspace.native_test_audit.clone(),
            inventory_profile_ids: workspace
                .config
                .inventory
                .profiles
                .iter()
                .map(|profile| profile.id.clone())
                .collect(),
            active_inventory_profile: workspace.config.inventory.active_profile.clone(),
            ..Self::default()
        };
        let mut ids = BTreeSet::new();
        let profile_ids = workspace
            .config
            .inventory
            .profiles
            .iter()
            .map(|profile| profile.id.as_str())
            .collect::<BTreeSet<_>>();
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
                            for profile in &criterion.when {
                                if !profile_ids.contains(profile.as_str()) {
                                    bail!(
                                        "criterion {}#criterion.{} references unknown inventory profile {profile}",
                                        item.id,
                                        criterion.id
                                    );
                                }
                            }
                            let anchor = out.insert(
                                item.id.clone(),
                                LocalAnchorKind::Criterion,
                                criterion.id.clone(),
                                AnchorValue::Criterion(criterion.clone()),
                            )?;
                            out.criterion_status
                                .insert(anchor.clone(), criterion.status);
                            out.criterion_applicability.insert(
                                anchor.clone(),
                                criterion.when.is_empty()
                                    || criterion.when.iter().any(|profile| {
                                        profile == &workspace.config.inventory.active_profile
                                    }),
                            );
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
                        out.feature_items.insert(item.id.clone());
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
                        (BindingRole::Verification, TargetClaim::Verifies { proof }) => out
                            .criteria_to_verifications
                            .entry(proof.criterion.clone())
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
        let inventory = match inventory {
            Some(inventory) => inventory.map(|units| WorkspaceInventory {
                units,
                scopes: Vec::new(),
                checker_evidence: Vec::new(),
            }),
            None => discover_workspace_inventory(workspace),
        };
        match inventory {
            Ok(inventory) => {
                out.artifact_units = inventory.units;
                out.inventory_scopes = inventory.scopes;
                out.checker_evidence = inventory.checker_evidence;
            }
            Err(error) => out.inventory_error = Some(format!("{error:#}")),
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
                let current_target = target.lifecycle != ArtifactTargetLifecycle::Absent;
                let target_ref = BoundTargetRef {
                    binding: binding_anchor.clone(),
                    target_id: target.id.clone(),
                };
                let matching_units =
                    artifact_units_for_target(units_by_path.get(&target.path), target);
                let mut active_matches = matching_units
                    .iter()
                    .filter(|unit| matches!(unit.reachability, ArtifactReachability::Active))
                    .copied();
                let active_unit = active_matches.next();
                let active_is_unique = active_unit.is_some() && active_matches.next().is_none();
                let mut conditional_matches = matching_units
                    .iter()
                    .filter(|unit| {
                        matches!(unit.reachability, ArtifactReachability::Conditional { .. })
                    })
                    .copied();
                let conditional_unit = conditional_matches.next();
                let conditional_is_unique =
                    conditional_unit.is_some() && conditional_matches.next().is_none();
                // Index the same active identity that the canonical resolver
                // sees for the configured profile. Conditional alternatives
                // must not make a unique active target disappear from the
                // current graph. With no active match, a single conditional
                // identity remains unknown evidence rather than invalid.
                let resolved_unit = if active_is_unique {
                    active_unit.map(|unit| (unit, true))
                } else if active_unit.is_none() && conditional_is_unique {
                    conditional_unit.map(|unit| (unit, false))
                } else {
                    None
                };
                if let Some((unit, is_active)) = resolved_unit {
                    let identity = &unit.identity;
                    out.all_target_to_artifact
                        .insert(target_ref.clone(), identity.clone());
                    if !is_active {
                        out.conditional_target_to_artifact
                            .insert(target_ref.clone(), identity.clone());
                    }
                    if active_binding && current_target && is_active {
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
                if active_is_unique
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
                    let identity = &active_unit.expect("one active match").identity;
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
                        (BindingRole::Verification, TargetClaim::Verifies { proof }) => {
                            out.all_criteria_to_verification_targets
                                .entry(proof.criterion.clone())
                                .or_default()
                                .push(target_ref.clone());
                            out.all_proofs_to_verification_targets
                                .entry(proof.clone())
                                .or_default()
                                .push(target_ref.clone());
                            if active_binding
                                && current_verification_target_refs.contains(&target_ref)
                            {
                                out.criteria_to_verification_targets
                                    .entry(proof.criterion.clone())
                                    .or_default()
                                    .push(target_ref.clone());
                                out.proofs_to_verification_targets
                                    .entry(proof.clone())
                                    .or_default()
                                    .push(target_ref.clone());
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
                let matches = out
                    .artifact_units
                    .iter()
                    .filter(|unit| scope_matches(scope, unit))
                    .collect::<Vec<_>>();
                let limit = workspace.config.validation.limits.max_ownership_scope_units;
                if matches.len() > limit {
                    out.ownership_scope_limits.push(OwnershipScopeLimit {
                        binding: binding_anchor.clone(),
                        scope_id: scope.id.clone(),
                        matched_units: matches.len(),
                        limit,
                    });
                    continue;
                }
                for unit in matches {
                    let same_feature_already_owns = out
                        .artifact_owners
                        .get(&unit.identity)
                        .is_some_and(|owners| {
                            owners.iter().any(|owner| {
                                out.feature_items.contains(&owner.binding.item)
                                    && owner.binding.item == binding_anchor.item
                            })
                        });
                    // Relations inside one Feature derive one canonical owner.
                    // A different Feature's exact or scoped ownership remains
                    // visible so validation can report the conflict.
                    if same_feature_already_owns {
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
            .chain(out.proofs_to_verification_targets.values_mut())
        {
            values.retain(|reference| current_target_refs.contains(reference));
        }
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
        out.ownership_conflicts = out
            .artifact_owners
            .iter()
            .filter_map(|(identity, owners)| {
                let feature_owners = owners
                    .iter()
                    .filter(|owner| out.feature_items.contains(&owner.binding.item))
                    .cloned()
                    .collect::<Vec<_>>();
                let feature_ids = feature_owners
                    .iter()
                    .map(|owner| owner.binding.item.clone())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect::<Vec<_>>();
                (feature_ids.len() > 1).then(|| OwnershipConflict {
                    identity: identity.clone(),
                    owners: feature_owners,
                    feature_ids,
                })
            })
            .collect();
        for values in out
            .criteria_to_implementation_targets
            .values_mut()
            .chain(out.criteria_to_verification_targets.values_mut())
            .chain(out.proofs_to_verification_targets.values_mut())
            .chain(out.all_criteria_to_implementation_targets.values_mut())
            .chain(out.all_criteria_to_verification_targets.values_mut())
            .chain(out.all_proofs_to_verification_targets.values_mut())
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

    pub fn criterion_is_current(&self, anchor: &SpecAnchor) -> bool {
        self.criterion_status.get(anchor) == Some(&ItemStatus::Implemented)
            && self.criterion_applies_to_profile(anchor)
    }

    pub fn criterion_applies_to_profile(&self, anchor: &SpecAnchor) -> bool {
        self.criterion_applicability
            .get(anchor)
            .copied()
            .unwrap_or(true)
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

fn artifact_units_for_target<'a>(
    units: Option<&'a Vec<&'a ArtifactUnit>>,
    target: &ArtifactTarget,
) -> Vec<&'a ArtifactUnit> {
    units
        .into_iter()
        .flatten()
        .filter(|unit| {
            if unit.adapter != target.adapter || unit.path != target.path {
                return false;
            }
            artifact_unit_matches_selector(unit, &target.selector)
        })
        .copied()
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
        Selector::Test { name, qualifiers } => {
            unit.kind == ArtifactUnitKind::Symbol
                && unit.exposure == mitase_inventory::ArtifactExposure::Test
                && unit.native_test.as_ref().is_some_and(|native| {
                    native.name == *name
                        && (qualifiers.suite.is_empty() || native.suite == qualifiers.suite)
                        && (qualifiers.project.is_none() || native.project == qualifiers.project)
                        && (qualifiers.harness.is_none()
                            || native.harness.as_deref() == qualifiers.harness.as_deref())
                        && (qualifiers.runner.is_none()
                            || native.provider == qualifiers.runner.as_deref().unwrap_or_default())
                        && (qualifiers.line.is_none()
                            || unit.span.line_start == qualifiers.line.unwrap_or_default())
                })
        }
        Selector::Check { name } => {
            unit.kind == ArtifactUnitKind::Checker
                && identity
                    .strip_prefix("check::")
                    .is_some_and(|identity| identity == name)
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
    Check,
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
            Self::Check => "check",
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
        Selector::Check { .. } => SelectorKind::Check,
        Selector::Operation { .. } => SelectorKind::Operation,
        Selector::Heading { .. } => SelectorKind::Heading,
        Selector::JsonPointer { .. } => SelectorKind::JsonPointer,
        Selector::Marker { .. } => SelectorKind::Marker,
    }
}

const FILE_SELECTORS: &[SelectorKind] = &[SelectorKind::File, SelectorKind::Marker];
const DECLARED_SELECTORS: &[SelectorKind] = &[
    SelectorKind::File,
    SelectorKind::Marker,
    SelectorKind::Check,
];
const SYMBOL_SELECTORS: &[SelectorKind] = &[
    SelectorKind::File,
    SelectorKind::Symbol,
    SelectorKind::Marker,
];
const TEST_SELECTORS: &[SelectorKind] = &[
    SelectorKind::File,
    SelectorKind::Symbol,
    SelectorKind::Test,
    SelectorKind::Marker,
];
const MARKDOWN_SELECTORS: &[SelectorKind] = &[
    SelectorKind::File,
    SelectorKind::Heading,
    SelectorKind::Marker,
];
const OPENAPI_SELECTORS: &[SelectorKind] = &[
    SelectorKind::File,
    SelectorKind::Operation,
    SelectorKind::Marker,
];
const STRUCTURED_SELECTORS: &[SelectorKind] = &[
    SelectorKind::File,
    SelectorKind::JsonPointer,
    SelectorKind::Marker,
];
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
        "declared" => DECLARED_SELECTORS,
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
    if unit.native_test.is_some() || unit.kind == ArtifactUnitKind::Checker {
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
        return resolve_inventory_span(unit, &bytes);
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
                } else if let Some(test) = &unit.native_test {
                    vec![test.name.clone()]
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
        provider: None,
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

fn resolve_inventory_span(unit: &ArtifactUnit, bytes: &[u8]) -> ArtifactResolution {
    if unit.span.byte_start > bytes.len() || unit.span.byte_end > bytes.len() {
        return ArtifactResolution::Unresolved(failure_for_unit(
            unit,
            "inventory span no longer matches the current source; reload the workspace".into(),
            vec![],
        ));
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            return ArtifactResolution::Unresolved(failure_for_unit(
                unit,
                format!("inventory target source is not UTF-8: {error}"),
                vec![],
            ));
        }
    };
    let start = unit.span.byte_start;
    let end = unit.span.byte_end.max(start);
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
    if hash_bytes(excerpt.as_bytes()) != unit.digest {
        return ArtifactResolution::Unresolved(failure_for_unit(
            unit,
            "inventory span no longer matches the current source; reload the workspace".into(),
            vec![],
        ));
    }
    ArtifactResolution::Resolved(ResolvedTarget {
        identity: unit.identity.clone(),
        path: unit.path.as_path().to_path_buf(),
        description: format!("semantic artifact {}", unit.identity),
        symbols: if let Some(test) = &unit.native_test {
            vec![test.name.clone()]
        } else {
            vec![
                unit.identity
                    .rsplit("::")
                    .next()
                    .unwrap_or(&unit.identity)
                    .into(),
            ]
        },
        content_hash: hash_bytes(bytes),
        bytes: bytes.len(),
        byte_start: start,
        byte_end: end,
        line_start: unit.span.line_start,
        line_end: unit.span.line_end,
        excerpt: excerpt.into(),
        excerpt_hash: hash_bytes(excerpt.as_bytes()),
    })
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
        provider: None,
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

/// Resolve a batch in input order against the identities and source ranges
/// already established by the canonical inventory.
pub fn map_target_resolutions<T>(
    workspace: &SpecWorkspace,
    targets: &[&ArtifactTarget],
    units: &[ArtifactUnit],
    mut map: impl FnMut(ArtifactResolution) -> T,
) -> Vec<T> {
    let mut results = (0..targets.len()).map(|_| None).collect::<Vec<_>>();
    let units_by_path = inventory_units_by_path(units);
    let mut exact_groups = BTreeMap::<RepoPath, Vec<(usize, &ArtifactUnit)>>::new();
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
            Ok(unit) if unit.native_test.is_some() || unit.kind == ArtifactUnitKind::Checker => {
                exact_groups
                    .entry(unit.path.clone())
                    .or_default()
                    .push((position, unit));
            }
            Ok(unit) => results[position] = Some(map(resolve_artifact_unit(workspace, unit))),
            Err(resolution) => results[position] = Some(map(*resolution)),
        }
    }
    for (path, group) in exact_groups {
        let content = workspace.read_bytes(&workspace.root.join(path.as_path()));
        for (position, unit) in group {
            let resolution = match &content {
                Ok(bytes) => resolve_inventory_span(unit, bytes),
                Err(error) => ArtifactResolution::Unresolved(failure_for_unit(
                    unit,
                    format!("read inventory target source: {error}"),
                    vec![],
                )),
            };
            results[position] = Some(map(resolution));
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
    let units = units.collect::<Vec<_>>();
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
        && !matches!(&target.selector, Selector::Check { .. })
    {
        return Err(Box::new(ArtifactResolution::Unsupported(failure(
            target,
            format!("adapter {} is disabled", target.adapter),
            vec![],
        ))));
    }
    let canonical_root = match workspace.root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            return Err(Box::new(ArtifactResolution::Unresolved(failure(
                target,
                format!("workspace root could not be canonicalized: {error}"),
                vec![],
            ))));
        }
    };
    if let Ok(canonical_path) = workspace.root.join(target.path.as_path()).canonicalize()
        && !canonical_path.starts_with(&canonical_root)
    {
        return Err(Box::new(ArtifactResolution::Unsupported(failure(
            target,
            "target path escapes workspace through a symlink".into(),
            vec![],
        ))));
    }
    if target.provider.is_some() {
        let provider_candidates = units
            .iter()
            .filter(|unit| {
                unit.path == target.path
                    && matches!(
                        unit.reachability,
                        mitase_inventory::ArtifactReachability::Active
                    )
                    && artifact_unit_matches_selector(unit, &target.selector)
            })
            .count();
        if provider_candidates <= 1 {
            return Err(Box::new(ArtifactResolution::Unresolved(failure(
                target,
                "provider qualifier does not disambiguate this artifact".into(),
                vec![],
            ))));
        }
    }
    if let Selector::Test { name, qualifiers } = &target.selector
        && (!qualifiers.suite.is_empty()
            || qualifiers.project.is_some()
            || qualifiers.harness.is_some()
            || qualifiers.runner.is_some()
            || qualifiers.line.is_some())
    {
        let unqualified = Selector::Test {
            name: name.clone(),
            qualifiers: Default::default(),
        };
        let candidates = units
            .iter()
            .filter(|unit| {
                unit.adapter == target.adapter
                    && unit.path == target.path
                    && matches!(
                        unit.reachability,
                        mitase_inventory::ArtifactReachability::Active
                    )
                    && artifact_unit_matches_selector(unit, &unqualified)
            })
            .count();
        if candidates <= 1 {
            return Err(Box::new(ArtifactResolution::Unresolved(failure(
                target,
                "native test qualifier does not disambiguate this test".into(),
                vec![],
            ))));
        }
    }
    let matches = units
        .into_iter()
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

fn resolve_target_from_content(
    target: &ArtifactTarget,
    content: Vec<u8>,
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
            Selector::Test { .. } | Selector::Check { .. } => {
                bail!("native test and checker selectors must resolve from the canonical inventory")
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
                let matches = marker_matches(&target.adapter, &text, value);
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
        ArtifactUnitKind::Checker => SelectorKind::Check,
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
        Selector::Test { name, .. } => format!("test {name} not found"),
        Selector::Check { name } => format!("trusted checker {name} not found"),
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
        Selector::Test { name, .. } => format!("test {name}"),
        Selector::Check { name } => format!("trusted checker {name}"),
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
        Selector::Test { name, .. } => format!("{}:{path}::test::{name}", target.adapter),
        Selector::Check { name } => format!("{}:{path}::check::{name}", target.adapter),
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
            let occurrence = marker_matches(&target.adapter, text, value)
                .into_iter()
                .find(|(start, _, _)| *start == byte_start)
                .map(|(_, _, occurrence)| occurrence)
                .unwrap_or(0);
            format!("{}:{path}::marker::{value}@{occurrence}", target.adapter)
        }
    }
}

fn marker_matches(adapter: &str, text: &str, value: &str) -> Vec<(usize, usize, usize)> {
    if adapter == "html" {
        return html_marker_matches(text, value);
    }
    if value.is_empty() {
        return Vec::new();
    }
    literal_marker_spans(text, value)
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
    use mitase_inventory::ExternalCheckerEntrypoint;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn inventory_merge_keeps_manifest_and_all_checker_identities() {
        let manifest = RepoPath::new("mise.toml").unwrap();
        let unit = |identity: &str, kind: ArtifactUnitKind| ArtifactUnit {
            adapter: "declared".into(),
            path: manifest.clone(),
            identity: identity.into(),
            kind,
            exposure: mitase_inventory::ArtifactExposure::Support,
            reachability: ArtifactReachability::Active,
            span: mitase_inventory::SourceSpan {
                byte_start: 0,
                byte_end: 0,
                line_start: 1,
                line_end: 1,
            },
            digest: "sha256:fixture".into(),
            structural_digest: "sha256:fixture".into(),
            native_test: None,
            native_test_applicability: None,
        };
        let merged = merge_inventory_units(
            vec![unit("declared:mise.toml", ArtifactUnitKind::File)],
            vec![
                unit(
                    "declared:mise.toml::check::check:wasm:parity",
                    ArtifactUnitKind::Checker,
                ),
                unit(
                    "declared:mise.toml::check::check:cli:compatibility",
                    ArtifactUnitKind::Checker,
                ),
            ],
        )
        .unwrap();

        assert_eq!(merged.len(), 3);
        assert_eq!(
            merged
                .iter()
                .filter(|unit| unit.kind == ArtifactUnitKind::Checker)
                .count(),
            2
        );
        assert!(
            merged
                .iter()
                .any(|unit| unit.kind == ArtifactUnitKind::File)
        );
    }

    #[test]
    fn checker_entrypoint_requires_one_active_exact_source_identity() {
        let path = RepoPath::new("tools/check.ts").unwrap();
        let entrypoint = ExternalCheckerEntrypoint {
            adapter: "typescript".into(),
            path: path.clone(),
            selector: Selector::Symbol {
                name: "verify".into(),
            },
        };
        let unit = |suffix: &str, reachability| ArtifactUnit {
            adapter: "typescript".into(),
            path: path.clone(),
            identity: format!("typescript:tools/check.ts::{suffix}"),
            kind: ArtifactUnitKind::Symbol,
            exposure: mitase_inventory::ArtifactExposure::Support,
            reachability,
            span: mitase_inventory::SourceSpan {
                byte_start: 0,
                byte_end: 1,
                line_start: 1,
                line_end: 1,
            },
            digest: "sha256:fixture".into(),
            structural_digest: "sha256:fixture".into(),
            native_test: None,
            native_test_applicability: None,
        };
        let exact = unit("verify", ArtifactReachability::Active);
        let checker = ResolvedCheckerEvidence {
            identity: "declared:mise.toml::check::check:verify".into(),
            manifest: RepoPath::new("mise.toml").unwrap(),
            task: "check:verify".into(),
            entrypoint: entrypoint.clone(),
            task_registration: mitase_inventory::CheckerTaskRegistration::MiseManifest,
            entrypoint_relation: CheckerEntrypointRelation::ExternalCollector,
        };
        let checker_unit = ArtifactUnit {
            adapter: "declared".into(),
            path: RepoPath::new("mise.toml").unwrap(),
            identity: checker.identity.clone(),
            kind: ArtifactUnitKind::Checker,
            exposure: mitase_inventory::ArtifactExposure::Support,
            reachability: ArtifactReachability::Active,
            span: mitase_inventory::SourceSpan {
                byte_start: 0,
                byte_end: 1,
                line_start: 1,
                line_end: 1,
            },
            digest: "sha256:fixture".into(),
            structural_digest: "sha256:fixture".into(),
            native_test: None,
            native_test_applicability: None,
        };

        assert!(
            validate_checker_evidence(&[exact.clone(), checker_unit.clone()], &[checker.clone()])
                .is_ok()
        );
        assert!(validate_checker_evidence(&[], &[checker.clone()]).is_err());
        let ambiguous = [
            unit("module_a::verify", ArtifactReachability::Active),
            unit("module_b::verify", ArtifactReachability::Active),
        ];
        assert!(
            validate_checker_evidence(
                &[
                    checker_unit.clone(),
                    ambiguous[0].clone(),
                    ambiguous[1].clone()
                ],
                &[checker.clone()]
            )
            .is_err()
        );
        let inactive = unit("verify", ArtifactReachability::Inactive);
        assert!(validate_checker_evidence(&[checker_unit, inactive], &[checker]).is_err());
    }

    fn target(adapter: &str, path: &str, selector: Selector) -> mitase_spec_model::ArtifactTarget {
        mitase_spec_model::ArtifactTarget {
            id: "doc".into(),
            adapter: adapter.into(),
            path: RepoPath::new(path).expect("path"),
            selector,
            provider: None,
            lifecycle: mitase_spec_model::ArtifactTargetLifecycle::Present,
            claims: vec![],
        }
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
    fn one_authored_graph_can_be_projected_through_every_configured_profile() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers: { rust: { roots: [src/default.rs] } }\n",
                "    - id: alternate\n",
                "      providers: { rust: { roots: [src/alternate.rs] } }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("src/default.rs"),
            "pub fn default_behavior() {}\n",
        )
        .expect("default source");
        fs::write(
            tempdir.path().join("src/alternate.rs"),
            "pub fn alternate_behavior() {}\n",
        )
        .expect("alternate source");
        fs::write(
            tempdir.path().join("docs/mitase/profile.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-PROFILE-001:\n",
                "    statement: Alternate deployments preserve this behavior.\n",
                "    when: [alternate]\n",
                "    implements: src/alternate.rs#symbol=alternate_behavior\n",
            ),
        )
        .expect("specification");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let default_index = workspace.index().expect("active index");
        let alternate = workspace
            .for_inventory_profile("alternate")
            .expect("alternate profile");
        let alternate_index = alternate.index().expect("alternate index");
        let criterion: SpecAnchor = "REQ-PROFILE-001#criterion.default".parse().unwrap();

        assert!(!default_index.criterion_applies_to_profile(&criterion));
        assert!(!default_index.criterion_is_current(&criterion));
        assert!(alternate_index.criterion_applies_to_profile(&criterion));
        assert!(alternate_index.criterion_is_current(&criterion));
        assert!(
            default_index
                .artifact_units
                .iter()
                .all(|unit| unit.path.to_string_lossy() != "src/alternate.rs")
        );
        assert!(
            alternate_index
                .artifact_units
                .iter()
                .any(|unit| unit.path.to_string_lossy() == "src/alternate.rs")
        );
        assert_eq!(
            workspace
                .inventory_profile_workspaces()
                .expect("all profiles")
                .iter()
                .map(|workspace| workspace.config.inventory.active_profile.as_str())
                .collect::<Vec<_>>(),
            ["alternate", "default"]
        );
        assert_eq!(workspace.documents.len(), alternate.documents.len());
    }

    #[test]
    fn openapi_operation_span_accepts_crlf_line_endings() {
        let openapi = "paths:\r\n  /sessions:\r\n    post:\r\n      responses: {}\r\n";
        let (_, _, _, _, excerpt) = openapi_operation_span(openapi, "post", "/sessions").unwrap();
        assert!(excerpt.contains("post:"));
    }

    #[test]
    fn inventory_resolves_json_openapi_operations_to_exact_source_spans() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        openapi: { roots: [openapi.json] }\n",
            ),
        )
        .expect("config");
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
        fs::write(tempdir.path().join("openapi.json"), source).expect("OpenAPI JSON");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let target = target(
            "openapi",
            "openapi.json",
            Selector::Operation {
                method: "GET".into(),
                path: "/users/~current".into(),
            },
        );
        let resolution =
            resolve_target_against_inventory(&workspace, &target, &index.artifact_units);
        let resolved = resolution.resolved().expect("exact JSON operation");
        assert!(resolved.excerpt.contains("current"));
        assert!(!resolved.excerpt.contains("other method"));
        assert!(!resolved.excerpt.contains("other path"));
        assert_eq!(resolved.line_start, 4);
        assert_eq!(resolved.line_end, 4);
    }

    #[test]
    fn selector_support_matrix_is_explicit() {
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
                qualifiers: Default::default(),
            }
        ));
        assert!(!selector_supports_adapter(
            "markdown",
            &Selector::Test {
                name: "keyword-first".into(),
                qualifiers: Default::default(),
            }
        ));
    }

    #[test]
    fn batch_resolution_preserves_single_target_results_and_source_changes() {
        let temp = tempdir().unwrap();
        fs::create_dir_all(temp.path().join("docs/mitase")).unwrap();
        fs::write(
            temp.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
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
        let tsx = concat!(
            "import { describe, it } from 'vitest';\n",
            "it('日本語', () => { const view = <main />; });\n",
            "describe('first', () => { it('duplicate', () => {}); });\n",
            "describe('second', () => { it('duplicate', () => {}); });\n",
        );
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
                    qualifiers: Default::default(),
                },
            ),
            target(
                "rust",
                "native.rs",
                Selector::Test {
                    name: "suite::first".into(),
                    qualifiers: Default::default(),
                },
            ),
            target(
                "typescript",
                "native.test.tsx",
                Selector::Test {
                    name: "duplicate".into(),
                    qualifiers: Default::default(),
                },
            ),
            target(
                "rust",
                "native.rs",
                Selector::Test {
                    name: "second".into(),
                    qualifiers: Default::default(),
                },
            ),
            target(
                "rust",
                "native.rs",
                Selector::Test {
                    name: "missing".into(),
                    qualifiers: Default::default(),
                },
            ),
            target(
                "markdown",
                "native.rs",
                Selector::Test {
                    name: "second".into(),
                    qualifiers: Default::default(),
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
        assert!(
            matches!(results[0], ArtifactResolution::Resolved(_)),
            "{:?}",
            results[0]
        );
        assert!(
            matches!(results[1], ArtifactResolution::Resolved(_)),
            "{:?}",
            results[1]
        );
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
                .filter(|unit| {
                    unit.native_test
                        .as_ref()
                        .is_some_and(|test| test.name == "second")
                })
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
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("src dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        typescript: { roots: [src/search.test.tsx] }\n",
            ),
        )
        .expect("config");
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

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let resolved = resolve_target_against_inventory(
            &workspace,
            &target(
                "typescript",
                "src/search.test.tsx",
                Selector::Test {
                    name: "keyword-first".into(),
                    qualifiers: Default::default(),
                },
            ),
            &index.artifact_units,
        );
        let resolved = resolved.resolved().expect("native test resolves");
        assert_eq!(resolved.symbols, ["keyword-first"]);
        assert!(resolved.excerpt.contains("expect(true).toBe(true)"));

        fs::write(
            tempdir.path().join("src/search.test.tsx"),
            "import { describe, it } from 'vitest';\ndescribe('first', () => { it(\"duplicate\", () => {}); });\ndescribe('second', () => { it(\"duplicate\", () => {}); });\n",
        )
        .expect("duplicate test source");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("updated workspace");
        let index = workspace.index().expect("updated index");
        let ambiguous = resolve_target_against_inventory(
            &workspace,
            &target(
                "typescript",
                "src/search.test.tsx",
                Selector::Test {
                    name: "duplicate".into(),
                    qualifiers: Default::default(),
                },
            ),
            &index.artifact_units,
        );
        assert!(matches!(ambiguous, ArtifactResolution::Ambiguous(_)));

        fs::write(
            tempdir.path().join("src/search.test.tsx"),
            "import { describe, it } from 'vitest';\ndescribe('same', () => {\n  it(\"duplicate\", () => {});\n  it(\"duplicate\", () => {});\n  it(\"keyword-first\", () => {});\n});\n",
        )
        .expect("same-suite duplicate test source");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("same-suite workspace");
        let index = workspace.index().expect("same-suite index");
        let selector = |name: &str, line| Selector::Test {
            name: name.into(),
            qualifiers: mitase_spec_model::TestQualifiers {
                line,
                ..Default::default()
            },
        };
        let exact_resolution = resolve_target_against_inventory(
            &workspace,
            &target(
                "typescript",
                "src/search.test.tsx",
                selector("duplicate", Some(3)),
            ),
            &index.artifact_units,
        );
        let exact = exact_resolution
            .resolved()
            .expect("line qualifier selects one exact declaration");
        assert_eq!(exact.line_start, 3);

        let ambiguous = resolve_target_against_inventory(
            &workspace,
            &target(
                "typescript",
                "src/search.test.tsx",
                selector("duplicate", None),
            ),
            &index.artifact_units,
        );
        assert!(matches!(ambiguous, ArtifactResolution::Ambiguous(_)));
        let missing_line = resolve_target_against_inventory(
            &workspace,
            &target(
                "typescript",
                "src/search.test.tsx",
                selector("duplicate", Some(5)),
            ),
            &index.artifact_units,
        );
        assert!(matches!(missing_line, ArtifactResolution::Unresolved(_)));

        let unnecessary = resolve_target_against_inventory(
            &workspace,
            &target(
                "typescript",
                "src/search.test.tsx",
                selector("keyword-first", Some(5)),
            ),
            &index.artifact_units,
        );
        assert!(matches!(unnecessary, ArtifactResolution::Unresolved(_)));
    }

    #[test]
    fn external_runner_inventory_resolves_dynamic_frameworks_by_exact_identity() {
        let tempdir = tempdir().unwrap();
        fs::create_dir_all(tempdir.path().join("docs/mitase")).unwrap();
        fs::create_dir_all(tempdir.path().join("frontend")).unwrap();
        fs::create_dir_all(tempdir.path().join("scripts")).unwrap();
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n  active_profile: default\n  profiles:\n",
                "    - id: default\n      providers:\n",
                "        typescript: { roots: [frontend, scripts] }\n",
            ),
        )
        .unwrap();
        let source = concat!(
            "describe('save', () => {\n",
            "  it('writes once', () => {});\n",
            "});\n",
        );
        let vitest_config = "export default { test: { globals: true } };\n";
        let playwright_config = "export default { testDir: '.' };\n";
        let mise_manifest =
            "[tasks.\"check:wasm:composition-parity\"]\nrun = \"deno task parity\"\n";
        let checker_source = "export function verify_wasm_parity() { return true; }\n";
        fs::write(tempdir.path().join("frontend/save.test.ts"), source).unwrap();
        fs::write(
            tempdir.path().join("frontend/vitest.config.ts"),
            vitest_config,
        )
        .unwrap();
        fs::write(
            tempdir.path().join("frontend/playwright.config.ts"),
            playwright_config,
        )
        .unwrap();
        fs::write(tempdir.path().join("mise.toml"), mise_manifest).unwrap();
        fs::write(tempdir.path().join("scripts/parity.ts"), checker_source).unwrap();

        let source_path = RepoPath::new("frontend/save.test.ts").unwrap();
        let vitest_path = RepoPath::new("frontend/vitest.config.ts").unwrap();
        let playwright_path = RepoPath::new("frontend/playwright.config.ts").unwrap();
        let mise_path = RepoPath::new("mise.toml").unwrap();
        let checker_source_path = RepoPath::new("scripts/parity.ts").unwrap();
        let source_digest =
            mitase_inventory::inventory_file_digest(source_path.clone(), source.as_bytes());
        let vitest_digest =
            mitase_inventory::inventory_file_digest(vitest_path.clone(), vitest_config.as_bytes());
        let playwright_digest = mitase_inventory::inventory_file_digest(
            playwright_path.clone(),
            playwright_config.as_bytes(),
        );
        let mise_digest =
            mitase_inventory::inventory_file_digest(mise_path.clone(), mise_manifest.as_bytes());
        let checker_source_digest = mitase_inventory::inventory_file_digest(
            checker_source_path.clone(),
            checker_source.as_bytes(),
        );
        let all_inputs = vec![
            source_digest.clone(),
            vitest_digest.clone(),
            playwright_digest.clone(),
            mise_digest.clone(),
            checker_source_digest.clone(),
        ];
        let collection =
            |provider: &str,
             version: &str,
             project: RepoPath,
             project_digest: mitase_inventory::InventoryFileDigest| {
                mitase_inventory::ExternalTestCollection {
                    provider: provider.into(),
                    provider_version: version.into(),
                    scope: project_digest.path.clone(),
                    root: Some(RepoPath::new("frontend").unwrap()),
                    selection: mitase_inventory::InventorySelection::Full,
                    completeness: mitase_inventory::InventoryCompleteness::Complete,
                    source_files: vec![source_digest.clone()],
                    inputs: vec![project_digest],
                    tests: vec![mitase_inventory::ExternalTestRecord {
                        path: source_path.clone(),
                        name: "writes once".into(),
                        suite: vec!["save".into()],
                        project: Some(project),
                        harness: None,
                        location: mitase_inventory::InventoryTestLocation {
                            start_line: 1,
                            end_line: 3,
                        },
                        applicability: mitase_inventory::InventoryTestApplicability::Active,
                    }],
                }
            };
        let inventory = mitase_inventory::ExternalTestInventory {
            schema: mitase_inventory::INVENTORY_SNAPSHOT_SCHEMA.into(),
            snapshots: vec![mitase_inventory::InventorySnapshot {
                revision: "0123456789012345678901234567890123456789".into(),
                profile: "default".into(),
                fingerprint: mitase_inventory::inventory_snapshot_fingerprint(&all_inputs).unwrap(),
                checkers: vec![mitase_inventory::ExternalCheckerCollection {
                    provider: "mise".into(),
                    provider_version: "2026.11".into(),
                    inputs: vec![mise_digest, checker_source_digest],
                    checkers: vec![mitase_inventory::ExternalCheckerRecord {
                        manifest: mise_path,
                        name: "check:wasm:composition-parity".into(),
                        entrypoint: mitase_inventory::ExternalCheckerEntrypoint {
                            adapter: "typescript".into(),
                            path: checker_source_path,
                            selector: Selector::Symbol {
                                name: "verify_wasm_parity".into(),
                            },
                        },
                        location: mitase_inventory::InventoryTestLocation {
                            start_line: 1,
                            end_line: 2,
                        },
                        applicability: mitase_inventory::InventoryTestApplicability::Active,
                    }],
                }],
                collections: vec![
                    collection("vitest", "5.1.1", vitest_path, vitest_digest),
                    collection("playwright", "1.56.0", playwright_path, playwright_digest),
                ],
            }],
        };
        let workspace = SpecWorkspace::load_with_test_inventory(
            tempdir.path(),
            Some(inventory.clone()),
            Some("0123456789012345678901234567890123456789".into()),
        )
        .unwrap();
        let index = workspace.index().unwrap();
        let unqualified = target(
            "typescript",
            "frontend/save.test.ts",
            Selector::Test {
                name: "writes once".into(),
                qualifiers: mitase_spec_model::TestQualifiers {
                    suite: vec!["save".into()],
                    ..Default::default()
                },
            },
        );
        assert!(matches!(
            resolve_target_against_inventory(&workspace, &unqualified, &index.artifact_units),
            ArtifactResolution::Ambiguous(_)
        ));
        let qualified = target(
            "typescript",
            "frontend/save.test.ts",
            Selector::Test {
                name: "writes once".into(),
                qualifiers: mitase_spec_model::TestQualifiers {
                    suite: vec!["save".into()],
                    runner: Some("vitest".into()),
                    ..Default::default()
                },
            },
        );
        let resolved =
            resolve_target_against_inventory(&workspace, &qualified, &index.artifact_units);
        let resolved = resolved.resolved().expect("runner qualifies exact owner");
        assert_eq!(resolved.symbols, ["writes once"]);
        assert!(resolved.excerpt.contains("it('writes once'"));

        let checker = target(
            "declared",
            "mise.toml",
            Selector::Check {
                name: "check:wasm:composition-parity".into(),
            },
        );
        let resolved =
            resolve_target_against_inventory(&workspace, &checker, &index.artifact_units);
        let resolved = resolved.resolved().expect("trusted checker resolves");
        assert_eq!(resolved.path, PathBuf::from("mise.toml"));
        assert!(resolved.excerpt.contains("check:wasm:composition-parity"));

        let mut partial_inventory = inventory;
        partial_inventory.snapshots[0].collections[0].completeness =
            mitase_inventory::InventoryCompleteness::Partial;
        let partial_workspace = SpecWorkspace::load_with_test_inventory(
            tempdir.path(),
            Some(partial_inventory),
            Some("0123456789012345678901234567890123456789".into()),
        )
        .expect("partial evidence remains inspectable");
        let partial_index = partial_workspace.index().unwrap();
        assert_eq!(
            partial_index
                .inventory_scopes
                .iter()
                .find(|scope| scope.provider == "vitest")
                .unwrap()
                .status,
            InventoryScopeStatus::Partial
        );
        assert!(partial_index.assessment_is_partial());
        assert!(partial_index.artifact_units.iter().any(|unit| {
            unit.native_test.is_some()
                && unit.reachability
                    == ArtifactReachability::Conditional {
                        profile: "vitest under frontend:applicability".into(),
                    }
        }));

        let without_external = SpecWorkspace::load(tempdir.path()).unwrap();
        let missing_index = without_external.index().unwrap();
        assert!(missing_index.inventory_scopes.iter().any(|scope| {
            scope.provider == "vitest" && scope.status == InventoryScopeStatus::Missing
        }));
        assert!(missing_index.inventory_scopes.iter().any(|scope| {
            scope.provider == "playwright" && scope.status == InventoryScopeStatus::Missing
        }));
        assert!(missing_index.assessment_is_partial());
    }

    #[test]
    fn custom_cargo_test_harness_marks_the_rust_scope_partial() {
        let tempdir = tempdir().unwrap();
        fs::create_dir_all(tempdir.path().join("docs/mitase")).unwrap();
        fs::create_dir_all(tempdir.path().join("src")).unwrap();
        fs::create_dir_all(tempdir.path().join("tests")).unwrap();
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n  active_profile: default\n  profiles:\n",
                "    - id: default\n      providers: { rust: { mode: test } }\n",
            ),
        )
        .unwrap();
        fs::write(
            tempdir.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"workspace-custom-harness\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
                "[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n",
            ),
        )
        .unwrap();
        fs::write(tempdir.path().join("src/lib.rs"), "pub fn api() {}\n").unwrap();
        fs::write(
            tempdir.path().join("tests/custom.rs"),
            "#[test]\nfn custom_test() {}\n",
        )
        .unwrap();

        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        assert!(index.assessment_is_partial());
        assert!(index.inventory_scopes.iter().any(|scope| {
            scope.provider == "rust"
                && scope.scope == RepoPath::new("Cargo.toml").unwrap()
                && scope.status == InventoryScopeStatus::Partial
        }));
        assert!(index.artifact_units.iter().any(|unit| {
            unit.identity == "rust:src/lib.rs::lib::api"
                && unit.exposure == mitase_inventory::ArtifactExposure::Public
        }));
    }

    #[test]
    fn rust_harness_qualifier_selects_a_shared_test_owner_exactly() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).unwrap();
        fs::create_dir_all(tempdir.path().join("src")).unwrap();
        fs::create_dir_all(tempdir.path().join("tests")).unwrap();
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { mode: test }\n",
            ),
        )
        .unwrap();
        fs::write(
            tempdir.path().join("Cargo.toml"),
            concat!(
                "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[lib]\npath = \"src/lib.rs\"\n",
                "[[bin]]\nname = \"fixture\"\npath = \"src/main.rs\"\n",
                "[[test]]\nname = \"integration\"\npath = \"tests/integration.rs\"\n",
            ),
        )
        .unwrap();
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "#[cfg(test)]\nmod shared;\n",
        )
        .unwrap();
        fs::write(
            tempdir.path().join("tests/integration.rs"),
            "#[path = \"../src/shared.rs\"]\nmod shared;\n",
        )
        .unwrap();
        fs::write(
            tempdir.path().join("src/main.rs"),
            "mod shared;\nfn main() {}\n",
        )
        .unwrap();
        fs::write(
            tempdir.path().join("src/shared.rs"),
            "#[test]\nfn same_test() {}\n",
        )
        .unwrap();

        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        let unqualified = resolve_target_against_inventory(
            &workspace,
            &target(
                "rust",
                "src/shared.rs",
                Selector::Test {
                    name: "shared::same_test".into(),
                    qualifiers: Default::default(),
                },
            ),
            &index.artifact_units,
        );
        assert!(matches!(unqualified, ArtifactResolution::Ambiguous(_)));

        let qualified = resolve_target_against_inventory(
            &workspace,
            &target(
                "rust",
                "src/shared.rs",
                Selector::Test {
                    name: "shared::same_test".into(),
                    qualifiers: mitase_spec_model::TestQualifiers {
                        harness: Some("Cargo.toml::integration".into()),
                        ..Default::default()
                    },
                },
            ),
            &index.artifact_units,
        );
        let resolved = qualified.resolved().expect("qualified test owner resolves");
        assert!(
            resolved
                .identity
                .contains("\"harness\":\"Cargo.toml::integration\"")
        );

        let binary = resolve_target_against_inventory(
            &workspace,
            &target(
                "rust",
                "src/shared.rs",
                Selector::Test {
                    name: "shared::same_test".into(),
                    qualifiers: mitase_spec_model::TestQualifiers {
                        harness: Some("Cargo.toml::bin::fixture".into()),
                        ..Default::default()
                    },
                },
            ),
            &index.artifact_units,
        );
        let resolved_binary = binary.resolved().expect("binary test owner resolves");
        assert!(
            resolved_binary
                .identity
                .contains("\"harness\":\"Cargo.toml::bin::fixture\"")
        );
    }

    #[test]
    fn conditional_alternative_does_not_hide_a_unique_active_test_owner() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::create_dir_all(tempdir.path().join("tests")).expect("test dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace: { spec_roots: [spec], excludes: [] }\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers:\n",
                "        rust: { roots: [tests/proof.rs], mode: test, include_tests: true }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "pub fn implementation() {}\n",
        )
        .expect("implementation");
        fs::write(
            tempdir.path().join("tests/proof.rs"),
            "#[test]\nfn proof() { assert!(true); }\n",
        )
        .expect("native test");
        fs::write(
            tempdir.path().join("spec/specification.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-PROOF-001:\n",
                "    statement: The proof relationship resolves against the active inventory profile.\n",
                "    implements: spec:FEAT-PROOF-001#target.implementation\n",
                "    verifies: tests/proof.rs#test=proof\n",
                "features:\n",
                "  FEAT-PROOF-001:\n",
                "    targets: { implementation: src/lib.rs#symbol=implementation }\n",
            ),
        )
        .expect("spec");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let mut units = discover_workspace_inventory(&workspace)
            .expect("inventory")
            .units;
        let active = units
            .iter()
            .find(|unit| {
                unit.native_test
                    .as_ref()
                    .is_some_and(|test| test.name == "proof")
            })
            .expect("active native test")
            .clone();
        assert_eq!(active.reachability, ArtifactReachability::Active);
        let mut conditional = active.clone();
        conditional.identity.push_str("::conditional-alternative");
        conditional.reachability = ArtifactReachability::Conditional {
            profile: "enterprise".into(),
        };
        units.push(conditional);

        let index = SpecIndex::build_with_inventory(&workspace, Some(Ok(units)))
            .expect("index with mixed-reachability inventory");
        assert!(index.inventory_error.is_none());
        let criterion: SpecAnchor = "REQ-PROOF-001#criterion.default"
            .parse()
            .expect("criterion");
        let proof = ProofRef {
            criterion: criterion.clone(),
            id: LocalId("default".into()),
        };
        let verification = index.all_proofs_to_verification_targets[&proof][0].clone();
        let active_identity = &index.target_to_artifact[&verification];
        assert_eq!(active_identity, &active.identity);
        assert!(
            !index
                .conditional_target_to_artifact
                .contains_key(&verification)
        );
        assert_eq!(
            index.criteria_to_verification_targets[&criterion],
            [verification.clone()]
        );

        let resolution = resolve_target_against_inventory(
            &workspace,
            index.target(&verification).expect("verification target"),
            &index.artifact_units,
        );
        assert_eq!(
            resolution
                .resolved()
                .expect("active resolver match")
                .identity,
            active.identity
        );
    }

    #[test]
    fn inventory_headings_are_exact_and_duplicate_titles_are_ambiguous() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("docs")).expect("docs dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        markdown: { roots: [docs/guide.md] }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/guide.md"),
            "# Shared\ntext\n## Shared\nmore\n",
        )
        .expect("markdown");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let headings = index
            .artifact_units
            .iter()
            .filter(|unit| unit.kind == ArtifactUnitKind::Heading)
            .collect::<Vec<_>>();
        assert_eq!(headings.len(), 2);
        assert_ne!(headings[0].identity, headings[1].identity);
        assert!(headings.iter().all(|unit| unit.identity.contains("Shared")));
        let resolution = resolve_target_against_inventory(
            &workspace,
            &target(
                "markdown",
                "docs/guide.md",
                Selector::Heading {
                    value: "Shared".into(),
                },
            ),
            &index.artifact_units,
        );
        assert!(matches!(resolution, ArtifactResolution::Ambiguous(_)));
    }

    #[test]
    fn nested_spec_directories_load_from_noncanonical_workspace_roots() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec/requirements")).expect("nested spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\nworkspace: { spec_roots: [spec], excludes: [] }\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("spec/requirements/req-new.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-NEW-001:\n",
                "    statement: Loads from a nested directory.\n",
                "    status: planned\n",
            ),
        )
        .expect("spec");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        assert_eq!(workspace.documents.len(), 1);
        let SemanticDocument::Requirements { requirements, .. } = &workspace.documents[0].document
        else {
            panic!("requirement document");
        };
        assert_eq!(requirements[0].id, "REQ-NEW-001".into());
    }

    #[test]
    fn sparse_authoring_documents_normalize_before_entering_the_workspace_graph() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::create_dir_all(tempdir.path().join("tests")).expect("test dir");
        fs::write(tempdir.path().join("src/lib.rs"), "pub fn api() {}\n").expect("source");
        fs::write(
            tempdir.path().join("tests/example.rs"),
            "#[test] fn behavior_is_proved() {}\n",
        )
        .expect("test");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/specification.yaml"),
            concat!(
                "philosophies:\n",
                "  PHIL-AUTHORING-001:\n",
                "    statement: Meaning is authored once.\n",
                "policies:\n",
                "  POL-AUTHORING-001:\n",
                "    statement: Exact relationships must resolve.\n",
                "requirements:\n",
                "  REQ-AUTHORING-001:\n",
                "    statement: The sparse document normalizes into a graph.\n",
                "    implements: spec:FEAT-AUTHORING-001#target.api\n",
                "    verifies: tests/example.rs#test=behavior_is_proved\n",
                "features:\n",
                "  FEAT-AUTHORING-001:\n",
                "    targets:\n",
                "      api: src/lib.rs#symbol=api\n",
                "    facets:\n",
                "      delivery: [api]\n",
            ),
        )
        .expect("authoring document");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        assert_eq!(workspace.documents.len(), 4);
        assert!(workspace.documents.iter().all(|loaded| {
            let namespace = match &loaded.document {
                SemanticDocument::Philosophies { namespace, .. }
                | SemanticDocument::Policies { namespace, .. }
                | SemanticDocument::Requirements { namespace, .. }
                | SemanticDocument::Features { namespace, .. } => namespace,
            };
            namespace == "specification"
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
        assert_eq!(requirement.criteria[0].id.0, "default");
        assert_eq!(requirement.bindings.len(), 1);
        assert_eq!(requirement.bindings[0].role, BindingRole::Verification);

        let feature = workspace
            .documents
            .iter()
            .find_map(|loaded| match &loaded.document {
                SemanticDocument::Features { features, .. } => features.first(),
                _ => None,
            })
            .expect("normalized feature");
        assert_eq!(feature.bindings[0].targets[0].id.0, "api");
        assert_eq!(
            feature.bindings[0].targets[0].selector,
            ExactSelector::Symbol { name: "api".into() }
        );
    }

    #[test]
    fn explicit_text_markers_are_exact_inventory_artifacts() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::write(
            tempdir.path().join("src/OrderSummary.cs"),
            "public sealed class OrderSummary { }\n",
        )
        .expect("source");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/specification.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-MARKER-001:\n",
                "    statement: The fallback source remains exactly anchored.\n",
                "    implements: spec:FEAT-MARKER-001#target.order\n",
                "features:\n",
                "  FEAT-MARKER-001:\n",
                "    targets:\n",
                "      order: src/OrderSummary.cs#marker=public%20sealed%20class%20OrderSummary\n",
            ),
        )
        .expect("authoring document");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let identity = "declared:src/OrderSummary.cs::marker::public sealed class OrderSummary@0";
        assert!(
            index
                .artifact_units
                .iter()
                .any(|unit| unit.identity == identity)
        );
        assert!(
            index
                .target_to_artifact
                .values()
                .any(|target| target == identity)
        );
        let feature_target = index
            .bindings
            .values()
            .flat_map(|binding| &binding.targets)
            .find(|target| target.path == RepoPath::new("src/OrderSummary.cs").unwrap())
            .expect("feature marker target");
        let resolution =
            resolve_target_against_inventory(&workspace, feature_target, &index.artifact_units);
        assert!(
            resolution.resolved().is_some(),
            "target={feature_target:?}; source={:?}; resolution={}",
            fs::read_to_string(tempdir.path().join("src/OrderSummary.cs")),
            resolution.message().unwrap_or("unresolved")
        );
        assert_eq!(
            resolution.resolved().map(|target| target.identity.as_str()),
            Some(identity)
        );
    }

    #[test]
    fn external_test_inventory_does_not_skip_explicit_marker_discovery() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        typescript: { roots: [src] }\n",
            ),
        )
        .expect("config");
        let source = "export const api = 1;\n";
        fs::write(tempdir.path().join("src/lib.ts"), source).expect("source");
        fs::write(
            tempdir.path().join("docs/mitase/specification.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-MARKER-001:\n",
                "    statement: The fallback source remains exactly anchored.\n",
                "    implements: spec:FEAT-MARKER-001#target.api\n",
                "features:\n",
                "  FEAT-MARKER-001:\n",
                "    targets:\n",
                "      api: src/lib.ts#marker=export%20const%20api%20%3D%201%3B\n",
            ),
        )
        .expect("authoring document");

        let without_external = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let without_index = without_external.index().expect("index");
        let marker_identity = without_index
            .artifact_units
            .iter()
            .find(|unit| unit.kind == ArtifactUnitKind::Marker)
            .expect("explicit marker inventory")
            .identity
            .clone();

        let revision = "0123456789012345678901234567890123456789";
        let inventory = ExternalTestInventory {
            schema: mitase_inventory::INVENTORY_SNAPSHOT_SCHEMA.into(),
            snapshots: vec![mitase_inventory::InventorySnapshot {
                revision: revision.into(),
                profile: "default".into(),
                fingerprint: mitase_inventory::inventory_snapshot_fingerprint(&[])
                    .expect("empty snapshot fingerprint"),
                collections: Vec::new(),
                checkers: Vec::new(),
            }],
        };
        let with_external = SpecWorkspace::load_with_test_inventory(
            tempdir.path(),
            Some(inventory),
            Some(revision.into()),
        )
        .expect("workspace with empty external collection");
        let with_index = with_external.index().expect("index");
        assert!(
            with_index
                .artifact_units
                .iter()
                .any(|unit| unit.identity == marker_identity)
        );

        let ordinary_without = without_index
            .artifact_units
            .iter()
            .filter(|unit| unit.kind != ArtifactUnitKind::Marker)
            .map(|unit| unit.identity.clone())
            .collect::<BTreeSet<_>>();
        let ordinary_with = with_index
            .artifact_units
            .iter()
            .filter(|unit| unit.kind != ArtifactUnitKind::Marker)
            .map(|unit| unit.identity.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(ordinary_with, ordinary_without);
    }

    #[test]
    fn repeated_text_markers_remain_ambiguous() {
        assert_eq!(literal_marker_spans("aaa", "aa").len(), 2);
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::write(
            tempdir.path().join("src/OrderSummary.cs"),
            "public sealed class OrderSummary {}\npublic sealed class OrderSummary {}\n",
        )
        .expect("source");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/specification.yaml"),
            concat!(
                "features:\n",
                "  FEAT-MARKER-001:\n",
                "    targets:\n",
                "      order: src/OrderSummary.cs#marker=public%20sealed%20class%20OrderSummary\n",
            ),
        )
        .expect("authoring document");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let marker = index
            .bindings
            .values()
            .flat_map(|binding| &binding.targets)
            .find(|target| target.path == RepoPath::new("src/OrderSummary.cs").unwrap())
            .expect("feature marker target");
        assert!(matches!(
            resolve_target_against_inventory(&workspace, marker, &index.artifact_units),
            ArtifactResolution::Ambiguous(_)
        ));
    }

    #[test]
    fn authoring_metrics_count_nonblank_source_lines() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase/nested")).expect("spec directory");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("minimal config");
        let source = concat!(
            "# leading comment\n",
            "requirements:\n",
            "  REQ-METRIC-001:\n",
            "    statement: Count the source lines.\n",
            "    implements: src/lib.rs#symbol=submit\n",
            "    verifies: tests/example.rs#test=submit_is_stable\n",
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
            AuthoringMetrics { nonblank_lines: 6 }
        );
    }

    #[test]
    fn workspace_rejects_authoring_v2_schema() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/unsupported.yaml"),
            "schema: mitase/authoring/v2\nkind: features\nfeatures: []\n",
        )
        .expect("unsupported authoring source");

        let error = SpecWorkspace::load(tempdir.path())
            .err()
            .expect("removed authoring source rejection");
        let diagnostic = error
            .downcast_ref::<FrontendDiagnosticError>()
            .expect("rejection should retain its structured diagnostic");
        assert_eq!(diagnostic.diagnostic.code, "MITASE-AUTHORING-001");
        assert_eq!(
            diagnostic.diagnostic.candidates,
            vec![AUTHORING_SCHEMA.to_string()]
        );
        assert!(diagnostic.diagnostic.help.is_some());
        let error = format!("{error:#}");
        assert!(error.contains("docs/mitase/unsupported.yaml"));
        assert!(error.contains("not accepted in authoring v3"));
    }

    #[test]
    fn workspace_exposes_repository_conventions_as_shared_diagnostics() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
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
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/specification.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-TEST-001:\n",
                "    statement: The API is planned.\n",
                "    implements: spec:FEAT-TEST-001#target.api\n",
                "features:\n",
                "  FEAT-TEST-001:\n",
                "    status: planned\n",
                "    targets:\n",
                "      api: src/lib.rs#symbol=api\n",
            ),
        )
        .expect("feature and requirement");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let identity = "rust:src/lib.rs::lib::api";
        assert!(
            index
                .artifact_units
                .iter()
                .any(|unit| unit.identity == identity)
        );
        assert!(
            index
                .artifact_owners
                .get(identity)
                .is_none_or(|owners| owners.is_empty())
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.default".parse().expect("criterion");
        let implementation: BoundTargetRef = "FEAT-TEST-001#binding.implementation/target.api"
            .parse()
            .expect("implementation target");
        assert!(
            index
                .all_criteria_to_implementation_targets
                .get(&criterion)
                .is_some_and(|targets| targets.contains(&implementation))
        );
        assert!(
            index
                .criteria_to_implementation_targets
                .get(&criterion)
                .is_none_or(Vec::is_empty)
        );
    }

    #[test]
    fn distinct_features_claiming_exact_and_scoped_ownership_are_conflicts() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("source dir");
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "pub fn api() {}\npub fn helper() {}\n",
        )
        .expect("source");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("docs/mitase/specification.yaml"),
            concat!(
                "features:\n",
                "  FEAT-EXACT-001:\n",
                "    targets: { api: src/lib.rs#symbol=api }\n",
                "  FEAT-SCOPE-001:\n",
                "    targets: { helper: src/lib.rs#symbol=helper }\n",
                "    owns: [src/lib.rs#module=api]\n",
            ),
        )
        .expect("features");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let identity = "rust:src/lib.rs::lib::api";
        let owners = index
            .artifact_owners
            .get(identity)
            .expect("both ownership relations remain visible");
        let feature_owners = owners
            .iter()
            .map(|owner| owner.binding.item.to_string())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            feature_owners,
            BTreeSet::from(["FEAT-EXACT-001".to_owned(), "FEAT-SCOPE-001".to_owned()])
        );
        assert!(index.ownership_conflicts.iter().any(|conflict| {
            conflict.identity == identity
                && conflict
                    .feature_ids
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    == ["FEAT-EXACT-001", "FEAT-SCOPE-001"]
        }));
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
                "schema: mitase/config/v2\n",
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
                "  limits: { max_ownership_scope_units: 64 }\n",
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
        let index = workspace.index().expect("index");
        let resolution =
            resolve_target_against_inventory(&workspace, &target, &index.artifact_units);
        let resolved = resolution.resolved().expect("resolved symbol");
        assert_eq!(resolved.identity, "python:src/service.py::Service::submit");
        assert!(resolved.excerpt.contains("return True"));
        assert_eq!(resolved.line_start, 2);
        assert_eq!(resolved.line_end, 3);
    }

    #[cfg(unix)]
    #[test]
    fn inventory_resolution_rejects_symlink_targets_outside_the_workspace() {
        let workspace_temp = tempdir().expect("tempdir");
        let outside = tempdir().expect("outside directory");
        fs::create_dir_all(workspace_temp.path().join("docs/mitase")).unwrap();
        fs::create_dir_all(workspace_temp.path().join("src")).unwrap();
        fs::write(
            workspace_temp.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { roots: [src/outside.rs] }\n",
            ),
        )
        .unwrap();
        fs::write(outside.path().join("outside.rs"), "pub fn api() {}\n").unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("outside.rs"),
            workspace_temp.path().join("src/outside.rs"),
        )
        .unwrap();

        let workspace = SpecWorkspace::load(workspace_temp.path()).unwrap();
        let index = workspace.index().unwrap();
        let resolution = resolve_target_against_inventory(
            &workspace,
            &target(
                "rust",
                "src/outside.rs",
                Selector::Symbol { name: "api".into() },
            ),
            &index.artifact_units,
        );
        assert!(matches!(resolution, ArtifactResolution::Unsupported(_)));
        assert!(
            resolution
                .message()
                .is_some_and(|message| message.contains("escapes workspace through a symlink"))
        );
    }
}
