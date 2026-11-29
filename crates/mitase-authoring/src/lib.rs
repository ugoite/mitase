#![forbid(unsafe_code)]

use mitase_spec_model::{
    ArtifactBinding, ArtifactTarget, ArtifactTargetLifecycle, BindingRole, BoundTargetRef,
    Contract, ContractKind, ContractParticipant, Criterion, CriterionKind, ExactSelector, Feature,
    ItemStatus, LocalAnchorKind, LocalId, OwnershipScope, OwnershipSelector, Philosophy, Policy,
    Principle, Priority, Proof, ProofRef, RepoPath, Requirement, Rule, RuleAppliesTo, RuleLevel,
    SemanticDocument, SpecAnchor, SpecId, TargetClaim,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, error::Error, fmt};

type DeferredProofOwners = (SpecId, Criterion, Vec<(LocalId, Vec<String>)>);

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
    contract: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProofInput {
    #[serde(default)]
    verifies: RefList,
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
                let (path, selector, adapter) = target_parts(&parsed)?;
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
                let (path, selector, adapter) = target_parts(&parsed)?;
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
                    let (path, selector, adapter) = target_parts(&parsed)?;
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
                    kind: input.kind,
                    governed_by: input.governed_by.clone(),
                    implements: input.implements.clone(),
                    verifies: input.verifies.clone(),
                    proofs: input.proofs.clone(),
                    contract: None,
                };
                (vec![("default".to_string(), one)], true)
            } else {
                if input.kind.is_some()
                    || !matches!(input.implements, RefList::None)
                    || !matches!(input.verifies, RefList::None)
                    || input.proofs.is_some()
                {
                    return Err(NormalizationError::Invalid {
                        message: format!("requirement {id} has criterion fields but no statement"),
                    });
                }
                if input.criteria.is_empty() {
                    return Err(NormalizationError::Invalid {
                        message: format!(
                            "requirement {id} must define a statement or at least one criterion"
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
                let proof_verifications = if let Some(proofs) = &value.proofs {
                    if proofs.is_empty() {
                        return Err(NormalizationError::Invalid {
                            message: format!(
                                "criterion {id}#{criterion_id} proofs must not be empty"
                            ),
                        });
                    }
                    proofs
                        .iter()
                        .map(|(proof_id, proof)| {
                            Ok((
                                local_id(proof_id)?,
                                proof.verifies.values("proof.verifies")?,
                            ))
                        })
                        .collect::<Result<Vec<_>, NormalizationError>>()?
                } else {
                    vec![(
                        LocalId("default".into()),
                        value.verifies.values("verifies")?,
                    )]
                };
                let proofs = proof_verifications
                    .iter()
                    .map(|(proof_id, _)| Proof {
                        id: proof_id.clone(),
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
                    kind: value.kind.unwrap_or(CriterionKind::Behavior),
                    statement: value.statement.clone(),
                    governed_by,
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
                            let (path, selector, adapter) = target_parts(&parsed)?;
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
            for (proof_id, references) in proofs {
                if references.is_empty() {
                    continue;
                }
                let targets = references
                    .iter()
                    .enumerate()
                    .map(|(index, reference)| {
                        let parsed = parse_artifact_ref(reference)?;
                        let (path, selector, adapter) = target_parts(&parsed)?;
                        Ok(ArtifactTarget {
                            id: LocalId(format!("owner-{}", index + 1)),
                            adapter,
                            path,
                            selector,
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
            if input.principles.is_empty() {
                return Err(NormalizationError::Invalid {
                    message: format!("philosophy {id} must contain a principle"),
                });
            }
            let principles = input
                .principles
                .iter()
                .map(|(principle_id, principle)| {
                    Ok(Principle {
                        id: local_id(principle_id)?,
                        statement: principle.statement.clone(),
                        applies_to: principle.applies_to.clone(),
                    })
                })
                .collect::<Result<Vec<_>, NormalizationError>>()?;
            let mut bindings = Vec::new();
            for (principle_id, principle) in &input.principles {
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
            if input.rules.is_empty() {
                return Err(NormalizationError::Invalid {
                    message: format!("policy {id} must contain a rule"),
                });
            }
            let rules = input
                .rules
                .iter()
                .map(|(rule_id, rule)| {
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
            for (rule_id, rule) in &input.rules {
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
            let (path, selector, adapter) = target_parts(&parsed)?;
            Ok(ArtifactTarget {
                id: LocalId(format!("target-{}", index + 1)),
                adapter,
                path,
                selector,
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
    canonical: String,
}
fn parse_artifact_ref(value: &str) -> Result<ArtifactRef, NormalizationError> {
    let (path, fragment) = value.split_once('#').unwrap_or((value, "file"));
    let path = RepoPath::new(path).map_err(|message| NormalizationError::Invalid {
        message: format!("invalid artifact reference {value}: {message}"),
    })?;
    let selector = if fragment == "file" {
        ExactSelector::File
    } else {
        let (kind, encoded) =
            fragment
                .split_once('=')
                .ok_or_else(|| NormalizationError::Invalid {
                    message: format!("invalid artifact selector in {value}"),
                })?;
        let decoded = percent_decode(encoded)?;
        if decoded.is_empty() && kind != "pointer" {
            return Err(NormalizationError::Invalid {
                message: format!("empty {kind} selector in {value}"),
            });
        }
        match kind {
            "symbol" => ExactSelector::Symbol { name: decoded },
            "test" => ExactSelector::Test { name: decoded },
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
    let canonical = format!("{}#{}", path.to_string_lossy(), selector_key(&selector));
    Ok(ArtifactRef {
        path,
        selector,
        canonical,
    })
}
fn target_parts(
    reference: &ArtifactRef,
) -> Result<(RepoPath, ExactSelector, String), NormalizationError> {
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
    Ok((
        reference.path.clone(),
        reference.selector.clone(),
        adapter.into(),
    ))
}
fn selector_key(selector: &ExactSelector) -> String {
    match selector {
        ExactSelector::File => "file".into(),
        ExactSelector::Symbol { name } => format!("symbol={name}"),
        ExactSelector::Test { name } => format!("test={name}"),
        ExactSelector::Heading { value } => format!("heading={value}"),
        ExactSelector::JsonPointer { value } => format!("pointer={value}"),
        ExactSelector::Marker { value } => format!("marker={value}"),
        ExactSelector::Operation { method, path } => format!("operation={method} {path}"),
    }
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
            if hex == b'/' || hex == b'\\' {
                return Err(NormalizationError::Invalid {
                    message: "encoded path separators are not allowed".into(),
                });
            }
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
