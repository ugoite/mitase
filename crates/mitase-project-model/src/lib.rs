#![forbid(unsafe_code)]
use mitase_spec_model::RepoPath;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::{Deref, DerefMut},
    path::Path,
};

pub const CONFIG_SCHEMA: &str = "mitase/config/v2";
const LEGACY_CONFIG_SCHEMAS: &[&str] = &["mitase/config/v1"];

/// Identifies config versions that the v0.3 compiler intentionally rejects.
/// This is only a discriminator for diagnostics and snapshot reporting; it
/// does not parse, normalize, or migrate a legacy config.
pub fn is_legacy_config_source(source: &str) -> bool {
    let Ok(value) = serde_yaml::from_str::<serde_yaml::Value>(source) else {
        return false;
    };
    let Some(mapping) = value.as_mapping() else {
        return false;
    };
    let key = |name: &str| serde_yaml::Value::String(name.to_owned());
    mapping
        .get(key("schema"))
        .and_then(serde_yaml::Value::as_str)
        .is_some_and(|schema| LEGACY_CONFIG_SCHEMAS.contains(&schema))
        || ["version", "spec", "validate"]
            .iter()
            .any(|field| mapping.contains_key(key(field)))
}
pub const DEFAULT_SPEC_ROOT: &str = "docs/mitase";
pub const STANDARD_EXCLUDES: &[&str] = &[
    ".git/**",
    "target/**",
    "node_modules/**",
    "dist/**",
    "build/**",
    "coverage/**",
];
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    pub schema: String,
    pub workspace: WorkspaceConfig,
    pub inventory: InventoryConfig,
    pub validation: ValidationConfig,
    #[serde(default)]
    pub review: ReviewConfig,
}

