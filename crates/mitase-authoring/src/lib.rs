#![forbid(unsafe_code)]

use mitase_spec_model::{
    ArtifactBinding, ArtifactTarget, ArtifactTargetLifecycle, BindingRole, BoundTargetRef,
    Contract, ContractKind, ContractParticipant, Criterion, CriterionKind, ExactSelector, Feature,
    ItemStatus, LocalAnchorKind, LocalId, OwnershipScope, OwnershipSelector, Philosophy, Policy,
    Principle, Priority, Proof, ProofRef, RepoPath, Requirement, Rule, RuleAppliesTo, RuleLevel,
    SemanticDocument, SpecAnchor, SpecId, TargetClaim, TestQualifiers,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, error::Error, fmt};

type DeferredProofOwners = (
    SpecId,
    Criterion,
    Vec<(LocalId, Vec<String>, Option<String>, Option<BoundTargetRef>)>,
);

/// The source contract is selected by the collection keys. It has no
/// per-document discriminator: the serialized semantic graph is derived.
pub const AUTHORING_SCHEMA: &str = "mitase/authoring/v3";
pub const NORMALIZATION_CONTRACT_VERSION: &str = "mitase/normalization-result/v2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoringDocument {
    source: Source,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    #[serde(default)]
    philosophies: BTreeMap<String, PhilosophyInput>,
    #[serde(default)]
    policies: BTreeMap<String, PolicyInput>,
    #[serde(default)]
    requirements: BTreeMap<String, RequirementInput>,
    #[serde(default)]
    features: BTreeMap<String, FeatureInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct PhilosophyInput {
    #[serde(default)]
    description: String,
    #[serde(default)]
    statement: Option<String>,
    #[serde(default)]
    applies_to: Vec<String>,
    #[serde(default)]
    documents: Vec<String>,
    #[serde(default)]
    principles: BTreeMap<String, PrincipleInput>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct PrincipleInput {
    statement: String,
    #[serde(default)]
    applies_to: Vec<String>,
    #[serde(default)]
    documents: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyInput {
    #[serde(default)]
    description: String,
    #[serde(default)]
    statement: Option<String>,
    #[serde(default = "default_rule_level")]
    level: RuleLevel,
    #[serde(default)]
    governed_by: Vec<String>,
    #[serde(default)]
    applies_to: Vec<BindingRole>,
    #[serde(default)]
    documents: Vec<String>,
    #[serde(default)]
    enforced_by: Vec<String>,
    #[serde(default)]
    evidenced_by: Vec<String>,
    #[serde(default)]
    rules: BTreeMap<String, RuleInput>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleInput {
    statement: String,
    #[serde(default = "default_rule_level")]
    level: RuleLevel,
    #[serde(default)]
    governed_by: Vec<String>,
    #[serde(default)]
    applies_to: Vec<BindingRole>,
    #[serde(default)]
    documents: Vec<String>,
    #[serde(default)]
    enforced_by: Vec<String>,
    #[serde(default)]
    evidenced_by: Vec<String>,
}
fn default_rule_level() -> RuleLevel {
    RuleLevel::Must
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequirementInput {
    #[serde(default)]
    description: String,
    #[serde(default)]
    status: Option<DeclaredStatus>,
    #[serde(default)]
    governed_by: Vec<String>,
    #[serde(default)]
    statement: Option<String>,
    #[serde(default)]
    kind: Option<CriterionKind>,
    #[serde(default)]
    implements: RefList,
    #[serde(default)]
    verifies: RefList,
    #[serde(default)]
    proofs: Option<BTreeMap<String, ProofInput>>,
    #[serde(default)]
    when: Vec<String>,
    #[serde(default)]
    contract: Option<String>,
    #[serde(default)]
    criteria: BTreeMap<String, CriterionInput>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(untagged)]
enum RefList {
    One(String),
    Many(Vec<String>),
    #[default]
    None,
}
impl RefList {
    fn values(&self, field: &str) -> Result<Vec<String>, NormalizationError> {
        let values = match self {
            Self::One(value) => vec![value.clone()],
            Self::Many(values) => values.clone(),
            Self::None => Vec::new(),
        };
        if matches!(self, Self::Many(_)) && values.is_empty() {
            return Err(NormalizationError::Invalid {
                message: format!("{field} must be a non-empty reference or list"),
            });
        }
        Ok(values)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum DeclaredStatus {
    Current,
    Planned,
}
impl DeclaredStatus {
    fn semantic(self) -> ItemStatus {
        match self {
            Self::Current => ItemStatus::Implemented,
            Self::Planned => ItemStatus::Planned,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct CriterionInput {
    statement: String,
    #[serde(default)]
    status: Option<DeclaredStatus>,
    #[serde(default)]
    kind: Option<CriterionKind>,
    #[serde(default)]
    governed_by: Vec<String>,
    #[serde(default)]
    implements: RefList,
    #[serde(default)]
    verifies: RefList,
    #[serde(default)]
    proofs: Option<BTreeMap<String, ProofInput>>,
    #[serde(default)]
    when: Vec<String>,
    #[serde(default)]
    contract: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProofInput {
    #[serde(default)]
    verifies: RefList,
    #[serde(default)]
    observation: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureInput {
    #[serde(default)]
    description: String,
    #[serde(default)]
    status: Option<DeclaredStatus>,
    #[serde(default)]
    targets: BTreeMap<String, TargetInput>,
    #[serde(default)]
    owns: Vec<String>,
    #[serde(default)]
    facets: BTreeMap<String, Vec<String>>,
    /// Public exact artifact reference to the target alias it exposes.
    #[serde(default)]
    exposes: BTreeMap<String, String>,
    #[serde(default)]
    contracts: BTreeMap<String, ContractInput>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum TargetInput {
    Reference(String),
    Details(TargetDetails),
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct TargetDetails {
    #[serde(rename = "ref")]
    reference: String,
    #[serde(default)]
    lifecycle: ArtifactTargetLifecycle,
    #[serde(default)]
    generated_from: RefList,
}
impl TargetInput {
    fn reference(&self) -> &str {
        match self {
            Self::Reference(reference) => reference,
            Self::Details(details) => &details.reference,
        }
    }
    fn lifecycle(&self) -> ArtifactTargetLifecycle {
        match self {
            Self::Reference(_) => ArtifactTargetLifecycle::Present,
            Self::Details(details) => details.lifecycle,
        }
    }
    fn generated_from(&self) -> Result<Vec<String>, NormalizationError> {
        match self {
            Self::Reference(_) => Ok(Vec::new()),
            Self::Details(details) => Ok(match &details.generated_from {
                RefList::One(value) => vec![value.clone()],
                RefList::Many(values) => values.clone(),
                RefList::None => Vec::new(),
            }),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractInput {
    source: String,
    #[serde(default)]
    kind: Option<ContractKind>,
    participants: BTreeMap<String, String>,
}

impl AuthoringDocument {
    pub fn parse(source: &str) -> Result<Self, String> {
        let value: serde_yaml::Value =
            serde_yaml::from_str(source).map_err(|error| error.to_string())?;
        let root = value
            .as_mapping()
            .ok_or_else(|| "authoring document must be a mapping".to_string())?;
        if root.is_empty() {
            return Err("authoring document must contain at least one typed collection".into());
        }
        if root.contains_key(serde_yaml::Value::String("schema".into())) {
            return Err(
                "per-document schema is not part of authoring v3; collections define item types"
                    .into(),
            );
        }
        let parsed: Source = serde_yaml::from_value(value).map_err(|error| error.to_string())?;
        if parsed.philosophies.is_empty()
            && parsed.policies.is_empty()
            && parsed.requirements.is_empty()
            && parsed.features.is_empty()
        {
            return Err(
                "authoring document must contain at least one non-empty typed collection".into(),
            );
        }
        Ok(Self { source: parsed })
    }

    /// Merge independently authored files into one graph before resolving
    /// cross-file `spec:` references. Duplicate IDs remain an error.
    pub fn combine(documents: impl IntoIterator<Item = Self>) -> Result<Self, NormalizationError> {
        let mut source = Source {
            philosophies: BTreeMap::new(),
            policies: BTreeMap::new(),
            requirements: BTreeMap::new(),
            features: BTreeMap::new(),
        };
        for document in documents {
            merge_collection(
                &mut source.philosophies,
                document.source.philosophies,
                "philosophies",
            )?;
            merge_collection(&mut source.policies, document.source.policies, "policies")?;
            merge_collection(
                &mut source.requirements,
                document.source.requirements,
                "requirements",
            )?;
            merge_collection(&mut source.features, document.source.features, "features")?;
        }
        Ok(Self { source })
    }

    pub fn source_items(&self) -> Vec<(String, String)> {
        self.source
            .philosophies
            .keys()
            .map(|id| ("philosophies".into(), id.clone()))
            .chain(
                self.source
                    .policies
                    .keys()
                    .map(|id| ("policies".into(), id.clone())),
            )
            .chain(
                self.source
                    .requirements
                    .keys()
                    .map(|id| ("requirements".into(), id.clone())),
            )
            .chain(
                self.source
                    .features
                    .keys()
                    .map(|id| ("features".into(), id.clone())),
            )
            .collect()
    }

    pub fn normalize(&self) -> Result<NormalizationResult, NormalizationError> {
        let mut documents = Vec::new();
        let mut features = Vec::new();
        let mut feature_aliases: BTreeMap<(SpecId, LocalId), (usize, usize, LocalId)> =
            BTreeMap::new();
        let mut direct_targets: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
        let mut generated_relations = Vec::new();
        let mut applied_defaults = Vec::new();

        for (id, input) in &self.source.features {
            let feature_id = spec_id(id)?;
            let mut target_groups: BTreeMap<(String, BindingRole), Vec<ArtifactTarget>> =
                BTreeMap::new();
            let mut alias_to_facet = BTreeMap::new();
            for (facet, aliases) in &input.facets {
                for alias in aliases {
                    if !input.targets.contains_key(alias) {
                        return Err(NormalizationError::Invalid {
                            message: format!(
                                "feature {id} facet {facet} refers to unknown target alias {alias}"
                            ),
                        });
                    }
                    if alias_to_facet
                        .insert(alias.clone(), facet.clone())
                        .is_some()
                    {
                        return Err(NormalizationError::Invalid {
                            message: format!(
                                "feature {id} target {alias} is assigned to more than one facet"
                            ),
                        });
                    }
                }
            }
            for (alias, target_input) in &input.targets {
                let target_id = local_id(alias)?;
                let reference = target_input.reference();
                let parsed = parse_artifact_ref(reference)?;
                let (path, selector, adapter, provider) = target_parts(&parsed)?;
                let facet = alias_to_facet.get(alias).cloned().unwrap_or_default();
                let role = if !target_input.generated_from()?.is_empty()
                    || matches!(target_input, TargetInput::Details(details) if !matches!(details.generated_from, RefList::None))
                {
                    BindingRole::Generated
                } else {
                    BindingRole::Implementation
                };
                let target = ArtifactTarget {
                    id: target_id.clone(),
                    adapter,
                    path: path.clone(),
                    selector,
                    provider,
                    lifecycle: target_input.lifecycle(),
                    claims: Vec::new(),
                };
                target_groups.entry((facet, role)).or_default().push(target);
                let sources = target_input.generated_from()?;
                if role == BindingRole::Generated {
                    generated_relations.push((feature_id.clone(), target_id, sources));
                }
                // The final binding location is assigned after grouping.
            }
            let mut facet_group_counts = BTreeMap::<String, usize>::new();
            for (facet, _) in target_groups.keys() {
                *facet_group_counts.entry(facet.clone()).or_default() += 1;
            }
            let mut bindings = Vec::new();
            for ((facet, role), targets) in target_groups {
                let base_id = if facet.is_empty() {
                    "implementation".to_string()
                } else {
                    safe_local_id(&facet, "facet").0
                };
                let binding_id = if facet_group_counts.get(&facet).copied().unwrap_or_default() > 1
                {
                    let role_name = match role {
                        BindingRole::Generated => "generated",
                        BindingRole::Implementation => "implementation",
                        _ => "target",
                    };
                    safe_local_id(&format!("{base_id}-{role_name}"), "binding")
                } else if facet.is_empty() && role != BindingRole::Implementation {
                    safe_local_id(
                        &format!(
                            "{base_id}-{}",
                            match role {
                                BindingRole::Generated => "generated",
                                BindingRole::Implementation => "implementation",
                                _ => "target",
                            }
                        ),
                        "binding",
                    )
                } else {
                    LocalId(base_id)
                };
                let binding_index = bindings.len();
                for target in &targets {
                    let key = (feature_id.clone(), target.id.clone());
                    feature_aliases
                        .insert(key, (features.len(), binding_index, binding_id.clone()));
                    let source_ref = input
                        .targets
                        .get(&target.id.0)
                        .expect("target alias has source ref");
                    direct_targets
                        .entry(canonical_ref(source_ref.reference()))
                        .or_default()
                        .push((features.len(), binding_index));
                }
                bindings.push(ArtifactBinding {
                    id: binding_id,
                    role,
                    facet,
                    responsibility: String::new(),
                    owns: Vec::new(),
                    targets,
                });
            }
            for (exposed_ref, target_alias) in &input.exposes {
                let alias = local_id(target_alias)?;
                let (binding_index, binding_id) = feature_aliases
                    .get(&(feature_id.clone(), alias.clone()))
                    .map(|(_, binding_index, binding_id)| (*binding_index, binding_id.clone()))
                    .ok_or_else(|| NormalizationError::Invalid {
                        message: format!(
                            "unknown exposed target alias {target_alias} in feature {id}"
                        ),
                    })?;
                let parsed = parse_artifact_ref(exposed_ref)?;
                let (path, selector, adapter, provider) = target_parts(&parsed)?;
                let target = BoundTargetRef {
                    binding: SpecAnchor {
                        item: feature_id.clone(),
                        kind: LocalAnchorKind::Binding,
                        local_id: binding_id,
                    },
                    target_id: alias,
                };
                bindings[binding_index].targets.push(ArtifactTarget {
                    id: safe_local_id(&format!("exposes-{}", parsed.canonical), "exposure"),
                    adapter,
                    path,
                    selector,
                    provider,
                    lifecycle: Default::default(),
                    claims: vec![TargetClaim::Exposes { target }],
                });
            }
            if !input.owns.is_empty() {
                if bindings.is_empty() {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "feature {id} has ownership scopes but no implementation target"
                        ),
                    });
                }
                let binding = &mut bindings[0];
                for (index, reference) in input.owns.iter().enumerate() {
                    let parsed = parse_ownership_ref(reference)?;
                    let (path, selector, adapter) = ownership_parts(&parsed)?;
                    binding.owns.push(OwnershipScope {
                        id: LocalId(format!("scope-{}", index + 1)),
                        adapter,
                        path,
                        selector,
                        supports: Vec::new(),
                    });
                }
            }
            let mut contracts = Vec::new();
            for (contract_id, value) in &input.contracts {
                let id = local_id(contract_id)?;
                let source = if value.source.starts_with("spec:") {
                    target_ref(&value.source, &feature_id, &feature_aliases)?
                } else {
                    let parsed = parse_artifact_ref(&value.source)?;
                    let (path, selector, adapter, provider) = target_parts(&parsed)?;
                    let binding_id = safe_local_id(&format!("contract-{contract_id}"), "source");
                    let target_id = LocalId("source".into());
                    bindings.push(ArtifactBinding {
                        id: binding_id.clone(),
                        role: BindingRole::ContractSource,
                        facet: String::new(),
                        responsibility: String::new(),
                        owns: Vec::new(),
                        targets: vec![ArtifactTarget {
                            id: target_id.clone(),
                            adapter,
                            path,
                            selector,
                            provider,
                            lifecycle: Default::default(),
                            claims: Vec::new(),
                        }],
                    });
                    BoundTargetRef {
                        binding: SpecAnchor {
                            item: feature_id.clone(),
                            kind: LocalAnchorKind::Binding,
                            local_id: binding_id,
                        },
                        target_id,
                    }
                };
                let participants = value
                    .participants
                    .iter()
                    .map(|(role, reference)| {
                        Ok(ContractParticipant {
                            target: target_ref(reference, &feature_id, &feature_aliases)?,
                            role: role.clone(),
                        })
                    })
                    .collect::<Result<Vec<_>, NormalizationError>>()?;
                let distinct = participants
                    .iter()
                    .map(|participant| &participant.target)
                    .collect::<std::collections::BTreeSet<_>>();
                if distinct.len() < 2 {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "feature {id} contract {contract_id} requires two distinct participants"
                        ),
                    });
                }
                contracts.push(Contract {
                    id,
                    kind: value.kind.unwrap_or(ContractKind::Custom),
                    source,
                    participants,
                    guarantees: Vec::new(),
                });
            }
            if input.status.is_none() {
                applied_defaults.push(format!("features.{id}.status=current"));
            }
            features.push(Feature {
                id: feature_id,
                title: id.clone(),
                summary: input.description.clone(),
                status: input.status.unwrap_or(DeclaredStatus::Current).semantic(),
                bindings,
                contracts,
            });
        }

        for (feature_id, target_id, sources) in generated_relations {
            let (feature_index, binding_index, binding_id) = feature_aliases
                .get(&(feature_id.clone(), target_id.clone()))
                .cloned()
                .ok_or_else(|| NormalizationError::Invalid {
                    message: format!("generated target {feature_id}#{target_id} was not indexed"),
                })?;
            let _ = binding_id;
            let mut resolved_sources = Vec::new();
            for source in sources {
                resolved_sources.push(target_ref(&source, &feature_id, &feature_aliases)?);
            }
            let target = features[feature_index].bindings[binding_index]
                .targets
                .iter_mut()
                .find(|target| target.id == target_id)
                .expect("indexed generated target");
            target.claims.push(TargetClaim::GeneratedFrom {
                targets: resolved_sources,
            });
        }

        let mut requirements = Vec::new();
        let mut verification_targets: Vec<DeferredProofOwners> = Vec::new();
        for (id, input) in &self.source.requirements {
            let requirement_id = spec_id(id)?;
            let (criterion_inputs, direct_statement) = if let Some(statement) = &input.statement {
                if !input.criteria.is_empty() {
                    return Err(NormalizationError::Invalid {
                        message: format!("requirement {id} cannot combine statement and criteria"),
                    });
                }
                let one = CriterionInput {
                    statement: statement.clone(),
                    status: None,
                    kind: input.kind,
                    governed_by: input.governed_by.clone(),
                    implements: input.implements.clone(),
                    verifies: input.verifies.clone(),
                    proofs: input.proofs.clone(),
                    when: input.when.clone(),
                    contract: input.contract.clone(),
                };
                (vec![("default".to_string(), one)], true)
            } else {
                if input.kind.is_some()
                    || !matches!(input.implements, RefList::None)
                    || !matches!(input.verifies, RefList::None)
                    || input.proofs.is_some()
                    || !input.when.is_empty()
                    || input.contract.is_some()
                {
                    return Err(NormalizationError::Invalid {
                        message: format!("requirement {id} has criterion fields but no statement"),
                    });
                }
                if input.criteria.len() < 2 {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "requirement {id} must define statement or at least two independent criteria"
                        ),
                    });
                }
                (
                    input
                        .criteria
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect(),
                    false,
                )
            };
            let mut criteria = Vec::new();
            for (criterion_id, value) in criterion_inputs {
                ensure_nonempty_statement(
                    &value.statement,
                    format!("requirement {id} criterion {criterion_id}"),
                )?;
                let local = local_id(&criterion_id)?;
                let anchor = SpecAnchor {
                    item: requirement_id.clone(),
                    kind: LocalAnchorKind::Criterion,
                    local_id: local.clone(),
                };
                if value.proofs.is_some() && !matches!(value.verifies, RefList::None) {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "criterion {id}#{criterion_id} cannot combine verifies with proofs"
                        ),
                    });
                }
                let criterion_status = value
                    .status
                    .unwrap_or(input.status.unwrap_or(DeclaredStatus::Current));
                if input.status == Some(DeclaredStatus::Planned)
                    && criterion_status == DeclaredStatus::Current
                {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "planned requirement {id} cannot contain current criterion {criterion_id}"
                        ),
                    });
                }
                let proof_verifications = if let Some(proofs) = &value.proofs {
                    if proofs.len() < 2 {
                        return Err(NormalizationError::Invalid {
                            message: format!(
                                "criterion {id}#{criterion_id} proofs require at least two independent boundaries"
                            ),
                        });
                    }
                    proofs
                        .iter()
                        .map(|(proof_id, proof)| {
                            let observation = proof
                                .observation
                                .as_deref()
                                .map(str::trim)
                                .filter(|value| !value.is_empty())
                                .map(str::to_owned);
                            if proof.observation.is_some() && observation.is_none() {
                                return Err(NormalizationError::Invalid {
                                    message: format!(
                                        "proof {proof_id} observation must not be empty"
                                    ),
                                });
                            }
                            if observation.is_some() && proof.scope.is_some() {
                                return Err(NormalizationError::Invalid {
                                    message: format!(
                                        "proof {proof_id} cannot combine observation and scope"
                                    ),
                                });
                            }
                            let scope = proof
                                .scope
                                .as_deref()
                                .map(|reference| {
                                    target_ref(reference, &requirement_id, &feature_aliases)
                                })
                                .transpose()?;
                            Ok((
                                local_id(proof_id)?,
                                proof.verifies.values("proof.verifies")?,
                                observation,
                                scope,
                            ))
                        })
                        .collect::<Result<Vec<_>, NormalizationError>>()?
                } else {
                    vec![(
                        LocalId("default".into()),
                        value.verifies.values("verifies")?,
                        None,
                        None,
                    )]
                };
                let proofs = proof_verifications
                    .iter()
                    .map(|(proof_id, _, observation, scope)| Proof {
                        id: proof_id.clone(),
                        observation: observation.clone(),
                        scope: scope.clone(),
                    })
                    .collect();
                let mut governed_by = input
                    .governed_by
                    .iter()
                    .map(|reference| parse_anchor(reference))
                    .collect::<Result<Vec<_>, _>>()?;
                governed_by.extend(
                    value
                        .governed_by
                        .iter()
                        .map(|reference| parse_anchor(reference))
                        .collect::<Result<Vec<_>, _>>()?,
                );
                let criterion = Criterion {
                    id: local,
                    status: criterion_status.semantic(),
                    kind: value.kind.unwrap_or(CriterionKind::Behavior),
                    statement: value.statement.clone(),
                    governed_by,
                    when: normalize_when(&value.when)?,
                    proofs,
                };
                if let Some(contract_ref) = &value.contract {
                    let (feature_id, contract_id) = parse_spec_contract(contract_ref)?;
                    let feature = features
                        .iter_mut()
                        .find(|feature| feature.id == feature_id)
                        .ok_or_else(|| NormalizationError::Invalid {
                            message: format!("unresolved contract reference {contract_ref}"),
                        })?;
                    let contract = feature
                        .contracts
                        .iter_mut()
                        .find(|contract| contract.id == contract_id)
                        .ok_or_else(|| NormalizationError::Invalid {
                            message: format!("unresolved contract reference {contract_ref}"),
                        })?;
                    contract.guarantees.push(anchor.clone());
                }
                let implementations = value.implements.values("implements")?;
                for reference in implementations {
                    if let Some((feature, alias)) = parse_spec_target(&reference)? {
                        let index = feature_aliases
                            .get(&(feature.clone(), alias.clone()))
                            .cloned()
                            .ok_or_else(|| NormalizationError::Invalid {
                                message: format!("unresolved feature target reference {reference}"),
                            })?;
                        let target = features
                            .get_mut(index.0)
                            .and_then(|feature| feature.bindings.get_mut(index.1))
                            .and_then(|binding| {
                                binding.targets.iter_mut().find(|target| target.id == alias)
                            })
                            .ok_or_else(|| NormalizationError::Invalid {
                                message: format!("unresolved feature target reference {reference}"),
                            })?;
                        target.claims.push(TargetClaim::Satisfies {
                            criterion: anchor.clone(),
                        });
                    } else {
                        let parsed = parse_artifact_ref(&reference)?;
                        let key = canonical_ref(&reference);
                        let matches = direct_targets.get(&key).cloned().unwrap_or_default();
                        let (feature_index, binding_index) = if matches.len() == 1 {
                            matches[0]
                        } else if matches.len() > 1 {
                            return Err(NormalizationError::Invalid {
                                message: format!(
                                    "artifact {reference} has multiple explicit Feature owners"
                                ),
                            });
                        } else {
                            let (path, selector, adapter, provider) = target_parts(&parsed)?;
                            let synthetic_id = structural_feature_id(&key);
                            let target_id = LocalId("implementation".into());
                            let feature = Feature {
                                id: synthetic_id,
                                title: String::new(),
                                summary: String::new(),
                                status: ItemStatus::Implemented,
                                bindings: vec![ArtifactBinding {
                                    id: LocalId("implementation".into()),
                                    role: BindingRole::Implementation,
                                    facet: String::new(),
                                    responsibility: String::new(),
                                    owns: Vec::new(),
                                    targets: vec![ArtifactTarget {
                                        id: target_id,
                                        adapter,
                                        path,
                                        selector,
                                        provider,
                                        lifecycle: Default::default(),
                                        claims: Vec::new(),
                                    }],
                                }],
                                contracts: Vec::new(),
                            };
                            features.push(feature);
                            let inserted = (features.len() - 1, 0);
                            direct_targets
                                .entry(key.clone())
                                .or_default()
                                .push(inserted);
                            inserted
                        };
                        let target = &mut features[feature_index].bindings[binding_index]
                            .targets
                            .iter_mut()
                            .find(|target| {
                                target.path == parsed.path && target.selector == parsed.selector
                            })
                            .expect("resolved target identity");
                        target.claims.push(TargetClaim::Satisfies {
                            criterion: anchor.clone(),
                        });
                    }
                }
                verification_targets.push((
                    requirement_id.clone(),
                    criterion.clone(),
                    proof_verifications,
                ));
                criteria.push(criterion);
            }
            if input.status.is_none() {
                applied_defaults.push(format!("requirements.{id}.status=current"));
            }
            if direct_statement {
                applied_defaults.push(format!("requirements.{id}.criterion=default"));
            }
            requirements.push(Requirement {
                id: requirement_id,
                title: id.clone(),
                description: input.description.clone(),
                priority: Priority::Medium,
                status: input.status.unwrap_or(DeclaredStatus::Current).semantic(),
                criteria,
                bindings: Vec::new(),
            });
        }
        for (requirement_id, criterion, proofs) in verification_targets {
            let criterion_anchor = SpecAnchor {
                item: requirement_id.clone(),
                kind: LocalAnchorKind::Criterion,
                local_id: criterion.id.clone(),
            };
            let requirement = requirements
                .iter_mut()
                .find(|requirement| requirement.id == requirement_id)
                .expect("requirement present");
            for (proof_id, references, _, _) in proofs {
                if references.is_empty() {
                    continue;
                }
                let targets = references
                    .iter()
                    .enumerate()
                    .map(|(index, reference)| {
                        let parsed = parse_artifact_ref(reference)?;
                        let (path, selector, adapter, provider) = target_parts(&parsed)?;
                        Ok(ArtifactTarget {
                            id: LocalId(format!("owner-{}", index + 1)),
                            adapter,
                            path,
                            selector,
                            provider,
                            lifecycle: Default::default(),
                            claims: vec![TargetClaim::Verifies {
                                proof: ProofRef {
                                    criterion: criterion_anchor.clone(),
                                    id: proof_id.clone(),
                                },
                            }],
                        })
                    })
                    .collect::<Result<Vec<_>, NormalizationError>>()?;
                requirement.bindings.push(ArtifactBinding {
                    id: LocalId(format!("proof-{}-{}", criterion.id.0, proof_id.0)),
                    role: BindingRole::Verification,
                    facet: String::new(),
                    responsibility: String::new(),
                    owns: Vec::new(),
                    targets,
                });
            }
        }

        for (id, input) in &self.source.philosophies {
            let philosophy_id = spec_id(id)?;
            let principle_inputs = if let Some(statement) = &input.statement {
                if !input.principles.is_empty() {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "philosophy {id} cannot combine statement with principles"
                        ),
                    });
                }
                vec![(
                    "default".to_owned(),
                    PrincipleInput {
                        statement: statement.clone(),
                        applies_to: input.applies_to.clone(),
                        documents: input.documents.clone(),
                    },
                )]
            } else {
                if !input.applies_to.is_empty() || !input.documents.is_empty() {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "philosophy {id} direct principle fields require statement"
                        ),
                    });
                }
                if input.principles.len() < 2 {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "philosophy {id} must define statement or at least two independent principles"
                        ),
                    });
                }
                input
                    .principles
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            };
            let principles = principle_inputs
                .iter()
                .map(|(principle_id, principle)| {
                    ensure_nonempty_statement(
                        &principle.statement,
                        format!("philosophy {id} principle {principle_id}"),
                    )?;
                    Ok(Principle {
                        id: local_id(principle_id)?,
                        statement: principle.statement.clone(),
                        applies_to: principle.applies_to.clone(),
                    })
                })
                .collect::<Result<Vec<_>, NormalizationError>>()?;
            let mut bindings = Vec::new();
            for (principle_id, principle) in &principle_inputs {
                if !principle.documents.is_empty() {
                    let anchor = SpecAnchor {
                        item: philosophy_id.clone(),
                        kind: LocalAnchorKind::Principle,
                        local_id: local_id(principle_id)?,
                    };
                    bindings.push(relation_binding(
                        BindingRole::Documentation,
                        &format!("documents-{principle_id}"),
                        &principle.documents,
                        TargetClaim::Documents { anchor },
                    )?);
                }
            }
            documents.push(SemanticDocument::Philosophies {
                namespace: "specification".into(),
                category: "Philosophies".into(),
                philosophies: vec![Philosophy {
                    id: philosophy_id,
                    title: id.clone(),
                    summary: input.description.clone(),
                    principles,
                    bindings,
                }],
            });
        }
        for (id, input) in &self.source.policies {
            let policy_id = spec_id(id)?;
            let rule_inputs = if let Some(statement) = &input.statement {
                if !input.rules.is_empty() {
                    return Err(NormalizationError::Invalid {
                        message: format!("policy {id} cannot combine statement with rules"),
                    });
                }
                vec![(
                    "default".to_owned(),
                    RuleInput {
                        statement: statement.clone(),
                        level: input.level,
                        governed_by: input.governed_by.clone(),
                        applies_to: input.applies_to.clone(),
                        documents: input.documents.clone(),
                        enforced_by: input.enforced_by.clone(),
                        evidenced_by: input.evidenced_by.clone(),
                    },
                )]
            } else {
                if input.level != RuleLevel::Must
                    || !input.governed_by.is_empty()
                    || !input.applies_to.is_empty()
                    || !input.documents.is_empty()
                    || !input.enforced_by.is_empty()
                    || !input.evidenced_by.is_empty()
                {
                    return Err(NormalizationError::Invalid {
                        message: format!("policy {id} direct rule fields require statement"),
                    });
                }
                if input.rules.len() < 2 {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "policy {id} must define statement or at least two independent rules"
                        ),
                    });
                }
                input
                    .rules
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            };
            let rules = rule_inputs
                .iter()
                .map(|(rule_id, rule)| {
                    ensure_nonempty_statement(
                        &rule.statement,
                        format!("policy {id} rule {rule_id}"),
                    )?;
                    Ok(Rule {
                        id: local_id(rule_id)?,
                        level: rule.level,
                        statement: rule.statement.clone(),
                        governed_by: rule
                            .governed_by
                            .iter()
                            .map(|reference| parse_anchor(reference))
                            .collect::<Result<Vec<_>, _>>()?,
                        applies_to: RuleAppliesTo {
                            roles: rule.applies_to.clone(),
                        },
                        enforcement: None,
                    })
                })
                .collect::<Result<Vec<_>, NormalizationError>>()?;
            let mut bindings = Vec::new();
            for (rule_id, rule) in &rule_inputs {
                let anchor = SpecAnchor {
                    item: policy_id.clone(),
                    kind: LocalAnchorKind::Rule,
                    local_id: local_id(rule_id)?,
                };
                if !rule.documents.is_empty() {
                    bindings.push(relation_binding(
                        BindingRole::Documentation,
                        &format!("documents-{rule_id}"),
                        &rule.documents,
                        TargetClaim::Documents {
                            anchor: anchor.clone(),
                        },
                    )?);
                }
                if !rule.enforced_by.is_empty() {
                    bindings.push(relation_binding(
                        BindingRole::Enforcement,
                        &format!("enforces-{rule_id}"),
                        &rule.enforced_by,
                        TargetClaim::Enforces {
                            rule: anchor.clone(),
                        },
                    )?);
                }
                if !rule.evidenced_by.is_empty() {
                    bindings.push(relation_binding(
                        BindingRole::Evidence,
                        &format!("evidence-{rule_id}"),
                        &rule.evidenced_by,
                        TargetClaim::Evidences { anchor },
                    )?);
                }
            }
            documents.push(SemanticDocument::Policies {
                namespace: "specification".into(),
                category: "Policies".into(),
                policies: vec![Policy {
                    id: policy_id,
                    title: id.clone(),
                    summary: input.description.clone(),
                    description: input.description.clone(),
                    rules,
                    bindings,
                }],
            });
        }
        if !requirements.is_empty() {
            documents.push(SemanticDocument::Requirements {
                namespace: "specification".into(),
                category: "Requirements".into(),
                requirements,
            });
        }
        if !features.is_empty() {
            documents.push(SemanticDocument::Features {
                namespace: "specification".into(),
                category: "Features".into(),
                features,
            });
        }
        Ok(NormalizationResult {
            semantic: documents,
            provenance: NormalizationProvenance {
                source_schema: AUTHORING_SCHEMA.into(),
                applied_defaults,
                inferred: Vec::new(),
            },
        })
    }
}

