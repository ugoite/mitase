use crate::{
    InventoryCompleteness, InventoryProfileAssessment, ProofAssessment, VerificationAssessment,
    VerificationAssessmentStatus, inventory_profile_assessment,
};
use globset::{Glob, GlobSetBuilder};
use mitase_inventory::{ArtifactUnitKind, SemanticChange, SemanticChangeKind};
use mitase_spec_model::{
    ExactSelector, ItemStatus, LocalAnchorKind, SemanticDocument, SpecAnchor, TargetClaim,
};
use mitase_workspace::{AnchorValue, SpecIndex, SpecWorkspace};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const PR_CONTEXT_REPORT_VERSION: &str = "mitase/pr-context-report/v4";

#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChangedArtifact {
    pub path: String,
    pub status: ChangeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_identity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_identity: Option<String>,
    pub binding_state: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RevisionContext {
    pub base_sha: String,
    pub head_sha: String,
    pub inventory_profile: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayReason {
    Direct,
    Upstream,
    Always,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReferencePath {
    pub changed_path: String,
    pub relation: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RelatedSpecification {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub reasons: Vec<DisplayReason>,
    pub evidence: Vec<ReferencePath>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerificationEvidence {
    pub criterion: String,
    pub claim: TargetClaim,
    pub target: String,
    pub base_assessment: Option<VerificationAssessment>,
    pub head_assessment: Option<VerificationAssessment>,
    pub evidence_lost: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileProofState {
    Owned,
    MissingImplementation,
    MissingOwner,
    ConflictingOwners,
    InvalidBoundary,
    IncompleteInventory,
    Unknown,
    Planned,
    Deprecated,
    Inapplicable,
    Removed,
    NotConfigured,
    ProfileRemoved,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProfileProofChange {
    pub profile: String,
    pub criterion: String,
    pub before: ProfileProofState,
    pub after: ProfileProofState,
    pub regression: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProfileInventoryComparison {
    pub profile: String,
    pub base: Option<InventoryProfileAssessment>,
    pub head: Option<InventoryProfileAssessment>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvidenceGap {
    pub kind: String,
    pub path: Option<String>,
    pub id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrContextReport {
    pub contract_version: String,
    pub semantic_base: SemanticBase,
    pub revision: RevisionContext,
    pub changed_artifacts: Vec<ChangedArtifact>,
    pub related_specifications: Vec<RelatedSpecification>,
    pub verification_evidence: Vec<VerificationEvidence>,
    pub inventory_profiles: Vec<ProfileInventoryComparison>,
    pub profile_proof_changes: Vec<ProfileProofChange>,
    pub evidence_gaps: Vec<EvidenceGap>,
}

impl PrContextReport {
    /// Whether the head-side inventory represented by this report is
    /// incomplete across its configured profiles.
    pub fn head_inventory_is_partial(&self) -> bool {
        let head_assessments = self
            .inventory_profiles
            .iter()
            .filter_map(|profile| profile.head.as_ref())
            .collect::<Vec<_>>();
        head_assessments.is_empty()
            || head_assessments
                .iter()
                .any(|assessment| assessment.completeness != InventoryCompleteness::Complete)
            || self.evidence_gaps.iter().any(|gap| {
                gap.kind == "profile-inventory-unavailable"
                    && gap
                        .id
                        .as_deref()
                        .is_some_and(|id| id == "head" || id.starts_with("head:"))
            })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SemanticBase {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ChangedPath {
    pub path: String,
    pub old_path: Option<String>,
    pub status: ChangeKind,
}

#[derive(Clone, Copy)]
pub struct PrContextSide<'a> {
    pub revision: &'a str,
    pub workspace: &'a SpecWorkspace,
    pub index: &'a SpecIndex,
}

struct SpecEntry {
    kind: String,
    title: String,
}

/// Build a deterministic report from two already-loaded repository snapshots.
/// This function only reads indexes and never invokes a verifier.
pub fn build_pr_context_report(
    base: Option<PrContextSide<'_>>,
    base_revision: &str,
    head: PrContextSide<'_>,
    changes: &[ChangedPath],
    semantic_changes: &[SemanticChange],
    base_unavailable_reason: Option<&str>,
) -> PrContextReport {
    let base_sha = base_revision.to_owned();
    let head_sha = head.revision.to_owned();
    let empty_base_index = SpecIndex::default();
    let has_base = base.is_some();
    let base_index = base.map_or(&empty_base_index, |base| base.index);
    let head_index = head.index;
    let base_workspace = base.map(|base| base.workspace);
    let head = head.workspace;
    let base_proof_assessment = ProofAssessment::evaluate(base_index);
    let head_proof_assessment = ProofAssessment::evaluate(head_index);
    let mut changed_symbol_identities: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for change in semantic_changes {
        let identity = change
            .after_identity
            .as_deref()
            .or(change.before_identity.as_deref())
            .unwrap_or_default();
        if base_index
            .artifact_units
            .iter()
            .chain(&head_index.artifact_units)
            .any(|unit| unit.identity == identity && unit.kind == ArtifactUnitKind::Symbol)
        {
            let path = change.path.to_string_lossy().into_owned();
            for identity in [&change.before_identity, &change.after_identity]
                .into_iter()
                .flatten()
            {
                changed_symbol_identities
                    .entry(path.clone())
                    .or_default()
                    .insert(identity.clone());
            }
        }
    }
    let mut related: BTreeMap<
        String,
        (SpecEntry, BTreeSet<DisplayReason>, BTreeSet<ReferencePath>),
    > = BTreeMap::new();
    let mut gaps = Vec::new();
    let mut artifacts = Vec::new();
    let mut affected_criteria = BTreeSet::new();
    let mut criterion_paths: BTreeMap<SpecAnchor, BTreeSet<String>> = BTreeMap::new();

    let (inventory_profiles, profile_proof_changes) = compare_profile_proofs(
        base_workspace,
        base_index,
        &base_proof_assessment,
        head,
        head_index,
        &head_proof_assessment,
        &mut gaps,
    );

    for change in changes {
        let paths: Vec<&str> = change
            .old_path
            .as_deref()
            .into_iter()
            .chain([change.path.as_str()])
            .collect();
        let mut owners = BTreeSet::new();
        let mut resolved_targets = BTreeSet::new();
        let sides = base_workspace
            .into_iter()
            .map(|workspace| (workspace, base_index, "base"))
            .chain(std::iter::once((head, head_index, "head")));
        for (side, index, side_name) in sides {
            for path in &paths {
                if let Some(targets) = index.path_to_targets.get(*path) {
                    for target in targets {
                        let changed_symbols = changed_symbol_identities.get(*path);
                        let symbol_target = index.target(target).is_some_and(|artifact| {
                            matches!(
                                artifact.selector,
                                ExactSelector::Symbol { .. } | ExactSelector::Test { .. }
                            )
                        });
                        if symbol_target
                            && changed_symbols.is_some_and(|identities| {
                                !index
                                    .target_to_artifact
                                    .get(target)
                                    .is_some_and(|identity| identities.contains(identity))
                            })
                        {
                            continue;
                        }
                        if index.target_to_artifact.contains_key(target) {
                            resolved_targets.insert(target.clone());
                        } else {
                            gaps.push(EvidenceGap {
                                kind: "unresolved-binding-target".into(),
                                path: Some((*path).into()),
                                id: Some(target.to_string()),
                                message: format!("The declared target {target} is not a current uniquely resolved artifact in the {side_name} snapshot."),
                            });
                        }
                        owners.insert(target.binding.clone());
                        add_item(
                            &mut related,
                            side,
                            &target.binding.item.0,
                            DisplayReason::Direct,
                            ReferencePath {
                                changed_path: (*path).into(),
                                relation: vec![
                                    format!("{side_name}:{}", target),
                                    "binding-owner".into(),
                                ],
                                rule_id: None,
                            },
                        );
                        if let Some(binding) = index.bindings.get(&target.binding) {
                            for artifact in &binding.targets {
                                if artifact.path.to_string_lossy() == *path {
                                    for claim in &artifact.claims {
                                        if let mitase_spec_model::TargetClaim::Satisfies {
                                            criterion,
                                        } = claim
                                        {
                                            affected_criteria.insert(criterion.clone());
                                            criterion_paths
                                                .entry(criterion.clone())
                                                .or_default()
                                                .insert((*path).into());
                                        }
                                    }
                                }
                            }
                        }
                        for contract_anchor in index
                            .binding_to_contracts
                            .get(&target.binding)
                            .into_iter()
                            .flatten()
                        {
                            if let Some(contract) = index.contracts.get(contract_anchor) {
                                for criterion in &contract.guarantees {
                                    affected_criteria.insert(criterion.clone());
                                    criterion_paths
                                        .entry(criterion.clone())
                                        .or_default()
                                        .insert((*path).into());
                                }
                            }
                        }
                    }
                }
            }
        }
        if resolved_targets.len() > 1 {
            gaps.push(EvidenceGap {
                kind: "ambiguous-binding".into(),
                path: Some(change.path.clone()),
                id: None,
                message: format!("{} current exact Binding targets match this changed artifact; ownership is ambiguous.", resolved_targets.len()),
            });
        }
        let specification_change = base_workspace.into_iter().chain([head]).any(|workspace| {
            workspace.config.workspace.spec_roots.iter().any(|root| {
                let root = root.as_path().to_string_lossy();
                change.path.starts_with(&format!("{root}/")) || change.path == root
            })
        });
        if owners.is_empty() && !specification_change {
            gaps.push(EvidenceGap {
                kind: "unbound-artifact".into(),
                path: Some(change.path.clone()),
                id: None,
                message: "No exact Binding target resolves this changed path in either snapshot."
                    .into(),
            });
        }
        let base_declared = has_base
            && paths
                .iter()
                .any(|path| base_index.path_to_targets.contains_key(*path));
        let head_declared = paths
            .iter()
            .any(|path| head_index.path_to_targets.contains_key(*path));
        let base_bound = has_base
            && paths.iter().any(|path| {
                base_index
                    .path_to_targets
                    .get(*path)
                    .is_some_and(|targets| {
                        targets
                            .iter()
                            .any(|target| base_index.target_to_artifact.contains_key(target))
                    })
            });
        let head_bound = paths.iter().any(|path| {
            head_index
                .path_to_targets
                .get(*path)
                .is_some_and(|targets| {
                    targets
                        .iter()
                        .any(|target| head_index.target_to_artifact.contains_key(target))
                })
        });
        let state = if !has_base {
            match (head_bound, head_declared) {
                (true, _) => "base-unavailable-bound-in-head",
                (false, true) => "base-unavailable-declared-but-unresolved-in-head",
                (false, false) => "base-unavailable",
            }
        } else {
            match (base_bound, head_bound, base_declared, head_declared) {
                (true, true, _, _) => "bound-in-base-and-head",
                (false, true, _, _) => "bound-in-head",
                (true, false, _, _) => "bound-in-base",
                (false, false, true, true) => "declared-but-unresolved-in-base-and-head",
                (false, false, true, false) => "declared-but-unresolved-in-base",
                (false, false, false, true) => "declared-but-unresolved-in-head",
                (false, false, false, false) => "unbound",
            }
        }
        .to_owned();
        artifacts.push(ChangedArtifact {
            path: change.path.clone(),
            status: change.status.clone(),
            old_path: change.old_path.clone(),
            symbol: None,
            base_identity: None,
            head_identity: None,
            binding_state: if owners.is_empty() && specification_change {
                "specification-change".into()
            } else {
                state
            },
        });
    }

    for change in semantic_changes {
        let identity = change
            .after_identity
            .as_deref()
            .or(change.before_identity.as_deref())
            .unwrap_or_default();
        let is_symbol = base_index
            .artifact_units
            .iter()
            .chain(&head_index.artifact_units)
            .any(|unit| unit.identity == identity && unit.kind == ArtifactUnitKind::Symbol);
        if !is_symbol {
            continue;
        }
        let symbol = identity.rsplit("::").next().unwrap_or(identity).to_owned();
        let status = match change.kind {
            SemanticChangeKind::Rename => ChangeKind::Renamed,
            SemanticChangeKind::Deletion | SemanticChangeKind::PublicRemoval => ChangeKind::Deleted,
            SemanticChangeKind::Addition | SemanticChangeKind::PublicAddition => ChangeKind::Added,
            _ => ChangeKind::Modified,
        };
        let base_bound = change.before_identity.as_ref().is_some_and(|identity| {
            base_index
                .target_to_artifact
                .values()
                .any(|value| value == identity)
        });
        let head_bound = change.after_identity.as_ref().is_some_and(|identity| {
            head_index
                .target_to_artifact
                .values()
                .any(|value| value == identity)
        });
        let binding_state = match (base_bound, head_bound) {
            (true, true) => "symbol-bound-in-base-and-head",
            (true, false) => "symbol-bound-in-base",
            (false, true) => "symbol-bound-in-head",
            (false, false) => "unbound-symbol",
        };
        let item = ChangedArtifact {
            path: change.path.to_string_lossy().into_owned(),
            status,
            old_path: change
                .before_identity
                .as_deref()
                .and_then(identity_path)
                .map(str::to_owned),
            symbol: Some(symbol),
            base_identity: change.before_identity.clone(),
            head_identity: change.after_identity.clone(),
            binding_state: binding_state.into(),
        };
        if !artifacts.iter().any(|present: &ChangedArtifact| {
            present.path == item.path && present.symbol == item.symbol
        }) {
            artifacts.push(item);
        }
    }

    // Specification-only changes can remove a verification declaration
    // without touching any source artifact. Keep those Criteria in scope.
    for (workspace, index) in base_workspace
        .into_iter()
        .map(|workspace| (workspace, base_index))
        .chain(std::iter::once((head, head_index)))
    {
        for (item, document_path) in &index.item_paths {
            let document_path = document_path.to_string_lossy().replace('\\', "/");
            let Some(path) = changes.iter().find_map(|change| {
                let matches_document = |candidate: &str| {
                    document_path == candidate || document_path.ends_with(&format!("/{candidate}"))
                };
                if matches_document(&change.path) {
                    Some(change.path.clone())
                } else if change.old_path.as_deref().is_some_and(matches_document) {
                    change.old_path.clone()
                } else {
                    None
                }
            }) else {
                continue;
            };
            add_item(
                &mut related,
                workspace,
                &item.0,
                DisplayReason::Direct,
                ReferencePath {
                    changed_path: path.clone(),
                    relation: vec![format!("specification-document:{item}")],
                    rule_id: None,
                },
            );
            for anchor in index.item_anchors.get(item).into_iter().flatten() {
                if anchor.kind == LocalAnchorKind::Criterion {
                    affected_criteria.insert(anchor.clone());
                    criterion_paths
                        .entry(anchor.clone())
                        .or_default()
                        .insert(path.clone());
                }
            }
            for (criterion, targets) in &index.all_criteria_to_verification_targets {
                if targets.iter().any(|target| &target.binding.item == item) {
                    affected_criteria.insert(criterion.clone());
                    criterion_paths
                        .entry(criterion.clone())
                        .or_default()
                        .insert(path.clone());
                }
            }
        }
    }

    // Follow the canonical reverse governance chain from directly changed
    // implementation bindings through Criterion, Policy, and Philosophy.
    for index in base
        .map(|base| base.index)
        .into_iter()
        .chain(std::iter::once(head_index))
    {
        for (criterion, implementations) in &index.all_criteria_to_implementation_targets {
            if implementations.iter().any(|target| {
                changes.iter().any(|change| {
                    let paths = [Some(change.path.as_str()), change.old_path.as_deref()];
                    paths.into_iter().flatten().any(|path| {
                        index
                            .target(target)
                            .is_some_and(|t| t.path.to_string_lossy() == path)
                    })
                })
            }) {
                affected_criteria.insert(criterion.clone());
            }
        }
    }
    for criterion in &affected_criteria {
        let sides = base
            .map(|base| (base.workspace, base.index, "base"))
            .into_iter()
            .chain(std::iter::once((head, head_index, "head")));
        for (side, index, side_name) in sides {
            let paths = criterion_paths.get(criterion).cloned().unwrap_or_default();
            let paths = if paths.is_empty() {
                BTreeSet::from([String::new()])
            } else {
                paths
            };
            for path in paths {
                add_item(
                    &mut related,
                    side,
                    &criterion.item.0,
                    DisplayReason::Upstream,
                    ReferencePath {
                        changed_path: path.clone(),
                        relation: vec!["artifact".into(), "binding".into(), criterion.to_string()],
                        rule_id: None,
                    },
                );
                if let Some(AnchorValue::Criterion(value)) = index.anchor(criterion) {
                    for rule in &value.governed_by {
                        add_item(
                            &mut related,
                            side,
                            &rule.item.0,
                            DisplayReason::Upstream,
                            ReferencePath {
                                changed_path: path.clone(),
                                relation: vec![criterion.to_string(), rule.to_string()],
                                rule_id: None,
                            },
                        );
                        for principle in index.rules_to_principles.get(rule).into_iter().flatten() {
                            add_item(
                                &mut related,
                                side,
                                &principle.item.0,
                                DisplayReason::Upstream,
                                ReferencePath {
                                    changed_path: path.clone(),
                                    relation: vec![
                                        criterion.to_string(),
                                        rule.to_string(),
                                        principle.to_string(),
                                    ],
                                    rule_id: None,
                                },
                            );
                        }
                    }
                }
            }
            let _ = side_name;
        }
    }

    for (side, index, label) in base
        .map(|base| (base.workspace, base.index, "base"))
        .into_iter()
        .chain(std::iter::once((head, head_index, "head")))
    {
        add_always_review(&mut related, &mut gaps, side, index, changes, label);
    }

    let mut verifications = BTreeMap::new();
    for criterion in affected_criteria {
        let base_claims = if has_base {
            claim_assessments(&base_proof_assessment, &criterion)
        } else {
            BTreeMap::new()
        };
        let head_claims = claim_assessments(&head_proof_assessment, &criterion);
        let claims: BTreeSet<_> = base_claims
            .keys()
            .chain(head_claims.keys())
            .cloned()
            .collect();
        for claim in claims {
            let before = base_claims.get(&claim).cloned();
            let after = head_claims.get(&claim).cloned();
            let declaration = claim_declaration(base_index, &criterion, &claim)
                .or_else(|| claim_declaration(head_index, &criterion, &claim))
                .expect("indexed verification target retains its declaration");
            verifications.insert(
                (criterion.to_string(), claim.clone()),
                VerificationEvidence {
                    criterion: criterion.to_string(),
                    claim: declaration,
                    target: claim,
                    evidence_lost: before
                        .as_ref()
                        .is_some_and(|a| a.status == VerificationAssessmentStatus::Valid)
                        && !after
                            .as_ref()
                            .is_some_and(|a| a.status == VerificationAssessmentStatus::Valid),
                    base_assessment: before,
                    head_assessment: after,
                },
            );
        }
        if base_claims.is_empty() && head_claims.is_empty() {
            gaps.push(EvidenceGap {
                kind: "missing-verification-claim".into(),
                path: None,
                id: Some(criterion.to_string()),
                message: "No verification claim is declared for this affected Criterion.".into(),
            });
        }
    }

    artifacts.sort_by(|a, b| (&a.path, &a.symbol).cmp(&(&b.path, &b.symbol)));
    gaps.sort_by(|a, b| {
        (&a.kind, &a.path, &a.id, &a.message).cmp(&(&b.kind, &b.path, &b.id, &b.message))
    });
    gaps.dedup_by(|a, b| {
        a.kind == b.kind && a.path == b.path && a.id == b.id && a.message == b.message
    });
    let related_specifications = related
        .into_iter()
        .map(|(id, (entry, reasons, evidence))| RelatedSpecification {
            id,
            kind: entry.kind,
            title: entry.title,
            reasons: reasons.into_iter().collect(),
            evidence: evidence.into_iter().collect(),
        })
        .collect();
    PrContextReport {
        contract_version: PR_CONTEXT_REPORT_VERSION.into(),
        semantic_base: if has_base {
            SemanticBase {
                status: "complete".into(),
                reason: None,
            }
        } else {
            SemanticBase {
                status: "unavailable".into(),
                reason: Some(
                    base_unavailable_reason
                        .unwrap_or("the selected base has no supported semantic snapshot")
                        .into(),
                ),
            }
        },
        revision: RevisionContext {
            base_sha,
            head_sha,
            inventory_profile: head.config.inventory.active_profile.clone(),
        },
        changed_artifacts: artifacts,
        related_specifications,
        verification_evidence: verifications.into_values().collect(),
        inventory_profiles,
        profile_proof_changes,
        evidence_gaps: gaps,
    }
}

#[derive(Clone)]
struct ProfileProofSnapshot {
    index: Option<SpecIndex>,
    assessment: Option<ProofAssessment>,
    inventory: InventoryProfileAssessment,
}

fn profile_proof_snapshots(
    workspace: &SpecWorkspace,
    active_index: &SpecIndex,
    active_assessment: &ProofAssessment,
    side: &str,
    gaps: &mut Vec<EvidenceGap>,
) -> BTreeMap<String, ProfileProofSnapshot> {
    let mut snapshots = BTreeMap::new();
    let profiles = match workspace.inventory_profile_workspaces() {
        Ok(profiles) => profiles,
        Err(error) => {
            gaps.push(EvidenceGap {
                kind: "profile-inventory-unavailable".into(),
                path: None,
                id: Some(side.into()),
                message: format!("could not enumerate {side} inventory profiles: {error:#}"),
            });
            return snapshots;
        }
    };
    for profile_workspace in profiles {
        let profile = profile_workspace.config.inventory.active_profile.clone();
        let result = if profile == workspace.config.inventory.active_profile {
            Ok((active_index.clone(), active_assessment.clone()))
        } else {
            profile_workspace.index().map(|index| {
                let assessment = ProofAssessment::evaluate(&index);
                (index, assessment)
            })
        };
        match result {
            Ok((index, assessment)) => {
                let inventory = inventory_profile_assessment(&profile, &index);
                snapshots.insert(
                    profile,
                    ProfileProofSnapshot {
                        index: Some(index),
                        assessment: Some(assessment),
                        inventory,
                    },
                );
            }
            Err(error) => {
                gaps.push(EvidenceGap {
                    kind: "profile-inventory-unavailable".into(),
                    path: None,
                    id: Some(format!("{side}:{profile}")),
                    message: format!(
                        "could not evaluate {side} inventory profile {profile}: {error:#}"
                    ),
                });
                snapshots.insert(
                    profile.clone(),
                    ProfileProofSnapshot {
                        index: None,
                        assessment: None,
                        inventory: InventoryProfileAssessment {
                            profile,
                            completeness: InventoryCompleteness::Unavailable,
                            error: Some(error.to_string()),
                            scopes: Vec::new(),
                        },
                    },
                );
            }
        }
    }
    snapshots
}

fn compare_profile_proofs(
    base_workspace: Option<&SpecWorkspace>,
    base_index: &SpecIndex,
    base_assessment: &ProofAssessment,
    head_workspace: &SpecWorkspace,
    head_index: &SpecIndex,
    head_assessment: &ProofAssessment,
    gaps: &mut Vec<EvidenceGap>,
) -> (Vec<ProfileInventoryComparison>, Vec<ProfileProofChange>) {
    let base = base_workspace.map(|workspace| {
        profile_proof_snapshots(workspace, base_index, base_assessment, "base", gaps)
    });
    let head = profile_proof_snapshots(head_workspace, head_index, head_assessment, "head", gaps);
    let base_ids = base
        .as_ref()
        .map(|snapshots| snapshots.keys().cloned().collect::<BTreeSet<_>>())
        .unwrap_or_default();
    let head_ids = head.keys().cloned().collect::<BTreeSet<_>>();
    let profiles = base_ids.union(&head_ids).cloned().collect::<Vec<_>>();
    let inventory_profiles = profiles
        .iter()
        .map(|profile| ProfileInventoryComparison {
            profile: profile.clone(),
            base: base
                .as_ref()
                .and_then(|snapshots| snapshots.get(profile))
                .map(|snapshot| snapshot.inventory.clone()),
            head: head.get(profile).map(|snapshot| snapshot.inventory.clone()),
        })
        .collect();
    if base.is_none() {
        return (inventory_profiles, Vec::new());
    }
    let mut changes = Vec::new();

    for profile in profiles {
        let before_snapshot = base.as_ref().and_then(|snapshots| snapshots.get(&profile));
        let after_snapshot = head.get(&profile);
        let before_configured = base_ids.contains(&profile);
        let after_configured = head_ids.contains(&profile);
        let criteria = before_snapshot
            .into_iter()
            .flat_map(|snapshot| {
                snapshot
                    .index
                    .iter()
                    .flat_map(|index| index.criterion_status.keys())
            })
            .chain(after_snapshot.into_iter().flat_map(|snapshot| {
                snapshot
                    .index
                    .iter()
                    .flat_map(|index| index.criterion_status.keys())
            }))
            .cloned()
            .collect::<BTreeSet<_>>();

        for criterion in criteria {
            let before = if !before_configured {
                ProfileProofState::NotConfigured
            } else {
                before_snapshot
                    .map(|snapshot| proof_state(snapshot, &criterion))
                    .unwrap_or(ProfileProofState::Unknown)
            };
            let after = if !after_configured {
                if before_configured {
                    ProfileProofState::ProfileRemoved
                } else {
                    ProfileProofState::NotConfigured
                }
            } else {
                after_snapshot
                    .map(|snapshot| proof_state(snapshot, &criterion))
                    .unwrap_or(ProfileProofState::Unknown)
            };
            if before == after {
                continue;
            }
            changes.push(ProfileProofChange {
                profile: profile.clone(),
                criterion: criterion.to_string(),
                regression: before == ProfileProofState::Owned && is_proof_regression(after),
                before,
                after,
            });
        }
    }
    changes.sort_by(|a, b| (&a.profile, &a.criterion).cmp(&(&b.profile, &b.criterion)));
    (inventory_profiles, changes)
}

fn is_proof_regression(after: ProfileProofState) -> bool {
    matches!(
        after,
        ProfileProofState::MissingImplementation
            | ProfileProofState::MissingOwner
            | ProfileProofState::ConflictingOwners
            | ProfileProofState::InvalidBoundary
            | ProfileProofState::Planned
            | ProfileProofState::Deprecated
            | ProfileProofState::Inapplicable
            | ProfileProofState::Removed
            | ProfileProofState::NotConfigured
            | ProfileProofState::ProfileRemoved
    )
}

fn proof_state(snapshot: &ProfileProofSnapshot, criterion: &SpecAnchor) -> ProfileProofState {
    let Some(index) = snapshot.index.as_ref() else {
        return ProfileProofState::Unknown;
    };
    let Some(assessment) = snapshot.assessment.as_ref() else {
        return ProfileProofState::Unknown;
    };
    let Some(status) = index.criterion_status.get(criterion) else {
        return ProfileProofState::Removed;
    };
    match status {
        ItemStatus::Planned => return ProfileProofState::Planned,
        ItemStatus::Deprecated => return ProfileProofState::Deprecated,
        ItemStatus::Implemented => {}
    }
    if !index.criterion_applies_to_profile(criterion) {
        return ProfileProofState::Inapplicable;
    }
    let Some(obligation) = assessment.obligation(criterion) else {
        return ProfileProofState::Unknown;
    };
    if !obligation.has_implementation() {
        // An authored exact link that failed to resolve under a partial
        // inventory is not evidence that the implementation is absent. Keep
        // that distinction visible in PR comparisons.
        if index.assessment_is_partial()
            && index
                .all_criteria_to_implementation_targets
                .get(criterion)
                .is_some_and(|targets| !targets.is_empty())
        {
            return ProfileProofState::IncompleteInventory;
        }
        return ProfileProofState::MissingImplementation;
    }
    if obligation
        .proofs
        .iter()
        .any(|proof| proof.boundary_issue.is_some() || !proof.duplicate_with.is_empty())
    {
        return ProfileProofState::InvalidBoundary;
    }
    if obligation.has_owner_conflict() {
        return ProfileProofState::ConflictingOwners;
    }
    if obligation.has_one_owner() {
        return ProfileProofState::Owned;
    }
    if obligation
        .proofs
        .iter()
        .any(|proof| !proof.unknown_claims.is_empty())
    {
        return ProfileProofState::Unknown;
    }
    if index.assessment_is_partial() {
        return ProfileProofState::IncompleteInventory;
    }
    ProfileProofState::MissingOwner
}

fn identity_path(identity: &str) -> Option<&str> {
    let (_, rest) = identity.split_once(':')?;
    Some(rest.split("::").next().unwrap_or(rest))
}

fn claim_declaration(
    index: &SpecIndex,
    criterion: &SpecAnchor,
    target_reference: &str,
) -> Option<TargetClaim> {
    let target = index
        .all_criteria_to_verification_targets
        .get(criterion)?
        .iter()
        .find(|target| target.to_string() == target_reference)?;
    index
        .target(target)?
        .claims
        .iter()
        .find_map(|claim| match claim {
            TargetClaim::Verifies { proof } if &proof.criterion == criterion => Some(claim.clone()),
            _ => None,
        })
}

fn claim_assessments(
    proof_assessment: &ProofAssessment,
    criterion: &SpecAnchor,
) -> BTreeMap<String, VerificationAssessment> {
    proof_assessment
        .verification_claims_for_criterion(criterion)
        .map(|(target, assessment)| (target.to_string(), assessment.clone()))
        .collect()
}

fn add_always_review(
    related: &mut BTreeMap<String, (SpecEntry, BTreeSet<DisplayReason>, BTreeSet<ReferencePath>)>,
    gaps: &mut Vec<EvidenceGap>,
    workspace: &SpecWorkspace,
    index: &SpecIndex,
    changes: &[ChangedPath],
    _side: &str,
) {
    for rule in &workspace.config.review.always {
        let mut builder = GlobSetBuilder::new();
        let mut invalid = false;
        for pattern in &rule.paths {
            match Glob::new(&pattern.0) {
                Ok(glob) => {
                    builder.add(glob);
                }
                Err(error) => {
                    invalid = true;
                    gaps.push(EvidenceGap {
                        kind: "invalid-review-pattern".into(),
                        path: None,
                        id: Some(rule.id.clone()),
                        message: error.to_string(),
                    });
                }
            }
        }
        if invalid {
            continue;
        }
        let Ok(globs) = builder.build() else {
            continue;
        };
        for change in changes {
            for path in [Some(change.path.as_str()), change.old_path.as_deref()]
                .into_iter()
                .flatten()
            {
                if !globs.is_match(path) {
                    continue;
                }
                for item in &rule.items {
                    if !index
                        .item_anchors
                        .contains_key(&mitase_spec_model::SpecId(item.clone()))
                    {
                        gaps.push(EvidenceGap {
                            kind: "unknown-review-item".into(),
                            path: Some(path.into()),
                            id: Some(item.clone()),
                            message: format!(
                                "review rule {} refers to an unknown specification item",
                                rule.id
                            ),
                        });
                        continue;
                    }
                    add_item(
                        related,
                        workspace,
                        item,
                        DisplayReason::Always,
                        ReferencePath {
                            changed_path: path.into(),
                            relation: vec![format!("review:{}", rule.id)],
                            rule_id: Some(rule.id.clone()),
                        },
                    );
                }
            }
        }
    }
}

fn add_item(
    related: &mut BTreeMap<String, (SpecEntry, BTreeSet<DisplayReason>, BTreeSet<ReferencePath>)>,
    workspace: &SpecWorkspace,
    item: &str,
    reason: DisplayReason,
    path: ReferencePath,
) {
    let Some(entry) = item_entry(workspace, item) else {
        return;
    };
    let data = related
        .entry(item.into())
        .or_insert_with(|| (entry, BTreeSet::new(), BTreeSet::new()));
    data.1.insert(reason);
    data.2.insert(path);
}

fn item_entry(workspace: &SpecWorkspace, id: &str) -> Option<SpecEntry> {
    for loaded in &workspace.documents {
        match &loaded.document {
            SemanticDocument::Philosophies { philosophies, .. } => {
                if let Some(x) = philosophies.iter().find(|x| x.id.0 == id) {
                    return Some(SpecEntry {
                        kind: "philosophy".into(),
                        title: x.title.clone(),
                    });
                }
            }
            SemanticDocument::Policies { policies, .. } => {
                if let Some(x) = policies.iter().find(|x| x.id.0 == id) {
                    return Some(SpecEntry {
                        kind: "policy".into(),
                        title: x.title.clone(),
                    });
                }
            }
            SemanticDocument::Requirements { requirements, .. } => {
                if let Some(x) = requirements.iter().find(|x| x.id.0 == id) {
                    return Some(SpecEntry {
                        kind: "requirement".into(),
                        title: x.title.clone(),
                    });
                }
            }
            SemanticDocument::Features { features, .. } => {
                if let Some(x) = features.iter().find(|x| x.id.0 == id) {
                    return Some(SpecEntry {
                        kind: "feature".into(),
                        title: x.title.clone(),
                    });
                }
            }
        }
    }
    None
}