/// Strict user-authored configuration. Optional sections are resolved into a
/// complete [`ProjectConfig`] by [`EffectiveProjectConfig::from_source`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfigInput {
    pub schema: String,
    #[serde(default)]
    pub workspace: WorkspaceConfigInput,
    #[serde(default)]
    pub inventory: InventoryConfigInput,
    #[serde(default)]
    pub validation: ValidationConfigInput,
    #[serde(default)]
    pub review: Option<ReviewConfig>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfigInput {
    #[serde(default)]
    pub spec_roots: Option<Vec<RepoPath>>,
    #[serde(default)]
    pub excludes: Option<Vec<RepoPathPattern>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryConfigInput {
    #[serde(default)]
    pub active_profile: Option<String>,
    /// Merge explicit provider exceptions into providers discovered from the
    /// repository. This is only available for the direct single-profile
    /// form; named profiles remain fully explicit.
    #[serde(default)]
    pub discovery: Option<bool>,
    #[serde(default)]
    pub profiles: Option<Vec<InventoryProfileInput>>,
    /// A single profile can omit the profile wrapper and declare providers
    /// directly under `inventory`.
    #[serde(default)]
    pub providers: Option<BTreeMap<String, serde_yaml::Value>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryProfileInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub providers: BTreeMap<String, serde_yaml::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationConfigInput {
    #[serde(default)]
    pub preset: Option<ValidationPreset>,
    #[serde(default)]
    pub rules: BTreeMap<String, ValidationSeverity>,
    #[serde(default)]
    pub authoring: Option<AuthoringValidationConfigInput>,
    #[serde(default)]
    pub limits: Option<ValidationLimitsInput>,
    #[serde(default)]
    pub changed: Option<ChangedConfigInput>,
    #[serde(default)]
    pub native_test_audit: Option<RepoPath>,
}

pub const NATIVE_TEST_AUDIT_SCHEMA: &str = "mitase/native-test-audit/v1";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTestAuditManifest {
    pub schema: String,
    pub groups: Vec<NativeTestAuditGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTestAuditGroup {
    pub id: String,
    pub profile: String,
    pub role: NativeTestAuditRole,
    pub rationale: String,
    pub tests: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeTestAuditRole {
    SupportsProof { proof: String },
    Regression,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeTestAuditRoleInput {
    kind: String,
    #[serde(default, deserialize_with = "deserialize_present_proof")]
    proof: Option<String>,
}

fn deserialize_present_proof<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    String::deserialize(deserializer).map(Some)
}

impl<'de> Deserialize<'de> for NativeTestAuditRole {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error as _;

        let input = NativeTestAuditRoleInput::deserialize(deserializer)?;
        match (input.kind.as_str(), input.proof) {
            ("supports-proof", Some(proof)) => Ok(Self::SupportsProof { proof }),
            ("supports-proof", None) => Err(D::Error::missing_field("proof")),
            ("regression", None) => Ok(Self::Regression),
            ("regression", Some(_)) => Err(D::Error::custom(
                "regression roles do not accept a proof field",
            )),
            (kind, _) => Err(D::Error::unknown_variant(
                kind,
                &["supports-proof", "regression"],
            )),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoringValidationConfigInput {
    #[serde(default)]
    pub limits: Option<AuthoringLimitsInput>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoringLimitsInput {
    #[serde(default)]
    pub max_nonblank_lines: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationLimitsInput {
    #[serde(default)]
    pub max_ownership_scope_units: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangedConfigInput {
    #[serde(default)]
    pub baseline: Option<ChangeBaseline>,
    #[serde(default)]
    pub require_owned_changes: Option<bool>,
}

/// The complete configuration consumed by workspace loading and validation.
/// It retains the resolved canonical config and the conventions that supplied
/// omitted mechanical values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EffectiveProjectConfig {
    #[serde(flatten)]
    pub config: ProjectConfig,
    pub applied_conventions: Vec<String>,
}

impl Deref for EffectiveProjectConfig {
    type Target = ProjectConfig;

    fn deref(&self) -> &Self::Target {
        &self.config
    }
}

impl DerefMut for EffectiveProjectConfig {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.config
    }
}

impl EffectiveProjectConfig {
    pub fn from_source(root: &Path, source: &str) -> Result<Self, String> {
        let input: ProjectConfigInput =
            serde_yaml::from_str(source).map_err(|error| error.to_string())?;
        input.resolve(root)
    }
}

impl ProjectConfigInput {
    pub fn resolve(self, root: &Path) -> Result<EffectiveProjectConfig, String> {
        if self.schema != CONFIG_SCHEMA {
            return Err(format!(
                "config schema must be {CONFIG_SCHEMA}, got {}",
                self.schema
            ));
        }
        let mut applied_conventions = Vec::new();
        let spec_roots = self.workspace.spec_roots.unwrap_or_else(|| {
            applied_conventions.push(format!("workspace.spec_roots={DEFAULT_SPEC_ROOT}"));
            vec![RepoPath::new(DEFAULT_SPEC_ROOT).expect("default spec root")]
        });
        let excludes = self.workspace.excludes.unwrap_or_else(|| {
            applied_conventions.push("workspace.excludes=standard".into());
            STANDARD_EXCLUDES
                .iter()
                .map(|pattern| RepoPathPattern((*pattern).into()))
                .collect()
        });
        let workspace = WorkspaceConfig {
            spec_roots: spec_roots.clone(),
            excludes,
        };
        let inventory =
            resolve_inventory(self.inventory, root, &spec_roots, &mut applied_conventions)?;
        let validation = resolve_validation(self.validation, &mut applied_conventions)?;
        let review = self.review.unwrap_or_default();
        let mut review_rule_ids = BTreeSet::new();
        for rule in &review.always {
            if rule.id.trim().is_empty()
                || !review_rule_ids.insert(rule.id.as_str())
                || rule.paths.is_empty()
                || rule.items.is_empty()
            {
                return Err(
                    "review.always rules require unique non-empty ids, paths, and items".into(),
                );
            }
            for pattern in &rule.paths {
                if pattern.0.trim().is_empty()
                    || pattern.0.starts_with('/')
                    || pattern.0.contains('\\')
                    || pattern.0.split('/').any(|segment| segment == "..")
                {
                    return Err(format!(
                        "review.always rule {} has invalid repository-relative path pattern {:?}",
                        rule.id, pattern.0
                    ));
                }
                globset::Glob::new(&pattern.0).map_err(|error| {
                    format!(
                        "review.always rule {} has invalid path pattern {:?}: {error}",
                        rule.id, pattern.0
                    )
                })?;
            }
        }
        Ok(EffectiveProjectConfig {
            config: ProjectConfig {
                schema: CONFIG_SCHEMA.into(),
                workspace,
                inventory,
                validation,
                review,
            },
            applied_conventions,
        })
    }
}

fn resolve_inventory(
    input: InventoryConfigInput,
    root: &Path,
    spec_roots: &[RepoPath],
    applied_conventions: &mut Vec<String>,
) -> Result<InventoryConfig, String> {
    let discovery = input.discovery.unwrap_or(false);
    if discovery && input.profiles.is_some() {
        return Err(
            "inventory.discovery cannot be combined with inventory.profiles; use direct providers"
                .into(),
        );
    }
    if input.providers.is_some() && input.profiles.is_some() {
        return Err("inventory.providers cannot be combined with inventory.profiles".into());
    }
    let (active_profile, profiles) = match input.profiles {
        Some(profiles) => {
            if profiles.is_empty() {
                return Err("inventory.profiles must not be empty".into());
            }
            let profile_count = profiles.len();
            let profiles = profiles
                .into_iter()
                .enumerate()
                .map(|(index, profile)| {
                    let id = match profile.id {
                        Some(id) => id,
                        None if profile_count == 1 => {
                            applied_conventions.push("inventory.profiles[0].id=default".into());
                            "default".into()
                        }
                        None => {
                            return Err(format!(
                                "inventory.profiles[{index}].id is required when multiple profiles are supplied"
                            ));
                        }
                    };
                    Ok(InventoryProfile {
                        id,
                        providers: profile.providers,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let mut profile_ids = BTreeSet::new();
            for profile in &profiles {
                if !profile_ids.insert(profile.id.clone()) {
                    return Err(format!(
                        "inventory.profiles contains duplicate id: {}",
                        profile.id
                    ));
                }
            }
            let active = match input.active_profile {
                Some(active) => active,
                None if profiles.len() == 1 => {
                    applied_conventions
                        .push(format!("inventory.active_profile={}", profiles[0].id));
                    profiles[0].id.clone()
                }
                None => {
                    return Err(
                        "inventory.active_profile is required when multiple profiles are supplied"
                            .into(),
                    );
                }
            };
            (active, profiles)
        }
        None => {
            let active = input
                .active_profile
                .clone()
                .unwrap_or_else(|| "default".into());
            let providers = match input.providers {
                Some(providers) if discovery => {
                    applied_conventions.push("inventory.providers=repository-discovery".into());
                    let mut discovered = discover_inventory_providers(root, spec_roots);
                    merge_provider_exceptions(&mut discovered, providers)?;
                    discovered
                }
                Some(providers) => providers,
                None => {
                    applied_conventions.push("inventory.providers=repository-discovery".into());
                    discover_inventory_providers(root, spec_roots)
                }
            };
            if input.active_profile.is_none() {
                applied_conventions.push(format!("inventory.active_profile={active}"));
            }
            (
                active.clone(),
                vec![InventoryProfile {
                    id: active,
                    providers,
                }],
            )
        }
    };
    if !profiles.iter().any(|profile| profile.id == active_profile) {
        return Err(format!(
            "inventory.active_profile is not defined: {active_profile}"
        ));
    }
    Ok(InventoryConfig {
        active_profile,
        profiles,
    })
}

fn merge_provider_exceptions(
    discovered: &mut BTreeMap<String, serde_yaml::Value>,
    explicit: BTreeMap<String, serde_yaml::Value>,
) -> Result<(), String> {
    for (adapter, settings) in explicit {
        if let (Some(existing), serde_yaml::Value::Mapping(explicit_mapping)) =
            (discovered.get_mut(&adapter), &settings)
            && let serde_yaml::Value::Mapping(existing_mapping) = existing
        {
            for (key, value) in explicit_mapping {
                if key == &serde_yaml::Value::String("roots".into()) {
                    let Some(explicit_roots) = value.as_sequence() else {
                        return Err(format!(
                            "inventory provider {adapter}.roots must be a sequence"
                        ));
                    };
                    let existing_roots = existing_mapping
                        .entry(key.clone())
                        .or_insert_with(|| serde_yaml::Value::Sequence(Vec::new()));
                    let Some(existing_roots) = existing_roots.as_sequence_mut() else {
                        return Err(format!(
                            "discovered provider {adapter}.roots is not a sequence"
                        ));
                    };
                    for root in explicit_roots {
                        let Some(candidate) = root.as_str().map(Path::new) else {
                            return Err(format!(
                                "inventory provider {adapter}.roots entries must be paths"
                            ));
                        };
                        if existing_roots.iter().any(|existing| {
                            existing
                                .as_str()
                                .is_some_and(|path| candidate.starts_with(Path::new(path)))
                        }) {
                            continue;
                        }
                        existing_roots.retain(|existing| {
                            !existing
                                .as_str()
                                .is_some_and(|path| Path::new(path).starts_with(candidate))
                        });
                        existing_roots.push(root.clone());
                    }
                } else {
                    existing_mapping.insert(key.clone(), value.clone());
                }
            }
        } else {
            discovered.insert(adapter, settings);
        }
    }
    Ok(())
}

fn resolve_validation(
    input: ValidationConfigInput,
    applied_conventions: &mut Vec<String>,
) -> Result<ValidationConfig, String> {
    let preset = input.preset.unwrap_or_else(|| {
        applied_conventions.push("validation.preset=standard".into());
        ValidationPreset::Standard
    });
    let max_ownership_scope_units = input
        .limits
        .unwrap_or_default()
        .max_ownership_scope_units
        .unwrap_or_else(|| {
            applied_conventions.push("validation.limits.max_ownership_scope_units=64".into());
            64
        });
    if max_ownership_scope_units == 0 {
        return Err("validation.limits.max_ownership_scope_units must be greater than 0".into());
    }
    let changed_input = input.changed.unwrap_or_default();
    let require_owned_changes = changed_input.require_owned_changes.unwrap_or_else(|| {
        applied_conventions.push("validation.changed.require_owned_changes=true".into());
        true
    });
    let authoring_limits = input
        .authoring
        .unwrap_or_default()
        .limits
        .unwrap_or_default();
    let max_nonblank_lines = authoring_limits.max_nonblank_lines.unwrap_or_else(|| {
        applied_conventions.push("validation.authoring.limits.max_nonblank_lines=1000".into());
        1000
    });
    if max_nonblank_lines == 0 {
        return Err("validation.authoring.limits.max_nonblank_lines must be greater than 0".into());
    }
    Ok(ValidationConfig {
        preset,
        rules: input.rules,
        native_test_audit: input.native_test_audit,
        authoring: AuthoringValidationConfig {
            limits: AuthoringLimits { max_nonblank_lines },
        },
        limits: ValidationLimits {
            max_ownership_scope_units,
        },
        changed: ChangedConfig {
            baseline: changed_input.baseline,
            require_owned_changes,
        },
    })
}

fn discover_inventory_providers(
    root: &Path,
    spec_roots: &[RepoPath],
) -> BTreeMap<String, serde_yaml::Value> {
    let mut providers = BTreeMap::new();
    if root.join("Cargo.toml").is_file() || contains_extension(root, &["rs"]) {
        providers.insert(
            "rust".into(),
            mapping_value([
                ("mode", serde_yaml::Value::String("test".into())),
                ("include_tests", serde_yaml::Value::Bool(true)),
            ]),
        );
    }
    if root.join("tsconfig.json").is_file() || contains_extension(root, &["ts", "tsx"]) {
        providers.insert(
            "typescript".into(),
            serde_yaml::Value::Mapping(Default::default()),
        );
    }
    if root.join("package.json").is_file() || contains_extension(root, &["js", "jsx", "mjs", "cjs"])
    {
        providers.insert(
            "javascript".into(),
            serde_yaml::Value::Mapping(Default::default()),
        );
    }
    let markdown_roots = if root.join("docs").is_dir() {
        vec![serde_yaml::Value::String("docs".into())]
    } else {
        spec_roots
            .iter()
            .filter(|path| root.join(path.as_path()).is_dir())
            .map(|path| serde_yaml::Value::String(path.to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
    };
    if !markdown_roots.is_empty() {
        providers.insert(
            "markdown".into(),
            mapping_value([("roots", serde_yaml::Value::Sequence(markdown_roots))]),
        );
    }
    providers.insert(
        "declared".into(),
        serde_yaml::Value::Mapping(Default::default()),
    );
    providers
}

fn mapping_value<const N: usize>(entries: [(&str, serde_yaml::Value); N]) -> serde_yaml::Value {
    serde_yaml::Value::Mapping(
        entries
            .into_iter()
            .map(|(key, value)| (serde_yaml::Value::String(key.into()), value))
            .collect(),
    )
}

fn contains_extension(root: &Path, extensions: &[&str]) -> bool {
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        let file_type = entry.file_type().ok();
        if file_type.as_ref().is_some_and(std::fs::FileType::is_dir) {
            if matches!(
                entry.file_name().to_str(),
                Some(".git" | "target" | "node_modules" | "dist" | "build" | "coverage")
            ) {
                return false;
            }
            return contains_extension(&path, extensions);
        }
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extensions.contains(&extension))
    })
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub spec_roots: Vec<RepoPath>,
    #[serde(default)]
    pub excludes: Vec<RepoPathPattern>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryConfig {
    pub active_profile: String,
    pub profiles: Vec<InventoryProfile>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryProfile {
    pub id: String,
    #[serde(default)]
    pub providers: BTreeMap<String, serde_yaml::Value>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ValidationPreset {
    Standard,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationConfig {
    pub preset: ValidationPreset,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rules: BTreeMap<String, ValidationSeverity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_test_audit: Option<RepoPath>,
    pub authoring: AuthoringValidationConfig,
    pub limits: ValidationLimits,
    pub changed: ChangedConfig,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoringValidationConfig {
    pub limits: AuthoringLimits,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoringLimits {
    pub max_nonblank_lines: usize,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationLimits {
    pub max_ownership_scope_units: usize,
}
/// Additional specification items to include in review reports when any
/// configured repository path pattern matches a changed path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewConfig {
    #[serde(default)]
    pub always: Vec<AlwaysReviewRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlwaysReviewRule {
    pub id: String,
    pub paths: Vec<RepoPathPattern>,
    pub items: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangedConfig {
    #[serde(default)]
    pub baseline: Option<ChangeBaseline>,
    pub require_owned_changes: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "strategy", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ChangeBaseline {
    MergeBase { against: GitRef },
    Revision { revision: GitRef },
    Parent,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GitRef(pub String);
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RepoPathPattern(pub String);
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_test_audit_roles_reject_fields_that_do_not_belong_to_the_role() {
        let valid_support: NativeTestAuditRole = serde_yaml::from_str(
            "kind: supports-proof\nproof: REQ-TEST-001#criterion.save/proof.default\n",
        )
        .expect("supporting role with a current Proof field parses");
        assert_eq!(
            valid_support,
            NativeTestAuditRole::SupportsProof {
                proof: "REQ-TEST-001#criterion.save/proof.default".into()
            }
        );
        assert_eq!(
            serde_yaml::from_str::<NativeTestAuditRole>("kind: regression\n").unwrap(),
            NativeTestAuditRole::Regression
        );
        assert!(
            serde_yaml::from_str::<NativeTestAuditRole>(
                "kind: regression\nproof: REQ-TEST-001#criterion.save/proof.default\n"
            )
            .is_err()
        );
        assert!(
            serde_yaml::from_str::<NativeTestAuditRole>("kind: regression\nproof: null\n").is_err()
        );
        assert!(
            serde_yaml::from_str::<NativeTestAuditRole>("kind: regression\nother: value\n")
                .is_err()
        );
        assert!(serde_yaml::from_str::<NativeTestAuditRole>("kind: supports-proof\n").is_err());
    }

    #[test]
    fn project_config_preserves_scope_limits_and_rejects_retired_readiness() {
        let source = r#"
schema: mitase/config/v2
workspace: { spec_roots: [docs/mitase], excludes: [] }
inventory:
  active_profile: default
  profiles: [{ id: default, providers: { rust: {} } }]
validation:
  preset: strict
  authoring:
    limits: { max_nonblank_lines: 1000 }
  limits: { max_ownership_scope_units: 64 }
  changed: { require_owned_changes: true }
"#;
        let config: ProjectConfig = serde_yaml::from_str(source).expect("project config");
        assert_eq!(
            config.validation.limits,
            ValidationLimits {
                max_ownership_scope_units: 64,
            }
        );
        let root_source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mitase.yaml"),
        )
        .expect("root mitase.yaml");
        let root_config = EffectiveProjectConfig::from_source(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .as_path(),
            &root_source,
        )
        .expect("root effective project config");
        assert_eq!(
            root_config.validation.limits,
            ValidationLimits {
                max_ownership_scope_units: 64,
            }
        );
        assert!(
            serde_yaml::from_str::<ProjectConfig>(&format!("{source}unknown: true\n")).is_err()
        );
        let runner_config = format!("{source}verification: {{ runners: {{}} }}\n");
        assert!(serde_yaml::from_str::<ProjectConfig>(&runner_config).is_err());
        assert!(serde_yaml::from_str::<ProjectConfigInput>(&runner_config).is_err());
        let retired_readiness = source.replace(
            "  limits: { max_ownership_scope_units: 64 }",
            "  readiness: { target: traceable }\n  limits: { max_ownership_scope_units: 64 }",
        );
        assert!(serde_yaml::from_str::<ProjectConfig>(&retired_readiness).is_err());
        assert!(serde_yaml::from_str::<ProjectConfigInput>(&retired_readiness).is_err());
        let agent_ready_source = source.replace("preset: strict", "preset: agent-ready");
        assert!(
            serde_yaml::from_str::<ProjectConfig>(&agent_ready_source).is_err(),
            "agent-ready must not remain a compatibility alias"
        );
    }

    #[test]
    fn minimal_input_resolves_repository_conventions() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let effective = EffectiveProjectConfig::from_source(&root, "schema: mitase/config/v2\n")
            .expect("minimal config");
        assert_eq!(
            effective.workspace.spec_roots,
            vec![RepoPath::new(DEFAULT_SPEC_ROOT).unwrap()]
        );
        assert_eq!(effective.validation.preset, ValidationPreset::Standard);
        assert_eq!(
            effective.validation.authoring.limits,
            AuthoringLimits {
                max_nonblank_lines: 1000,
            }
        );
        assert_eq!(
            effective.validation.limits,
            ValidationLimits {
                max_ownership_scope_units: 64,
            }
        );
        assert!(effective.validation.changed.require_owned_changes);
        assert_eq!(effective.inventory.active_profile, "default");
        assert!(
            effective.inventory.profiles[0]
                .providers
                .contains_key("rust")
        );
        assert!(
            effective
                .applied_conventions
                .contains(&"workspace.spec_roots=docs/mitase".to_string())
        );
        assert!(
            effective
                .applied_conventions
                .contains(&"inventory.providers=repository-discovery".to_string())
        );
        assert!(
            effective
                .applied_conventions
                .contains(&"validation.changed.require_owned_changes=true".to_string())
        );
        assert!(
            effective
                .applied_conventions
                .contains(&"validation.authoring.limits.max_nonblank_lines=1000".to_string())
        );
    }

    #[test]
    fn authoring_limits_accept_positive_overrides_and_reject_zero_or_unknown_fields() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for lines in [500, 1600] {
            let source = format!(
                "schema: mitase/config/v2\nvalidation:\n  authoring:\n    limits: {{ max_nonblank_lines: {lines} }}\n"
            );
            let effective = EffectiveProjectConfig::from_source(&root, &source)
                .expect("positive authoring limit overrides");
            assert_eq!(
                effective.validation.authoring.limits,
                AuthoringLimits {
                    max_nonblank_lines: lines,
                }
            );
            assert!(
                effective
                    .applied_conventions
                    .iter()
                    .all(|convention| { !convention.starts_with("validation.authoring.limits.") })
            );
        }
        let source = "schema: mitase/config/v2\nvalidation:\n  authoring:\n    limits: { max_nonblank_lines: 0 }\n";
        assert!(
            EffectiveProjectConfig::from_source(&root, source)
                .unwrap_err()
                .contains("max_nonblank_lines must be greater than 0")
        );
        assert!(
            EffectiveProjectConfig::from_source(
                &root,
                "schema: mitase/config/v2\nvalidation: { authoring: { unknown: true } }\n"
            )
            .is_err()
        );
    }

    #[test]
    fn review_rules_are_optional_strict_and_validate_path_patterns() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = r#"
schema: mitase/config/v2
review:
  always:
    - id: frontend
      paths: ["web/**"]
      items: [POL-006, PHIL-INTERACTION-001]
"#;
        let config = EffectiveProjectConfig::from_source(&root, source).expect("review config");
        assert_eq!(config.review.always[0].id, "frontend");
        assert_eq!(config.review.always[0].items.len(), 2);
        assert!(
            EffectiveProjectConfig::from_source(
                &root,
                "schema: mitase/config/v2\nreview: { unknown: true }\n"
            )
            .is_err()
        );
        let invalid_pattern = source.replace("web/**", "[");
        assert!(
            EffectiveProjectConfig::from_source(&root, &invalid_pattern)
                .unwrap_err()
                .contains("invalid path pattern")
        );
    }

    #[test]
    fn discovery_merges_explicit_provider_exceptions() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = r#"
schema: mitase/config/v2
inventory:
  discovery: true
  providers:
    markdown: { roots: [docs/understand, examples] }
    declared: { roots: [README.md] }
"#;
        let effective = EffectiveProjectConfig::from_source(&root, source)
            .expect("discovery with explicit exceptions");
        let providers = &effective.inventory.profiles[0].providers;
        assert!(providers.contains_key("rust"));
        assert!(providers.contains_key("javascript"));
        assert!(providers.contains_key("markdown"));
        assert_eq!(
            providers["markdown"]["roots"],
            serde_yaml::from_str::<serde_yaml::Value>("[docs, examples]").unwrap()
        );
        assert_eq!(
            providers["declared"]["roots"],
            serde_yaml::from_str::<serde_yaml::Value>("[README.md]").unwrap()
        );
        assert!(
            effective
                .applied_conventions
                .contains(&"inventory.providers=repository-discovery".to_string())
        );
    }

    #[test]
    fn explicit_input_preserves_the_effective_canonical_config() {
        let source = r#"
schema: mitase/config/v2
workspace:
  spec_roots: [spec]
  excludes: [target/**]
inventory:
  active_profile: custom
  profiles:
    - id: custom
      providers: { rust: { mode: source } }
validation:
  preset: strict
  authoring:
    limits: { max_nonblank_lines: 800 }
  limits: { max_ownership_scope_units: 12 }
  changed: { require_owned_changes: true }
"#;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let effective = EffectiveProjectConfig::from_source(&root, source).expect("full config");
        let expected: ProjectConfig = serde_yaml::from_str(source).expect("effective config");
        assert_eq!(effective.config, expected);
        assert!(effective.applied_conventions.is_empty());
    }

    #[test]
    fn input_rejects_ambiguous_profiles_and_unknown_fields() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ambiguous = r#"
schema: mitase/config/v2
inventory:
  profiles:
    - providers: { rust: {} }
    - providers: { typescript: {} }
"#;
        assert!(
            EffectiveProjectConfig::from_source(root.as_path(), ambiguous)
                .unwrap_err()
                .contains("profiles[0].id")
        );
        assert!(
            EffectiveProjectConfig::from_source(
                root.as_path(),
                "schema: mitase/config/v2\nextra: true\n"
            )
            .is_err()
        );
        let duplicate_ids = r#"
schema: mitase/config/v2
inventory:
  active_profile: default
  profiles:
    - id: default
      providers: { rust: {} }
    - id: default
      providers: { typescript: {} }
"#;
        assert!(
            EffectiveProjectConfig::from_source(root.as_path(), duplicate_ids)
                .unwrap_err()
                .contains("duplicate id")
        );
    }
}