fn merge_collection<T>(
    target: &mut BTreeMap<String, T>,
    values: BTreeMap<String, T>,
    kind: &str,
) -> Result<(), NormalizationError> {
    for (id, value) in values {
        if target.insert(id.clone(), value).is_some() {
            return Err(NormalizationError::Invalid {
                message: format!("duplicate {kind} ID {id} across specification files"),
            });
        }
    }
    Ok(())
}

fn relation_binding(
    role: BindingRole,
    id: &str,
    refs: &[String],
    claim: TargetClaim,
) -> Result<ArtifactBinding, NormalizationError> {
    let targets = refs
        .iter()
        .enumerate()
        .map(|(index, reference)| {
            let parsed = parse_artifact_ref(reference)?;
            let (path, selector, adapter, provider) = target_parts(&parsed)?;
            Ok(ArtifactTarget {
                id: LocalId(format!("target-{}", index + 1)),
                adapter,
                path,
                selector,
                provider,
                lifecycle: Default::default(),
                claims: vec![claim.clone()],
            })
        })
        .collect::<Result<Vec<_>, NormalizationError>>()?;
    Ok(ArtifactBinding {
        id: LocalId(id.into()),
        role,
        facet: String::new(),
        responsibility: String::new(),
        owns: Vec::new(),
        targets,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArtifactRef {
    path: RepoPath,
    selector: ExactSelector,
    provider: Option<String>,
    canonical: String,
}
fn parse_artifact_ref(value: &str) -> Result<ArtifactRef, NormalizationError> {
    let (path, fragment) = value.split_once('#').unwrap_or((value, "file"));
    let path = RepoPath::new(path).map_err(|message| NormalizationError::Invalid {
        message: format!("invalid artifact reference {value}: {message}"),
    })?;
    let mut fragments = fragment.split('&');
    let selector_fragment = fragments.next().unwrap_or("file");
    let mut qualifiers = BTreeMap::<&str, &str>::new();
    let qualifier_fragments = fragments.collect::<Vec<_>>();
    for (position, qualifier) in qualifier_fragments.iter().enumerate() {
        let (key, raw_value) =
            qualifier
                .split_once('=')
                .ok_or_else(|| NormalizationError::Invalid {
                    message: format!("invalid artifact qualifier in {value}"),
                })?;
        if !matches!(
            key,
            "provider" | "harness" | "suite" | "project" | "runner" | "line"
        ) {
            return Err(NormalizationError::Invalid {
                message: format!("unknown artifact qualifier {key} in {value}"),
            });
        }
        if qualifiers.insert(key, raw_value).is_some() {
            return Err(NormalizationError::Invalid {
                message: format!("duplicate artifact qualifier {key} in {value}"),
            });
        }
        if key == "provider" && position + 1 != qualifier_fragments.len() {
            return Err(NormalizationError::Invalid {
                message: format!("provider must be the final artifact qualifier in {value}"),
            });
        }
    }
    let provider = qualifiers
        .get("provider")
        .map(|raw| percent_decode(raw))
        .transpose()?
        .map(|provider| provider.trim().to_owned());
    if provider.as_deref().is_some_and(str::is_empty) {
        return Err(NormalizationError::Invalid {
            message: "provider qualifier must not be empty".into(),
        });
    }
    let test_qualifiers = if selector_fragment == "file" {
        if qualifiers.keys().any(|key| *key != "provider") {
            return Err(NormalizationError::Invalid {
                message: format!("test qualifier used with file selector in {value}"),
            });
        }
        TestQualifiers::default()
    } else {
        let (kind, _encoded) =
            selector_fragment
                .split_once('=')
                .ok_or_else(|| NormalizationError::Invalid {
                    message: format!("invalid artifact selector in {value}"),
                })?;
        if kind != "test" && qualifiers.keys().any(|key| *key != "provider") {
            return Err(NormalizationError::Invalid {
                message: format!("native test qualifier used with {kind} selector in {value}"),
            });
        }
        if kind == "test" {
            let extension = path
                .as_path()
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_rust = extension == "rs";
            let is_js = matches!(
                extension.as_str(),
                "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts"
            );
            let has_harness = qualifiers.contains_key("harness");
            let has_js_qualifier = qualifiers.contains_key("suite")
                || qualifiers.contains_key("project")
                || qualifiers.contains_key("runner");
            if (has_harness && !is_rust) || (has_js_qualifier && !is_js) {
                return Err(NormalizationError::Invalid {
                    message: format!(
                        "native test qualifier does not apply to {} in {value}",
                        path.to_string_lossy()
                    ),
                });
            }
            if has_harness && has_js_qualifier {
                return Err(NormalizationError::Invalid {
                    message: format!(
                        "Rust and JS/TS test qualifiers cannot be combined in {value}"
                    ),
                });
            }
            let harness = qualifiers
                .get("harness")
                .map(|raw| percent_decode(raw))
                .transpose()?
                .map(|decoded| normalize_harness_qualifier(&decoded))
                .transpose()?;
            let suite = qualifiers
                .get("suite")
                .map(|raw| {
                    raw.split('/')
                        .map(percent_decode)
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?
                .unwrap_or_default();
            if suite.iter().any(String::is_empty) {
                return Err(NormalizationError::Invalid {
                    message: "suite qualifier must contain non-empty literal names".into(),
                });
            }
            let project = qualifiers
                .get("project")
                .map(|raw| {
                    let decoded = percent_decode(raw)?;
                    RepoPath::new(decoded).map_err(|message| NormalizationError::Invalid {
                        message: format!("invalid test project path: {message}"),
                    })
                })
                .transpose()?;
            let runner = qualifiers
                .get("runner")
                .map(|raw| percent_decode(raw))
                .transpose()?
                .map(|runner| runner.trim().to_ascii_lowercase());
            if runner.as_deref().is_some_and(str::is_empty) {
                return Err(NormalizationError::Invalid {
                    message: "runner qualifier must not be empty".into(),
                });
            }
            let line = qualifiers
                .get("line")
                .map(|raw| {
                    let decoded = percent_decode(raw)?;
                    let line =
                        decoded
                            .parse::<usize>()
                            .map_err(|_| NormalizationError::Invalid {
                                message: "line qualifier must be a positive one-based integer"
                                    .into(),
                            })?;
                    if line == 0 {
                        return Err(NormalizationError::Invalid {
                            message: "line qualifier must be a positive one-based integer".into(),
                        });
                    }
                    Ok(line)
                })
                .transpose()?;
            TestQualifiers {
                harness,
                suite,
                project,
                runner,
                line,
            }
        } else {
            TestQualifiers::default()
        }
    };
    let selector = if selector_fragment == "file" {
        ExactSelector::File
    } else {
        let (kind, encoded) = selector_fragment
            .split_once('=')
            .expect("selector shape checked above");
        let decoded = percent_decode(encoded)?;
        if decoded.is_empty() && kind != "pointer" {
            return Err(NormalizationError::Invalid {
                message: format!("empty {kind} selector in {value}"),
            });
        }
        match kind {
            "symbol" => ExactSelector::Symbol { name: decoded },
            "test" => ExactSelector::Test {
                name: decoded,
                qualifiers: test_qualifiers,
            },
            "check" => ExactSelector::Check { name: decoded },
            "heading" => ExactSelector::Heading { value: decoded },
            "pointer" => ExactSelector::JsonPointer { value: decoded },
            "marker" => ExactSelector::Marker { value: decoded },
            "operation" => {
                let (method, path) =
                    decoded
                        .split_once(' ')
                        .ok_or_else(|| NormalizationError::Invalid {
                            message: "OpenAPI operation must be METHOD%20/path".into(),
                        })?;
                ExactSelector::Operation {
                    method: method.to_ascii_uppercase(),
                    path: path.into(),
                }
            }
            _ => {
                return Err(NormalizationError::Invalid {
                    message: format!("unknown artifact selector {kind}"),
                });
            }
        }
    };
    let mut canonical = format!("{}#{}", path.to_string_lossy(), selector_key(&selector));
    if let Some(provider) = &provider {
        canonical.push_str("&provider=");
        canonical.push_str(&percent_encode(provider));
    }
    Ok(ArtifactRef {
        path,
        selector,
        provider,
        canonical,
    })
}
fn target_parts(
    reference: &ArtifactRef,
) -> Result<(RepoPath, ExactSelector, String, Option<String>), NormalizationError> {
    let extension = reference
        .path
        .as_path()
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let adapter = if matches!(reference.selector, ExactSelector::File) {
        "declared"
    } else {
        match extension.as_str() {
            "rs" => "rust",
            "ts" | "tsx" | "mts" | "cts" => "typescript",
            "js" | "jsx" | "mjs" | "cjs" => "javascript",
            "toml" if matches!(reference.selector, ExactSelector::Check { .. }) => "declared",
            "md" | "mdx" => "markdown",
            "html" => "html",
            "json" => "json",
            "yaml" | "yml"
                if matches!(
                    reference.selector,
                    ExactSelector::Operation { .. } | ExactSelector::JsonPointer { .. }
                ) =>
            {
                "openapi"
            }
            "yaml" | "yml" | "toml" => "declared",
            "py" => "python",
            "go" => "go",
            "sh" => "shell",
            _ => "declared",
        }
    };
    let adapter = reference.provider.as_deref().unwrap_or(adapter);
    Ok((
        reference.path.clone(),
        reference.selector.clone(),
        adapter.into(),
        reference.provider.clone(),
    ))
}
fn selector_key(selector: &ExactSelector) -> String {
    match selector {
        ExactSelector::File => "file".into(),
        ExactSelector::Symbol { name } => format!("symbol={}", percent_encode(name)),
        ExactSelector::Test { name, qualifiers } => {
            let mut key = format!("test={}", percent_encode(name));
            if let Some(harness) = &qualifiers.harness {
                key.push_str("&harness=");
                key.push_str(&percent_encode(harness));
            }
            if !qualifiers.suite.is_empty() {
                key.push_str("&suite=");
                key.push_str(
                    &qualifiers
                        .suite
                        .iter()
                        .map(|part| percent_encode(part))
                        .collect::<Vec<_>>()
                        .join("/"),
                );
            }
            if let Some(project) = &qualifiers.project {
                key.push_str("&project=");
                key.push_str(&percent_encode(&project.to_string_lossy()));
            }
            if let Some(runner) = &qualifiers.runner {
                key.push_str("&runner=");
                key.push_str(&percent_encode(runner));
            }
            if let Some(line) = qualifiers.line {
                key.push_str("&line=");
                key.push_str(&line.to_string());
            }
            key
        }
        ExactSelector::Check { name } => format!("check={}", percent_encode(name)),
        ExactSelector::Heading { value } => format!("heading={}", percent_encode(value)),
        ExactSelector::JsonPointer { value } => format!("pointer={}", percent_encode(value)),
        ExactSelector::Marker { value } => format!("marker={}", percent_encode(value)),
        ExactSelector::Operation { method, path } => format!(
            "operation={}%20{}",
            percent_encode(method),
            percent_encode(path)
        ),
    }
}

fn normalize_harness_qualifier(value: &str) -> Result<String, NormalizationError> {
    let (manifest, target) = value
        .split_once("::")
        .ok_or_else(|| NormalizationError::Invalid {
            message: "harness qualifier must be manifest-path::native-target".into(),
        })?;
    let manifest = RepoPath::new(manifest).map_err(|message| NormalizationError::Invalid {
        message: format!("invalid harness manifest path: {message}"),
    })?;
    if !manifest.to_string_lossy().ends_with("Cargo.toml") || target.trim().is_empty() {
        return Err(NormalizationError::Invalid {
            message: "harness qualifier must name a Cargo.toml and native target".into(),
        });
    }
    Ok(format!("{}::{}", manifest.to_string_lossy(), target.trim()))
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
fn canonical_ref(reference: &str) -> String {
    parse_artifact_ref(reference)
        .map(|parsed| parsed.canonical)
        .unwrap_or_else(|_| reference.to_string())
}
fn percent_decode(value: &str) -> Result<String, NormalizationError> {
    let bytes = value.as_bytes();
    let mut output = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(NormalizationError::Invalid {
                    message: "incomplete percent escape".into(),
                });
            }
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(|| NormalizationError::Invalid {
                    message: "invalid percent escape".into(),
                })?;
            output.push(hex);
            i += 3;
        } else {
            output.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(output).map_err(|_| NormalizationError::Invalid {
        message: "reference selector is not UTF-8".into(),
    })
}
fn parse_anchor(value: &str) -> Result<SpecAnchor, NormalizationError> {
    value
        .parse()
        .map_err(|message: String| NormalizationError::Invalid {
            message: format!("invalid specification anchor {value}: {message}"),
        })
}
fn parse_spec_target(value: &str) -> Result<Option<(SpecId, LocalId)>, NormalizationError> {
    let Some(value) = value.strip_prefix("spec:") else {
        return Ok(None);
    };
    let (item, local) =
        value
            .split_once("#target.")
            .ok_or_else(|| NormalizationError::Invalid {
                message: format!("invalid feature target reference {value}"),
            })?;
    Ok(Some((spec_id(item)?, local_id(local)?)))
}
fn parse_spec_contract(value: &str) -> Result<(SpecId, LocalId), NormalizationError> {
    let value = value
        .strip_prefix("spec:")
        .ok_or_else(|| NormalizationError::Invalid {
            message: format!("contract reference must start with spec:: {value}"),
        })?;
    let (item, local) =
        value
            .split_once("#contract.")
            .ok_or_else(|| NormalizationError::Invalid {
                message: format!("invalid contract reference {value}"),
            })?;
    Ok((spec_id(item)?, local_id(local)?))
}
fn target_ref(
    value: &str,
    current: &SpecId,
    aliases: &BTreeMap<(SpecId, LocalId), (usize, usize, LocalId)>,
) -> Result<BoundTargetRef, NormalizationError> {
    let (feature, alias) =
        parse_spec_target(value)?.ok_or_else(|| NormalizationError::Invalid {
            message: format!("contract target must use spec:<feature>#target.<alias>: {value}"),
        })?;
    let (_, _, binding_id) = aliases
        .get(&(feature.clone(), alias.clone()))
        .cloned()
        .ok_or_else(|| NormalizationError::Invalid {
            message: format!("unknown feature target {value} in {current}"),
        })?;
    Ok(BoundTargetRef {
        binding: SpecAnchor {
            item: feature,
            kind: LocalAnchorKind::Binding,
            local_id: binding_id,
        },
        target_id: alias,
    })
}
fn parse_ownership_ref(
    value: &str,
) -> Result<(RepoPath, String, OwnershipSelector), NormalizationError> {
    let (path, fragment) = value.split_once('#').unwrap_or((value, "file"));
    let path = RepoPath::new(path).map_err(|message| NormalizationError::Invalid { message })?;
    let selector = if fragment == "file" {
        OwnershipSelector::File
    } else if let Some(module) = fragment.strip_prefix("module=") {
        OwnershipSelector::Module {
            name: percent_decode(module)?,
        }
    } else {
        return Err(NormalizationError::Invalid {
            message: format!("ownership scope must be a file or named module: {value}"),
        });
    };
    let adapter = match path
        .as_path()
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
    {
        "rs" => "rust",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" => "javascript",
        "md" | "mdx" => "markdown",
        _ => "declared",
    }
    .into();
    Ok((path, adapter, selector))
}

fn normalize_when(values: &[String]) -> Result<Vec<String>, NormalizationError> {
    let mut normalized = values
        .iter()
        .map(|value| value.trim().to_owned())
        .collect::<Vec<_>>();
    if normalized.iter().any(String::is_empty) {
        return Err(NormalizationError::Invalid {
            message: "when must contain non-empty inventory profile IDs".into(),
        });
    }
    normalized.sort();
    if normalized.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(NormalizationError::Invalid {
            message: "when must not repeat inventory profile IDs".into(),
        });
    }
    Ok(normalized)
}

fn ownership_parts(
    parsed: &(RepoPath, String, OwnershipSelector),
) -> Result<(RepoPath, OwnershipSelector, String), NormalizationError> {
    Ok((parsed.0.clone(), parsed.2.clone(), parsed.1.clone()))
}
fn spec_id(value: &str) -> Result<SpecId, NormalizationError> {
    let parsed: Result<SpecId, _> = serde_yaml::from_value(serde_yaml::Value::String(value.into()));
    parsed.map_err(|_| NormalizationError::Invalid {
        message: format!("invalid specification ID {value}"),
    })
}
fn local_id(value: &str) -> Result<LocalId, NormalizationError> {
    let parsed: Result<LocalId, _> =
        serde_yaml::from_value(serde_yaml::Value::String(value.into()));
    parsed.map_err(|_| NormalizationError::Invalid {
        message: format!("invalid local ID {value}"),
    })
}

fn ensure_nonempty_statement(statement: &str, subject: String) -> Result<(), NormalizationError> {
    if statement.trim().is_empty() {
        return Err(NormalizationError::Invalid {
            message: format!("{subject} statement must not be empty"),
        });
    }
    Ok(())
}
fn safe_local_id(value: &str, prefix: &str) -> LocalId {
    let normalized = value
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    let normalized = normalized.trim_matches('-').replace("--", "-");
    LocalId(format!(
        "{prefix}-{}",
        if normalized.is_empty() {
            "default".into()
        } else {
            normalized
        }
    ))
}
fn structural_feature_id(reference: &str) -> SpecId {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(reference.as_bytes());
    SpecId(format!(
        "AUTO-{}",
        digest[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizationError {
    NoCandidates {
        field: String,
    },
    Ambiguous {
        field: String,
        candidates: Vec<String>,
    },
    UnknownReference {
        field: String,
        value: String,
    },
    Invalid {
        message: String,
    },
}
impl fmt::Display for NormalizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCandidates { field } => write!(f, "cannot resolve {field}"),
            Self::Ambiguous { field, candidates } => {
                write!(f, "ambiguous {field}: {}", candidates.join(", "))
            }
            Self::UnknownReference { field, value } => {
                write!(f, "unknown reference for {field}: {value}")
            }
            Self::Invalid { message } => f.write_str(message),
        }
    }
}
impl Error for NormalizationError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NormalizationResult {
    pub semantic: Vec<SemanticDocument>,
    pub provenance: NormalizationProvenance,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NormalizationProvenance {
    pub source_schema: String,
    pub applied_defaults: Vec<String>,
    pub inferred: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NormalizationContract {
    pub contract_version: String,
    pub semantic: Vec<SemanticDocument>,
    pub provenance: NormalizationProvenance,
}
impl From<NormalizationResult> for NormalizationContract {
    fn from(result: NormalizationResult) -> Self {
        Self {
            contract_version: NORMALIZATION_CONTRACT_VERSION.into(),
            semantic: result.semantic,
            provenance: result.provenance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_requirement_derives_default_criterion_and_edges() {
        let document = AuthoringDocument::parse(
            "requirements:\n  REQ-SAVE-001:\n    statement: Retry does not add history.\n    implements: src/save.rs#symbol=save_once\n    verifies: src/save.rs#test=save_once_is_idempotent\n",
        )
        .unwrap();
        let result = document.normalize().unwrap();
        assert!(
            result
                .provenance
                .applied_defaults
                .contains(&"requirements.REQ-SAVE-001.criterion=default".into())
        );
        let SemanticDocument::Requirements { requirements, .. } = &result.semantic[0] else {
            panic!("requirement")
        };
        assert_eq!(requirements[0].criteria[0].id.0, "default");
        let SemanticDocument::Features { features, .. } = result.semantic.last().unwrap() else {
            panic!("derived feature")
        };
        assert!(matches!(
            features[0].bindings[0].targets[0].claims[0],
            TargetClaim::Satisfies { .. }
        ));
    }

    #[test]
    fn single_governance_layers_use_default_anchors_and_split_layers_require_two_items() {
        let document = AuthoringDocument::parse(
            "philosophies:\n  PHIL-BASE-001:\n    statement: Decisions preserve distinct meaning.\n    applies_to: [product]\npolicies:\n  POL-BASE-001:\n    statement: Saved content remains stable.\n    governed_by: [PHIL-BASE-001#principle.default]\n    applies_to: [implementation]\nrequirements:\n  REQ-BASE-001:\n    statement: A retry does not add history.\n    governed_by: [POL-BASE-001#rule.default]\n    implements: src/store.rs#symbol=save_once\n",
        )
        .unwrap();
        let result = document.normalize().unwrap();
        let SemanticDocument::Philosophies { philosophies, .. } = &result.semantic[0] else {
            panic!("philosophy")
        };
        assert_eq!(philosophies[0].principles[0].id.0, "default");
        let SemanticDocument::Policies { policies, .. } = &result.semantic[1] else {
            panic!("policy")
        };
        assert_eq!(policies[0].rules[0].id.0, "default");
        let SemanticDocument::Requirements { requirements, .. } = &result.semantic[2] else {
            panic!("requirement")
        };
        assert_eq!(requirements[0].criteria[0].id.0, "default");

        for source in [
            "philosophies: { PHIL-X-001: { principles: { one: { statement: x } } } }\n",
            "policies: { POL-X-001: { rules: { one: { statement: x } } } }\n",
            "requirements: { REQ-X-001: { criteria: { one: { statement: x } } } }\n",
        ] {
            let document = AuthoringDocument::parse(source).unwrap();
            assert!(
                document.normalize().is_err(),
                "single-item split form must be rejected: {source}"
            );
        }
    }

    #[test]
    fn normative_statements_must_contain_non_whitespace_text() {
        for source in [
            "requirements: { REQ-EMPTY-001: { statement: '  ' } }\n",
            "requirements:\n  REQ-EMPTY-001:\n    criteria:\n      one: { statement: '' }\n      two: { statement: A real guarantee. }\n",
            "philosophies: { PHIL-EMPTY-001: { statement: '  ' } }\n",
            "philosophies:\n  PHIL-EMPTY-001:\n    principles:\n      one: { statement: '' }\n      two: { statement: A distinct value. }\n",
            "policies: { POL-EMPTY-001: { statement: '' } }\n",
            "policies:\n  POL-EMPTY-001:\n    rules:\n      one: { statement: '  ' }\n      two: { statement: A distinct rule. }\n",
        ] {
            let document = AuthoringDocument::parse(source).unwrap();
            let error = document.normalize().expect_err("empty norm is rejected");
            assert!(
                error.to_string().contains("statement must not be empty"),
                "unexpected error for {source}: {error}"
            );
        }
    }

    #[test]
    fn explicit_proofs_replace_the_implicit_proof_and_own_independent_targets() {
        let document = AuthoringDocument::parse(
            "requirements:\n  REQ-PORTABLE-001:\n    statement: Knowledge reopens across environments.\n    implements: src/store.rs#symbol=reopen\n    proofs:\n      local:\n        verifies: tests/store.rs#test=local_reopen\n      released-cli:\n        verifies: tests/cli.rs#test=released_cli_reopen\n",
        )
        .unwrap();
        let result = document.normalize().unwrap();
        let SemanticDocument::Requirements { requirements, .. } = &result.semantic[0] else {
            panic!("requirement")
        };
        let criterion = &requirements[0].criteria[0];
        assert_eq!(
            criterion
                .proofs
                .iter()
                .map(|proof| proof.id.0.as_str())
                .collect::<Vec<_>>(),
            ["local", "released-cli"]
        );
        assert_eq!(requirements[0].bindings.len(), 2);
        let proof_ids = requirements[0]
            .bindings
            .iter()
            .flat_map(|binding| binding.targets.iter())
            .flat_map(|target| target.claims.iter())
            .filter_map(|claim| match claim {
                TargetClaim::Verifies { proof } => Some(proof.id.0.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(proof_ids, ["local", "released-cli"]);
    }

    #[test]
    fn proof_boundaries_and_profile_applicability_survive_normalization() {
        let document = AuthoringDocument::parse(
            "features:\n  FEAT-PORTABLE-001:\n    targets:\n      reopen: src/store.rs#symbol=reopen\n      packaged: cli/src/main.rs#symbol=run\nrequirements:\n  REQ-PORTABLE-001:\n    statement: Knowledge reopens in every supported environment.\n    when: [linux, macos]\n    implements: spec:FEAT-PORTABLE-001#target.reopen\n    proofs:\n      local:\n        observation: A separate local process reopens the persisted value.\n        verifies: tests/store.rs#test=local_reopen\n      packaged:\n        scope: spec:FEAT-PORTABLE-001#target.packaged\n        verifies: tests/cli.rs#test=packaged_reopen\n",
        )
        .unwrap();
        let result = document.normalize().unwrap();
        let SemanticDocument::Requirements { requirements, .. } = &result.semantic[0] else {
            panic!("requirement")
        };
        let criterion = &requirements[0].criteria[0];
        assert_eq!(criterion.when, ["linux", "macos"]);
        assert_eq!(
            criterion.proofs[0].observation.as_deref(),
            Some("A separate local process reopens the persisted value.")
        );
        assert!(criterion.proofs[0].scope.is_none());
        assert_eq!(
            criterion.proofs[1]
                .scope
                .as_ref()
                .map(ToString::to_string)
                .as_deref(),
            Some("FEAT-PORTABLE-001#binding.implementation/target.packaged")
        );
    }

    #[test]
    fn when_rejects_empty_and_duplicate_profile_ids() {
        let empty =
            AuthoringDocument::parse("requirements: { REQ-X-001: { statement: x, when: [''] } }\n")
                .unwrap();
        assert!(
            empty
                .normalize()
                .unwrap_err()
                .to_string()
                .contains("non-empty")
        );
        let duplicate = AuthoringDocument::parse(
            "requirements: { REQ-X-001: { statement: x, when: [default, default] } }\n",
        )
        .unwrap();
        assert!(
            duplicate
                .normalize()
                .unwrap_err()
                .to_string()
                .contains("repeat")
        );
    }

    #[test]
    fn artifact_ref_qualifiers_are_typed_decoded_once_and_canonical() {
        let parsed = parse_artifact_ref(
            "tests/save.test.ts#test=restores&suite=Persistence%2FRecovery/Retry&project=apps%2Fweb%2Fpackage.json",
        )
        .unwrap();
        let ExactSelector::Test { qualifiers, .. } = &parsed.selector else {
            panic!("native test selector")
        };
        assert_eq!(qualifiers.suite, ["Persistence/Recovery", "Retry"]);
        assert_eq!(
            qualifiers.project.as_ref().unwrap().to_string_lossy(),
            "apps/web/package.json"
        );
        assert_eq!(
            parsed.canonical,
            "tests/save.test.ts#test=restores&suite=Persistence%2FRecovery/Retry&project=apps%2Fweb%2Fpackage.json"
        );

        let parsed = parse_artifact_ref("tests/save.test.ts#test=restores&runner=Vitest").unwrap();
        let ExactSelector::Test { qualifiers, .. } = &parsed.selector else {
            panic!("native test selector")
        };
        assert_eq!(qualifiers.runner.as_deref(), Some("vitest"));
        assert_eq!(
            parsed.canonical,
            "tests/save.test.ts#test=restores&runner=vitest"
        );

        let parsed =
            parse_artifact_ref("tests/save.test.ts#test=restores&suite=save&line=37&runner=Vitest")
                .unwrap();
        let ExactSelector::Test { qualifiers, .. } = &parsed.selector else {
            panic!("native test selector")
        };
        assert_eq!(qualifiers.line, Some(37));
        assert_eq!(
            parsed.canonical,
            "tests/save.test.ts#test=restores&suite=save&runner=vitest&line=37"
        );
        assert!(parse_artifact_ref("tests/save.test.ts#test=restores&line=0").is_err());
        assert!(parse_artifact_ref("tests/save.test.ts#test=restores&line=next").is_err());

        let parsed = parse_artifact_ref("mise.toml#check=check:wasm:composition-parity").unwrap();
        assert_eq!(
            parsed.selector,
            ExactSelector::Check {
                name: "check:wasm:composition-parity".into(),
            }
        );
        assert_eq!(target_parts(&parsed).unwrap().2, "declared");

        let provider = parse_artifact_ref("Cargo.toml#file&provider=rust").unwrap();
        assert_eq!(target_parts(&provider).unwrap().2, "rust");
        assert_eq!(target_parts(&provider).unwrap().3.as_deref(), Some("rust"));
    }

    #[test]
    fn artifact_ref_rejects_unknown_duplicate_and_meaningless_qualifiers() {
        for value in [
            "tests/save.test.ts#test=restores&suite=one&suite=two",
            "tests/save.test.ts#test=restores&provider=typescript&suite=one",
            "mise.toml#check=check:wasm:parity&runner=mise",
            "src/save.rs#test=restores&runner=vitest",
            "tests/save.test.ts#test=restores&runner=%20%20",
            "src/save.rs#test=restores&suite=one",
            "tests/save.test.ts#symbol=save&suite=one",
        ] {
            assert!(parse_artifact_ref(value).is_err(), "accepted {value}");
        }
    }

    #[test]
    fn feature_facets_must_reference_declared_target_aliases() {
        let document = AuthoringDocument::parse(
            "features:\n  FEAT-SAVE-001:\n    targets:\n      commit: src/save.rs#symbol=save_once\n    facets:\n      storage: [missing]\n",
        )
        .unwrap();
        let error = document.normalize().expect_err("unknown facet alias");
        assert!(error.to_string().contains("unknown target alias missing"));
    }

    #[test]
    fn requirement_governance_is_inherited_by_split_criteria() {
        let document = AuthoringDocument::parse(
            "requirements:\n  REQ-GOVERNED-001:\n    governed_by: [POL-001#rule.default]\n    criteria:\n      first:\n        statement: First independent guarantee.\n        governed_by: [POL-002#rule.specific]\n      second:\n        statement: Second independent guarantee.\n",
        )
        .unwrap();
        let result = document.normalize().unwrap();
        let SemanticDocument::Requirements { requirements, .. } = &result.semantic[0] else {
            panic!("requirement")
        };
        assert_eq!(requirements[0].criteria[0].governed_by.len(), 2);
        assert_eq!(
            requirements[0].criteria[0].governed_by[0].to_string(),
            "POL-001#rule.default"
        );
        assert_eq!(
            requirements[0].criteria[0].governed_by[1].to_string(),
            "POL-002#rule.specific"
        );
        assert_eq!(requirements[0].criteria[1].governed_by.len(), 1);
        assert_eq!(
            requirements[0].criteria[1].governed_by[0].to_string(),
            "POL-001#rule.default"
        );
    }

    #[test]
    fn old_authoring_discriminator_and_unknown_fields_are_rejected() {
        assert!(
            AuthoringDocument::parse("schema: mitase/authoring/v2\nkind: requirements\n").is_err()
        );
        assert!(
            AuthoringDocument::parse(
                "requirements: { REQ-X: { statement: x, runner: cargo test } }\n"
            )
            .is_err()
        );
        let empty =
            AuthoringDocument::parse("requirements: { REQ-X: { criteria: {} } }\n").unwrap();
        assert!(empty.normalize().is_err());
        assert!(AuthoringDocument::parse(
            "requirements:\n  REQ-DUP-001: { statement: first }\n  REQ-DUP-001: { statement: second }\n"
        )
        .is_err());
    }
}
