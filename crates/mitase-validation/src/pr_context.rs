use crate::ProofBoundary;
use crate::{
    InventoryCompleteness, InventoryProfileAssessment, NativeTestAuditAssignment,
    ProfileEvaluation, ProofAssessment, VerificationAssessment, VerificationAssessmentStatus,
    WorkspaceProfileEvaluation,
};
use globset::{Glob, GlobSetBuilder};
use mitase_diagnostics::Severity;
use mitase_inventory::{ArtifactUnitKind, SemanticChange, SemanticChangeKind};
use mitase_project_model::ValidationPreset;
use mitase_spec_model::{
    ExactSelector, ItemStatus, LocalAnchorKind, SemanticDocument, SpecAnchor, TargetClaim,
};
use mitase_workspace::{AnchorValue, SpecIndex, SpecWorkspace};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const PR_CONTEXT_REPORT_VERSION: &str = "mitase/pr-context-report/v7";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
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
    pub profile: String,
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
    pub proof_identities_changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_implementations: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_implementations: Option<Vec<String>>,
    pub before_proofs: Option<Vec<ProfileProofIdentity>>,
    pub after_proofs: Option<Vec<ProfileProofIdentity>>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeTestAuditChange {
    pub profile: String,
    pub identity: String,
    pub before: Option<NativeTestAuditAssignment>,
    pub after: Option<NativeTestAuditAssignment>,
}

/// Canonical proof boundary and exact owner identities for a Criterion in one
/// profile. Proof names and Contract labels are omitted because they are
/// provenance, not obligation identity.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProfileProofIdentity {
    pub boundary: Option<String>,
    pub boundary_issue: Option<crate::ProofBoundaryIssue>,
    pub owners: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProfileInventoryComparison {
    pub profile: String,
    pub base: Option<InventoryProfileAssessment>,
    pub head: Option<InventoryProfileAssessment>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScopeChangeImpact {
    Reduced,
    Expanded,
    Changed,
    Unknown,
}

/// A canonical before/after difference that can change which obligations or
/// repository artifacts participate in validation. It reports effective
/// facts rather than source YAML text.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScopeChange {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    pub impact: ScopeChangeImpact,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvidenceGap {
    pub kind: String,
    pub path: Option<String>,
    pub id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PrGateOutcome {
    Pass,
    Fail,
    Incomplete,
}

impl PrGateOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Incomplete => "incomplete",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct PrGateFinding {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    pub subject: String,
    pub message: String,
}

/// Result of applying the PR gate to the report's canonical base/head facts.
/// Review-required changes are visible but do not fail the gate by themselves.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PrGateAssessment {
    pub outcome: PrGateOutcome,
    pub regressions: Vec<PrGateFinding>,
    pub review_required: Vec<PrGateFinding>,
    pub incomplete: Vec<PrGateFinding>,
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
    pub native_test_audit_changes: Vec<NativeTestAuditChange>,
    pub scope_changes: Vec<ScopeChange>,
    pub evidence_gaps: Vec<EvidenceGap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate: Option<PrGateAssessment>,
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
                .any(|assessment| !inventory_assessment_complete(assessment))
            || self.evidence_gaps.iter().any(|gap| {
                gap.kind == "profile-inventory-unavailable"
                    && gap
                        .id
                        .as_deref()
                        .is_some_and(|id| id == "head" || id.starts_with("head:"))
            })
    }

    /// Whether the base/head inventory comparison has all evidence required
    /// to make a complete statement about configured profiles.
    pub fn inventory_comparison_is_partial(&self) -> bool {
        if self.semantic_base.status != "complete" || self.inventory_profiles.is_empty() {
            return true;
        }
        if self.evidence_gaps.iter().any(|gap| {
            gap.kind == "profile-inventory-unavailable"
                && gap.id.as_deref().is_some_and(|id| {
                    id == "base"
                        || id == "head"
                        || id.starts_with("base:")
                        || id.starts_with("head:")
                })
        }) {
            return true;
        }

        self.inventory_profiles.iter().any(|comparison| {
            let profile_added = self.scope_changes.iter().any(|change| {
                change.kind == "profile-added"
                    && change.profile.as_deref() == Some(comparison.profile.as_str())
            });
            let profile_removed = self.scope_changes.iter().any(|change| {
                change.kind == "profile-removed"
                    && change.profile.as_deref() == Some(comparison.profile.as_str())
            });
            (!profile_added
                && !comparison
                    .base
                    .as_ref()
                    .is_some_and(inventory_assessment_complete))
                || (!profile_removed
                    && !comparison
                        .head
                        .as_ref()
                        .is_some_and(inventory_assessment_complete))
        })
    }
}

fn inventory_assessment_complete(assessment: &InventoryProfileAssessment) -> bool {
    assessment.completeness == InventoryCompleteness::Complete
        && assessment
            .scopes
            .iter()
            .all(|scope| scope.status == mitase_inventory::InventoryScopeStatus::Complete)
}

/// Classify already-computed PR comparison facts for an opt-in CI gate.
/// This does not resolve artifacts or re-evaluate Proofs.
pub fn assess_pr_gate(report: &PrContextReport) -> PrGateAssessment {
    let mut regressions = BTreeSet::new();
    let mut review_required = BTreeSet::new();
    let mut incomplete = BTreeSet::new();

    if report.semantic_base.status != "complete" {
        incomplete.insert(PrGateFinding {
            code: "base-unavailable".into(),
            profile: None,
            subject: report.revision.base_sha.clone(),
            message: report
                .semantic_base
                .reason
                .clone()
                .unwrap_or_else(|| "the base snapshot has no semantic comparison".into()),
        });
    }
    if report.inventory_profiles.is_empty() {
        incomplete.insert(PrGateFinding {
            code: "inventory-comparison-unavailable".into(),
            profile: None,
            subject: "inventory profiles".into(),
            message: "neither revision supplied a profile assessment to compare".into(),
        });
    }

    for comparison in &report.inventory_profiles {
        let profile_added = report.scope_changes.iter().any(|change| {
            change.kind == "profile-added"
                && change.profile.as_deref() == Some(comparison.profile.as_str())
        });
        let profile_removed = report.scope_changes.iter().any(|change| {
            change.kind == "profile-removed"
                && change.profile.as_deref() == Some(comparison.profile.as_str())
        });
        for (side, assessment, expected) in [
            ("base", comparison.base.as_ref(), !profile_added),
            ("head", comparison.head.as_ref(), !profile_removed),
        ] {
            if !expected {
                continue;
            }
            match assessment {
                Some(assessment) if inventory_assessment_complete(assessment) => {}
                Some(assessment) => {
                    let mut found_scope = false;
                    for scope in assessment.scopes.iter().filter(|scope| {
                        scope.status != mitase_inventory::InventoryScopeStatus::Complete
                    }) {
                        found_scope = true;
                        incomplete.insert(PrGateFinding {
                            code: "inventory-scope-incomplete".into(),
                            profile: Some(comparison.profile.clone()),
                            subject: format!(
                                "{side}:{}:{}",
                                scope.provider,
                                scope.scope.to_string_lossy()
                            ),
                            message: format!("{side} inventory scope is {:?}", scope.status),
                        });
                    }
                    if assessment.completeness != InventoryCompleteness::Complete || !found_scope {
                        incomplete.insert(PrGateFinding {
                            code: "inventory-profile-incomplete".into(),
                            profile: Some(comparison.profile.clone()),
                            subject: side.into(),
                            message: assessment.error.clone().unwrap_or_else(|| {
                                format!("{side} profile inventory is {:?}", assessment.completeness)
                            }),
                        });
                    }
                }
                None => {
                    incomplete.insert(PrGateFinding {
                        code: "inventory-profile-unavailable".into(),
                        profile: Some(comparison.profile.clone()),
                        subject: side.into(),
                        message: format!("{side} has no comparable inventory assessment"),
                    });
                }
            }
        }
    }
    for gap in report
        .evidence_gaps
        .iter()
        .filter(|gap| gap.kind == "profile-inventory-unavailable")
    {
        incomplete.insert(PrGateFinding {
            code: "inventory-profile-unavailable".into(),
            profile: None,
            subject: gap
                .id
                .clone()
                .or_else(|| gap.path.clone())
                .unwrap_or_default(),
            message: gap.message.clone(),
        });
    }

    for change in &report.profile_proof_changes {
        let current_before = is_current_proof_state(change.before);
        let proof_boundary_removed = proof_boundary_subset_removed(change);
        let implementation_link_removed = profile_inventory_is_complete(report, &change.profile)
            && implementation_identity_subset_removed(change);
        if current_before
            && is_current_proof_state(change.after)
            && (change.before_implementations.is_none() || change.after_implementations.is_none())
        {
            incomplete.insert(PrGateFinding {
                code: "implementation-comparison-incomplete".into(),
                profile: Some(change.profile.clone()),
                subject: change.criterion.clone(),
                message: "one side has current implementation relations whose exact identities could not be compared".into(),
            });
        }
        if change.regression
            || (current_before && is_proof_scope_reduction(change.after))
            || proof_boundary_removed
            || implementation_link_removed
        {
            regressions.insert(PrGateFinding {
                code: if change.regression {
                    "proof-regressed".into()
                } else if proof_boundary_removed {
                    "proof-boundary-removed".into()
                } else if implementation_link_removed {
                    "implementation-link-removed".into()
                } else {
                    "current-obligation-removed".into()
                },
                profile: Some(change.profile.clone()),
                subject: change.criterion.clone(),
                message: format!(
                    "Proof state changed from {:?} to {:?}",
                    change.before, change.after
                ),
            });
        } else if matches!(
            change.before,
            ProfileProofState::Unknown | ProfileProofState::IncompleteInventory
        ) || matches!(
            change.after,
            ProfileProofState::Unknown | ProfileProofState::IncompleteInventory
        ) {
            incomplete.insert(PrGateFinding {
                code: "proof-comparison-incomplete".into(),
                profile: Some(change.profile.clone()),
                subject: change.criterion.clone(),
                message: format!(
                    "Proof state changed from {:?} to {:?}",
                    change.before, change.after
                ),
            });
        } else if change.proof_identities_changed || implementation_identity_requires_review(change)
        {
            review_required.insert(PrGateFinding {
                code: if implementation_identity_requires_review(change) {
                    "implementation-identities-changed".into()
                } else {
                    "proof-identity-changed".into()
                },
                profile: Some(change.profile.clone()),
                subject: change.criterion.clone(),
                message: if implementation_identity_requires_review(change) {
                    "resolved implementation identities changed while the Criterion remained comparable".into()
                } else {
                    "the canonical Proof boundary or owner identities changed while the Criterion remained comparable".into()
                },
            });
        }
    }

    for change in &report.native_test_audit_changes {
        let finding = PrGateFinding {
            code: if change.after.is_none() {
                "native-test-audit-removed".into()
            } else {
                "native-test-audit-changed".into()
            },
            profile: Some(change.profile.clone()),
            subject: change.identity.clone(),
            message: if change.after.is_none() {
                "an active native test lost its reviewed audit assignment".into()
            } else {
                "an active native test audit assignment was added or changed".into()
            },
        };
        if change.after.is_none() {
            regressions.insert(finding);
        } else {
            review_required.insert(finding);
        }
    }

    for change in &report.scope_changes {
        let finding = PrGateFinding {
            code: if change.impact == ScopeChangeImpact::Reduced {
                "validation-scope-reduced".into()
            } else {
                "scope-change-requires-review".into()
            },
            profile: change.profile.clone(),
            subject: format!("{}:{}", change.kind, change.subject),
            message: format!(
                "effective validation scope changed from {} to {} ({:?})",
                change.before.as_deref().unwrap_or("∅"),
                change.after.as_deref().unwrap_or("∅"),
                change.impact
            ),
        };
        match change.impact {
            ScopeChangeImpact::Reduced => {
                regressions.insert(finding);
            }
            ScopeChangeImpact::Changed | ScopeChangeImpact::Unknown => {
                review_required.insert(finding);
            }
            ScopeChangeImpact::Expanded => {}
        }
    }

    let outcome = if !incomplete.is_empty() {
        PrGateOutcome::Incomplete
    } else if !regressions.is_empty() {
        PrGateOutcome::Fail
    } else {
        PrGateOutcome::Pass
    };
    PrGateAssessment {
        outcome,
        regressions: regressions.into_iter().collect(),
        review_required: review_required.into_iter().collect(),
        incomplete: incomplete.into_iter().collect(),
    }
}

fn is_current_proof_state(state: ProfileProofState) -> bool {
    matches!(
        state,
        ProfileProofState::Owned
            | ProfileProofState::MissingImplementation
            | ProfileProofState::MissingOwner
            | ProfileProofState::ConflictingOwners
            | ProfileProofState::InvalidBoundary
            | ProfileProofState::IncompleteInventory
            | ProfileProofState::Unknown
    )
}

fn is_proof_scope_reduction(state: ProfileProofState) -> bool {
    matches!(
        state,
        ProfileProofState::Planned
            | ProfileProofState::Deprecated
            | ProfileProofState::Inapplicable
            | ProfileProofState::Removed
            | ProfileProofState::NotConfigured
            | ProfileProofState::ProfileRemoved
    )
}

fn proof_boundary_subset_removed(change: &ProfileProofChange) -> bool {
    fn boundaries(identities: &[ProfileProofIdentity]) -> Option<BTreeSet<&str>> {
        identities
            .iter()
            .map(|identity| identity.boundary.as_deref())
            .collect::<Option<BTreeSet<_>>>()
    }

    let (Some(before), Some(after)) = (&change.before_proofs, &change.after_proofs) else {
        return false;
    };
    let (Some(before), Some(after)) = (boundaries(before), boundaries(after)) else {
        return false;
    };
    !before.is_empty() && after.len() < before.len() && after.is_subset(&before)
}

fn implementation_identity_subset_removed(change: &ProfileProofChange) -> bool {
    let (Some(before), Some(after)) = (
        &change.before_implementations,
        &change.after_implementations,
    ) else {
        return false;
    };
    let before = before.iter().collect::<BTreeSet<_>>();
    let after = after.iter().collect::<BTreeSet<_>>();
    !before.is_empty() && after.len() < before.len() && after.is_subset(&before)
}

fn implementation_identity_requires_review(change: &ProfileProofChange) -> bool {
    let (Some(before), Some(after)) = (
        &change.before_implementations,
        &change.after_implementations,
    ) else {
        return false;
    };
    let before = before.iter().collect::<BTreeSet<_>>();
    let after = after.iter().collect::<BTreeSet<_>>();
    before != after && !before.is_subset(&after)
}

fn profile_inventory_is_complete(report: &PrContextReport, profile: &str) -> bool {
    report
        .inventory_profiles
        .iter()
        .find(|comparison| comparison.profile == profile)
        .is_some_and(|comparison| {
            comparison
                .base
                .as_ref()
                .is_some_and(inventory_assessment_complete)
                && comparison
                    .head
                    .as_ref()
                    .is_some_and(inventory_assessment_complete)
        })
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
    let has_base = base.is_some();
    let head_index = head.index;
    let base_workspace = base.map(|base| base.workspace);
    let head = head.workspace;
    let base_evaluation =
        base.map(|side| WorkspaceProfileEvaluation::build_with_index(side.workspace, side.index));
    let head_evaluation = WorkspaceProfileEvaluation::build_with_index(head, head_index);
    let mut profile_sides = Vec::new();
    for profile in base_evaluation
        .as_ref()
        .into_iter()
        .flat_map(|evaluation| &evaluation.profiles)
    {
        if let (Some(workspace), Some(index)) =
            (profile.workspace.as_deref(), profile.index.as_deref())
        {
            profile_sides.push((workspace, index, "base"));
        }
    }
    for profile in &head_evaluation.profiles {
        if let (Some(workspace), Some(index)) =
            (profile.workspace.as_deref(), profile.index.as_deref())
        {
            profile_sides.push((workspace, index, "head"));
        }
    }
    let mut changed_symbol_identities: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for change in semantic_changes {
        let identity = change
            .after_identity
            .as_deref()
            .or(change.before_identity.as_deref())
            .unwrap_or_default();
        if profile_sides
            .iter()
            .flat_map(|(_, index, _)| &index.artifact_units)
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
        base_evaluation.as_ref(),
        base_workspace.is_some(),
        &head_evaluation,
        &mut gaps,
    );
    let native_test_audit_changes =
        compare_native_test_audit(base_evaluation.as_ref(), &head_evaluation);
    let mut scope_changes = compare_effective_scope(base_workspace, head, &inventory_profiles);

    for change in changes {
        let paths: Vec<&str> = change
            .old_path
            .as_deref()
            .into_iter()
            .chain([change.path.as_str()])
            .collect();
        let mut owners = BTreeSet::new();
        let mut resolved_targets = BTreeSet::new();
        for (side, index, side_name) in profile_sides.iter().copied() {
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
        let specification_change = profile_sides.iter().any(|(workspace, _, _)| {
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
        let has_declared_target = |side: &str| {
            profile_sides
                .iter()
                .filter(|(_, _, candidate_side)| *candidate_side == side)
                .any(|(_, index, _)| {
                    paths
                        .iter()
                        .any(|path| index.path_to_targets.contains_key(*path))
                })
        };
        let has_resolved_target = |side: &str| {
            profile_sides
                .iter()
                .filter(|(_, _, candidate_side)| *candidate_side == side)
                .any(|(_, index, _)| {
                    paths.iter().any(|path| {
                        index.path_to_targets.get(*path).is_some_and(|targets| {
                            targets
                                .iter()
                                .any(|target| index.target_to_artifact.contains_key(target))
                        })
                    })
                })
        };
        let base_declared = has_base && has_declared_target("base");
        let head_declared = has_declared_target("head");
        let base_bound = has_base && has_resolved_target("base");
        let head_bound = has_resolved_target("head");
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
        let is_symbol = profile_sides
            .iter()
            .flat_map(|(_, index, _)| &index.artifact_units)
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
            profile_sides
                .iter()
                .filter(|(_, _, side)| *side == "base")
                .any(|(_, index, _)| {
                    index
                        .target_to_artifact
                        .values()
                        .any(|value| value == identity)
                })
        });
        let head_bound = change.after_identity.as_ref().is_some_and(|identity| {
            profile_sides
                .iter()
                .filter(|(_, _, side)| *side == "head")
                .any(|(_, index, _)| {
                    index
                        .target_to_artifact
                        .values()
                        .any(|value| value == identity)
                })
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
    for (workspace, index, _) in profile_sides.iter().copied() {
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
    for (_, index, _) in profile_sides.iter().copied() {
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
        for (side, index, side_name) in profile_sides.iter().copied() {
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
    let profile_ids = base_evaluation
        .as_ref()
        .into_iter()
        .flat_map(|evaluation| {
            evaluation
                .profiles
                .iter()
                .map(|profile| profile.profile.clone())
        })
        .chain(
            head_evaluation
                .profiles
                .iter()
                .map(|profile| profile.profile.clone()),
        )
        .collect::<BTreeSet<_>>();
    for criterion in affected_criteria {
        for profile in &profile_ids {
            let base_profile = base_evaluation
                .as_ref()
                .and_then(|evaluation| evaluation.profile(profile));
            let head_profile = head_evaluation.profile(profile);
            let base_claims = if has_base {
                base_profile
                    .and_then(|profile| profile.proof_assessment.as_deref())
                    .map(|assessment| claim_assessments(assessment, &criterion))
                    .unwrap_or_default()
            } else {
                BTreeMap::new()
            };
            let head_claims = head_profile
                .and_then(|profile| profile.proof_assessment.as_deref())
                .map(|assessment| claim_assessments(assessment, &criterion))
                .unwrap_or_default();
            let claims: BTreeSet<_> = base_claims
                .keys()
                .chain(head_claims.keys())
                .cloned()
                .collect();
            for claim in claims {
                let before = base_claims.get(&claim).cloned();
                let after = head_claims.get(&claim).cloned();
                let declaration = base_profile
                    .and_then(|profile| profile.index.as_deref())
                    .and_then(|index| claim_declaration(index, &criterion, &claim))
                    .or_else(|| {
                        head_profile
                            .and_then(|profile| profile.index.as_deref())
                            .and_then(|index| claim_declaration(index, &criterion, &claim))
                    })
                    .expect("indexed verification target retains its declaration");
                verifications.insert(
                    (profile.clone(), criterion.to_string(), claim.clone()),
                    VerificationEvidence {
                        profile: profile.clone(),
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
                    id: Some(format!("{profile}:{criterion}")),
                    message: format!(
                        "No verification claim is declared for affected Criterion {criterion} in profile {profile}."
                    ),
                });
            }
        }
    }

    artifacts.sort_by(|a, b| (&a.path, &a.symbol).cmp(&(&b.path, &b.symbol)));
    gaps.sort_by(|a, b| {
        (&a.kind, &a.path, &a.id, &a.message).cmp(&(&b.kind, &b.path, &b.id, &b.message))
    });
    gaps.dedup_by(|a, b| {
        a.kind == b.kind && a.path == b.path && a.id == b.id && a.message == b.message
    });
    scope_changes.sort_by(|a, b| {
        (&a.kind, &a.profile, &a.subject, &a.before, &a.after)
            .cmp(&(&b.kind, &b.profile, &b.subject, &b.before, &b.after))
    });
    scope_changes.dedup();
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
        native_test_audit_changes,
        scope_changes,
        evidence_gaps: gaps,
        gate: None,
    }
}

fn compare_native_test_audit(
    base: Option<&WorkspaceProfileEvaluation>,
    head: &WorkspaceProfileEvaluation,
) -> Vec<NativeTestAuditChange> {
    let mut changes = Vec::new();
    let Some(base) = base else {
        return changes;
    };
    for head_profile in &head.profiles {
        let Some(head_assessment) = head_profile.proof_assessment.as_deref() else {
            continue;
        };
        let (base_tests, base_inventory_is_complete) = match base.profile(&head_profile.profile) {
            Some(base_profile) => {
                let Some(base_assessment) = base_profile.proof_assessment.as_deref() else {
                    continue;
                };
                (
                    base_assessment
                        .native_tests
                        .iter()
                        .map(|test| (test.identity.as_str(), test))
                        .collect::<BTreeMap<_, _>>(),
                    inventory_assessment_complete(&base_profile.inventory),
                )
            }
            // A profile absent from the selected base has no active native tests there.
            None => (BTreeMap::new(), true),
        };
        for test in head_assessment.native_tests.iter().filter(|test| {
            test.applicability == mitase_inventory::InventoryTestApplicability::Active
        }) {
            let before = match base_tests.get(test.identity.as_str()) {
                Some(base_test)
                    if base_test.applicability
                        == mitase_inventory::InventoryTestApplicability::Active =>
                {
                    base_test.audit.as_ref()
                }
                Some(_) => None,
                None if base_inventory_is_complete => None,
                None => continue,
            };
            let after = test.audit.as_ref();
            if before == after {
                continue;
            }
            changes.push(NativeTestAuditChange {
                profile: head_profile.profile.clone(),
                identity: test.identity.clone(),
                before: before.cloned(),
                after: after.cloned(),
            });
        }
    }
    changes.sort_by(|left, right| {
        (&left.profile, &left.identity).cmp(&(&right.profile, &right.identity))
    });
    changes
}

fn compare_effective_scope(
    base: Option<&SpecWorkspace>,
    head: &SpecWorkspace,
    inventory_profiles: &[ProfileInventoryComparison],
) -> Vec<ScopeChange> {
    let Some(base) = base else {
        return Vec::new();
    };
    let mut changes = Vec::new();
    let roots_before = base
        .config
        .workspace
        .spec_roots
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<BTreeSet<_>>();
    let roots_after = head
        .config
        .workspace
        .spec_roots
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<BTreeSet<_>>();
    for root in roots_before.difference(&roots_after) {
        changes.push(scope_change(
            "spec-root",
            None,
            root,
            Some(root),
            None,
            ScopeChangeImpact::Reduced,
        ));
    }
    for root in roots_after.difference(&roots_before) {
        changes.push(scope_change(
            "spec-root",
            None,
            root,
            None,
            Some(root),
            ScopeChangeImpact::Expanded,
        ));
    }

    let excludes_before = base
        .config
        .workspace
        .excludes
        .iter()
        .map(|pattern| pattern.0.clone())
        .collect::<BTreeSet<_>>();
    let excludes_after = head
        .config
        .workspace
        .excludes
        .iter()
        .map(|pattern| pattern.0.clone())
        .collect::<BTreeSet<_>>();
    for pattern in excludes_after.difference(&excludes_before) {
        changes.push(scope_change(
            "exclude-added",
            None,
            pattern,
            None,
            Some(pattern),
            ScopeChangeImpact::Reduced,
        ));
    }
    for pattern in excludes_before.difference(&excludes_after) {
        changes.push(scope_change(
            "exclude-removed",
            None,
            pattern,
            Some(pattern),
            None,
            ScopeChangeImpact::Expanded,
        ));
    }

    let profiles_before = base
        .config
        .inventory
        .profiles
        .iter()
        .map(|profile| profile.id.as_str())
        .collect::<BTreeSet<_>>();
    let profiles_after = head
        .config
        .inventory
        .profiles
        .iter()
        .map(|profile| profile.id.as_str())
        .collect::<BTreeSet<_>>();
    for profile in profiles_before.difference(&profiles_after) {
        changes.push(scope_change(
            "profile-removed",
            Some(profile),
            profile,
            Some(profile),
            None,
            ScopeChangeImpact::Reduced,
        ));
    }
    for profile in profiles_after.difference(&profiles_before) {
        changes.push(scope_change(
            "profile-added",
            Some(profile),
            profile,
            None,
            Some(profile),
            ScopeChangeImpact::Expanded,
        ));
    }

    for profile in profiles_before.intersection(&profiles_after) {
        let before = base
            .config
            .inventory
            .profiles
            .iter()
            .find(|candidate| candidate.id == **profile);
        let after = head
            .config
            .inventory
            .profiles
            .iter()
            .find(|candidate| candidate.id == **profile);
        let (Some(before), Some(after)) = (before, after) else {
            continue;
        };
        let providers_before = before.providers.keys().collect::<BTreeSet<_>>();
        let providers_after = after.providers.keys().collect::<BTreeSet<_>>();
        for provider in providers_before.difference(&providers_after) {
            changes.push(scope_change(
                "inventory-provider-removed",
                Some(profile),
                provider,
                Some("configured"),
                None,
                ScopeChangeImpact::Reduced,
            ));
        }
        for provider in providers_after.difference(&providers_before) {
            changes.push(scope_change(
                "inventory-provider-added",
                Some(profile),
                provider,
                None,
                Some("configured"),
                ScopeChangeImpact::Expanded,
            ));
        }
        for provider in providers_before.intersection(&providers_after) {
            let before_settings = before
                .providers
                .get(*provider)
                .expect("provider key exists");
            let after_settings = after.providers.get(*provider).expect("provider key exists");
            let before_roots = provider_roots(before_settings);
            let after_roots = provider_roots(after_settings);
            let roots_changed = match (before_roots.as_ref(), after_roots.as_ref()) {
                (Some(before_roots), Some(after_roots)) => {
                    let lost_scope = before_roots.iter().any(|before_root| {
                        !after_roots
                            .iter()
                            .any(|after_root| repo_path_contains(after_root, before_root))
                    });
                    let gained_scope = after_roots.iter().any(|after_root| {
                        !before_roots
                            .iter()
                            .any(|before_root| repo_path_contains(before_root, after_root))
                    });
                    if lost_scope {
                        changes.push(scope_change(
                            "inventory-provider-roots",
                            Some(profile),
                            provider,
                            Some(&before_roots.join(", ")),
                            Some(&after_roots.join(", ")),
                            ScopeChangeImpact::Reduced,
                        ));
                    } else if gained_scope {
                        changes.push(scope_change(
                            "inventory-provider-roots",
                            Some(profile),
                            provider,
                            Some(&before_roots.join(", ")),
                            Some(&after_roots.join(", ")),
                            ScopeChangeImpact::Expanded,
                        ));
                    }
                    lost_scope || gained_scope
                }
                (None, None) => false,
                _ => {
                    changes.push(scope_change(
                        "inventory-provider-roots",
                        Some(profile),
                        provider,
                        before_roots
                            .as_ref()
                            .map(|roots| roots.join(", "))
                            .as_deref(),
                        after_roots
                            .as_ref()
                            .map(|roots| roots.join(", "))
                            .as_deref(),
                        ScopeChangeImpact::Unknown,
                    ));
                    true
                }
            };
            if provider_settings_without_roots(before_settings)
                != provider_settings_without_roots(after_settings)
            {
                changes.push(scope_change(
                    "inventory-provider-changed",
                    Some(profile),
                    provider,
                    Some("configured"),
                    Some("changed"),
                    ScopeChangeImpact::Unknown,
                ));
            } else if before_settings != after_settings && !roots_changed {
                // A provider value without a `roots` field is still a real
                // setting change; keep it visible for review.
                changes.push(scope_change(
                    "inventory-provider-changed",
                    Some(profile),
                    provider,
                    Some("configured"),
                    Some("changed"),
                    ScopeChangeImpact::Unknown,
                ));
            }
        }
    }

    if base.config.validation.preset != head.config.validation.preset {
        let before = format!("{:?}", base.config.validation.preset).to_lowercase();
        let after = format!("{:?}", head.config.validation.preset).to_lowercase();
        let impact = match (base.config.validation.preset, head.config.validation.preset) {
            (ValidationPreset::Strict, ValidationPreset::Standard) => ScopeChangeImpact::Reduced,
            (ValidationPreset::Standard, ValidationPreset::Strict) => ScopeChangeImpact::Expanded,
            _ => ScopeChangeImpact::Changed,
        };
        changes.push(scope_change(
            "validation-preset",
            None,
            "validation.preset",
            Some(&before),
            Some(&after),
            impact,
        ));
    }

    let rule_ids = base
        .config
        .validation
        .rules
        .keys()
        .chain(head.config.validation.rules.keys())
        .collect::<BTreeSet<_>>();
    for rule in rule_ids {
        let before = effective_rule_severity(&base.config, rule);
        let after = effective_rule_severity(&head.config, rule);
        if before == after {
            continue;
        }
        let impact = match (before.as_deref(), after.as_deref()) {
            (Some(before), Some(after)) if severity_rank(after) < severity_rank(before) => {
                ScopeChangeImpact::Reduced
            }
            (Some(before), Some(after)) if severity_rank(after) > severity_rank(before) => {
                ScopeChangeImpact::Expanded
            }
            (None, Some(_)) => ScopeChangeImpact::Expanded,
            (Some(_), None) => ScopeChangeImpact::Reduced,
            _ => ScopeChangeImpact::Unknown,
        };
        changes.push(scope_change(
            "validation-rule-severity",
            None,
            rule,
            before.as_deref(),
            after.as_deref(),
            impact,
        ));
    }

    if base.config.validation.changed.require_owned_changes
        != head.config.validation.changed.require_owned_changes
    {
        let (before, after) = (
            base.config.validation.changed.require_owned_changes,
            head.config.validation.changed.require_owned_changes,
        );
        changes.push(scope_change(
            "validation-change-ownership",
            None,
            "validation.changed.require_owned_changes",
            Some(if before { "true" } else { "false" }),
            Some(if after { "true" } else { "false" }),
            if before && !after {
                ScopeChangeImpact::Reduced
            } else {
                ScopeChangeImpact::Expanded
            },
        ));
    }

    for comparison in inventory_profiles {
        let Some(before) = comparison.base.as_ref() else {
            continue;
        };
        let Some(after) = comparison.head.as_ref() else {
            continue;
        };
        let scopes_before = before
            .scopes
            .iter()
            .map(|scope| (inventory_scope_key(scope), scope))
            .collect::<BTreeMap<_, _>>();
        let scopes_after = after
            .scopes
            .iter()
            .map(|scope| (inventory_scope_key(scope), scope))
            .collect::<BTreeMap<_, _>>();
        let scope_keys = scopes_before
            .keys()
            .chain(scopes_after.keys())
            .collect::<BTreeSet<_>>();
        for key in scope_keys {
            let before_scope = scopes_before.get(key);
            let after_scope = scopes_after.get(key);
            let before_status = before_scope.map(|scope| inventory_scope_status(scope.status));
            let after_status = after_scope.map(|scope| inventory_scope_status(scope.status));
            if before_status == after_status {
                continue;
            }
            let impact = match (before_status, after_status) {
                (Some("complete"), Some(_)) | (Some(_), None) => ScopeChangeImpact::Reduced,
                (Some(_), Some("complete")) | (None, Some(_)) => ScopeChangeImpact::Expanded,
                _ => ScopeChangeImpact::Unknown,
            };
            changes.push(scope_change(
                "inventory-scope",
                Some(&comparison.profile),
                key,
                before_status,
                after_status,
                impact,
            ));
        }
    }

    changes
}

fn scope_change(
    kind: &str,
    profile: Option<&str>,
    subject: &str,
    before: Option<&str>,
    after: Option<&str>,
    impact: ScopeChangeImpact,
) -> ScopeChange {
    ScopeChange {
        kind: kind.into(),
        profile: profile.map(str::to_owned),
        subject: subject.into(),
        before: before.map(str::to_owned),
        after: after.map(str::to_owned),
        impact,
    }
}

fn inventory_scope_key(scope: &mitase_inventory::InventoryScopeAssessment) -> String {
    format!(
        "{}:{}:root={}",
        scope.provider,
        scope.scope.to_string_lossy(),
        scope
            .root
            .as_ref()
            .map(|root| root.to_string_lossy())
            .unwrap_or_else(|| ".".into())
    )
}

fn provider_roots(settings: &serde_yaml::Value) -> Option<Vec<String>> {
    let serde_yaml::Value::Mapping(mapping) = settings else {
        return None;
    };
    let roots = mapping.get(serde_yaml::Value::String("roots".into()))?;
    let serde_yaml::Value::Sequence(roots) = roots else {
        return None;
    };
    let mut roots = roots
        .iter()
        .map(|root| root.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()?;
    roots.sort();
    roots.dedup();
    Some(roots)
}

fn provider_settings_without_roots(settings: &serde_yaml::Value) -> serde_yaml::Value {
    let mut settings = settings.clone();
    if let serde_yaml::Value::Mapping(mapping) = &mut settings {
        mapping.remove(serde_yaml::Value::String("roots".into()));
    }
    settings
}

fn repo_path_contains(container: &str, path: &str) -> bool {
    container == "."
        || path == container
        || path
            .strip_prefix(container)
            .is_some_and(|remainder| remainder.starts_with('/'))
}

fn inventory_scope_status(status: mitase_inventory::InventoryScopeStatus) -> &'static str {
    use mitase_inventory::InventoryScopeStatus;
    match status {
        InventoryScopeStatus::Complete => "complete",
        InventoryScopeStatus::SelectedOnly => "selected-only",
        InventoryScopeStatus::Partial => "partial",
        InventoryScopeStatus::Missing => "missing",
        InventoryScopeStatus::Unknown => "unknown",
    }
}

fn effective_rule_severity(
    config: &mitase_project_model::ProjectConfig,
    rule_id: &str,
) -> Option<String> {
    if let Some(severity) = config.validation.rules.get(rule_id) {
        return Some(format!("{severity:?}").to_lowercase());
    }
    let metadata = crate::rule_metadata(rule_id)?;
    let severity = match config.validation.preset {
        ValidationPreset::Standard => metadata.standard_severity,
        ValidationPreset::Strict => metadata.strict_severity,
    }?;
    Some(severity_name(severity).into())
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "error" => 3,
        "warning" => 2,
        "info" => 1,
        _ => 0,
    }
}

fn profile_proof_snapshots(
    evaluation: &WorkspaceProfileEvaluation,
) -> BTreeMap<String, &ProfileEvaluation> {
    evaluation
        .profiles
        .iter()
        .map(|profile| (profile.profile.clone(), profile))
        .collect()
}

fn compare_profile_proofs(
    base_evaluation: Option<&WorkspaceProfileEvaluation>,
    has_base: bool,
    head_evaluation: &WorkspaceProfileEvaluation,
    gaps: &mut Vec<EvidenceGap>,
) -> (Vec<ProfileInventoryComparison>, Vec<ProfileProofChange>) {
    let base = base_evaluation.map(profile_proof_snapshots);
    let head = profile_proof_snapshots(head_evaluation);
    for (side, snapshots) in [("base", base.as_ref()), ("head", Some(&head))] {
        for snapshot in snapshots
            .into_iter()
            .flat_map(|snapshots| snapshots.values())
        {
            if snapshot.index.is_none() {
                gaps.push(EvidenceGap {
                    kind: "profile-inventory-unavailable".into(),
                    path: None,
                    id: Some(format!("{side}:{}", snapshot.profile)),
                    message: snapshot
                        .inventory
                        .error
                        .clone()
                        .unwrap_or_else(|| format!("{side} profile evaluation is unavailable")),
                });
            }
        }
    }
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
    if !has_base {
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
                    .as_deref()
                    .into_iter()
                    .flat_map(|index| index.criterion_status.keys())
            })
            .chain(after_snapshot.into_iter().flat_map(|snapshot| {
                snapshot
                    .index
                    .as_deref()
                    .into_iter()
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
            let before_proofs =
                before_snapshot.and_then(|snapshot| proof_identities(snapshot, &criterion));
            let after_proofs =
                after_snapshot.and_then(|snapshot| proof_identities(snapshot, &criterion));
            let before_implementations = before_snapshot
                .and_then(|snapshot| implementation_identities(snapshot, &criterion));
            let after_implementations =
                after_snapshot.and_then(|snapshot| implementation_identities(snapshot, &criterion));
            let proof_identities_changed = proof_identities_changed(&before_proofs, &after_proofs);
            let implementation_comparison_unknown = is_current_proof_state(before)
                && is_current_proof_state(after)
                && (before_implementations.is_none() || after_implementations.is_none());
            if before == after
                && !proof_identities_changed
                && !implementation_comparison_unknown
                && before_implementations == after_implementations
            {
                continue;
            }
            changes.push(ProfileProofChange {
                profile: profile.clone(),
                criterion: criterion.to_string(),
                regression: before == ProfileProofState::Owned && is_proof_regression(after),
                before,
                after,
                proof_identities_changed,
                before_implementations,
                after_implementations,
                before_proofs,
                after_proofs,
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

fn proof_identities_changed(
    before: &Option<Vec<ProfileProofIdentity>>,
    after: &Option<Vec<ProfileProofIdentity>>,
) -> bool {
    fn is_resolved(identities: &[ProfileProofIdentity]) -> bool {
        identities
            .iter()
            .all(|identity| identity.boundary.is_some() && identity.boundary_issue.is_none())
    }

    matches!((before, after), (Some(before), Some(after)) if is_resolved(before) && is_resolved(after) && before != after)
}

fn implementation_identities(
    snapshot: &ProfileEvaluation,
    criterion: &SpecAnchor,
) -> Option<Vec<String>> {
    let index = snapshot.index.as_deref()?;
    let assessment = snapshot.proof_assessment.as_deref()?;
    let obligation = assessment.obligation(criterion)?;

    // The assessment contains exact current implementation targets. Ensure
    // every authored present target for this Criterion was resolved before
    // comparing identities; an unresolved target is incomplete evidence.
    if index
        .all_criteria_to_implementation_targets
        .get(criterion)
        .into_iter()
        .flatten()
        .any(|target| {
            let current_item =
                index.item_status.get(&target.binding.item) != Some(&ItemStatus::Planned);
            let current_target = index.target(target).is_some_and(|artifact| {
                artifact.lifecycle != mitase_spec_model::ArtifactTargetLifecycle::Absent
            });
            current_item && current_target && !index.target_to_artifact.contains_key(target)
        })
    {
        return None;
    }

    let mut identities = obligation
        .implementations
        .iter()
        .map(|target| index.target_to_artifact.get(target).cloned())
        .collect::<Option<Vec<_>>>()?;
    identities.sort();
    identities.dedup();
    Some(identities)
}

fn proof_state(snapshot: &ProfileEvaluation, criterion: &SpecAnchor) -> ProfileProofState {
    let Some(index) = snapshot.index.as_deref() else {
        return ProfileProofState::Unknown;
    };
    let Some(assessment) = snapshot.proof_assessment.as_deref() else {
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
    if obligation.proofs.iter().any(|proof| {
        !proof.duplicate_with.is_empty()
            || matches!(
                proof.boundary_issue,
                Some(
                    crate::ProofBoundaryIssue::ScopeOutsideCriterion
                        | crate::ProofBoundaryIssue::AmbiguousContract
                )
            )
            || (proof.boundary_issue.is_some_and(|issue| {
                matches!(
                    issue,
                    crate::ProofBoundaryIssue::UnresolvedScope
                        | crate::ProofBoundaryIssue::UnresolvedContractBoundary
                )
            }) && !index.assessment_is_partial())
    }) {
        return ProfileProofState::InvalidBoundary;
    }
    if obligation.proofs.iter().any(|proof| {
        proof.boundary_issue == Some(crate::ProofBoundaryIssue::UnknownScopeApplicability)
    }) {
        return ProfileProofState::Unknown;
    }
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
    if obligation.has_owner_conflict() {
        return ProfileProofState::ConflictingOwners;
    }
    if index.assessment_is_partial()
        && obligation.proofs.iter().any(|proof| {
            matches!(
                proof.boundary_issue,
                Some(
                    crate::ProofBoundaryIssue::UnresolvedScope
                        | crate::ProofBoundaryIssue::UnresolvedContractBoundary
                )
            )
        })
    {
        return ProfileProofState::IncompleteInventory;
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

fn proof_identities(
    snapshot: &ProfileEvaluation,
    criterion: &SpecAnchor,
) -> Option<Vec<ProfileProofIdentity>> {
    let assessment = snapshot.proof_assessment.as_deref()?;
    let mut identities = assessment
        .obligation(criterion)
        .map(|obligation| {
            obligation
                .proofs
                .iter()
                .map(|proof| ProfileProofIdentity {
                    boundary: proof
                        .boundary
                        .as_ref()
                        .and_then(canonical_boundary_identity),
                    boundary_issue: proof.boundary_issue,
                    owners: proof
                        .owners
                        .iter()
                        .map(|owner| owner.identity.clone())
                        .collect(),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    identities.sort_by_key(|identity| serde_json::to_string(identity).unwrap_or_default());
    Some(identities)
}

fn canonical_boundary_identity(boundary: &ProofBoundary) -> Option<String> {
    match boundary {
        ProofBoundary::Criterion { criterion } => Some(format!("criterion:{criterion}")),
        ProofBoundary::Artifact { identity } => Some(format!("artifact:{identity}")),
        ProofBoundary::Contract { identity, .. } => serde_json::to_string(identity)
            .ok()
            .map(|value| format!("contract:{value}")),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        NativeTestAssessment, NativeTestAuditAssignment, NativeTestOwnershipStatus,
        ProfileEvaluation,
    };
    use mitase_inventory::InventoryTestApplicability;
    use std::sync::Arc;

    fn identity(boundary: &str) -> ProfileProofIdentity {
        ProfileProofIdentity {
            boundary: Some(boundary.into()),
            boundary_issue: None,
            owners: vec!["rust:tests/proof.rs::test::proof".into()],
        }
    }

    #[test]
    fn unavailable_profile_proof_identity_is_not_reported_as_a_change() {
        let before = Some(vec![identity("artifact:src/lib.rs::save")]);
        let after = None;
        assert!(!proof_identities_changed(&before, &after));
        assert!(!proof_identities_changed(&after, &before));
        assert!(proof_identities_changed(
            &before,
            &Some(vec![identity("artifact:src/lib.rs::recover")])
        ));
        let unresolved = Some(vec![ProfileProofIdentity {
            boundary: None,
            boundary_issue: Some(crate::ProofBoundaryIssue::UnresolvedScope),
            owners: vec!["rust:tests/proof.rs::test::proof".into()],
        }]);
        assert!(!proof_identities_changed(&before, &unresolved));
    }

    fn audit_assignment() -> NativeTestAuditAssignment {
        NativeTestAuditAssignment {
            group: "regressions".into(),
            role: "regression".into(),
            proof: None,
            rationale: "Protects the persistence boundary.".into(),
        }
    }

    fn profile_with_audit(audit: Option<NativeTestAuditAssignment>) -> WorkspaceProfileEvaluation {
        let mut assessment = ProofAssessment::default();
        assessment.native_tests.push(NativeTestAssessment {
            identity: "rust:tests/store.rs::test::store_recovers".into(),
            native_test: None,
            applicability: InventoryTestApplicability::Active,
            has_declared_owner: false,
            status: NativeTestOwnershipStatus::Unclaimed,
            reason: None,
            sources: vec![],
            proofs: vec![],
            audit,
        });
        WorkspaceProfileEvaluation {
            active_profile: "default".into(),
            profiles: vec![ProfileEvaluation {
                profile: "default".into(),
                workspace: None,
                index: None,
                proof_assessment: Some(Arc::new(assessment)),
                inventory: InventoryProfileAssessment {
                    profile: "default".into(),
                    completeness: InventoryCompleteness::Complete,
                    error: None,
                    scopes: vec![],
                },
            }],
        }
    }

    fn profile_without_tests() -> WorkspaceProfileEvaluation {
        let mut evaluation = profile_with_audit(None);
        evaluation.profiles[0].proof_assessment = Some(Arc::new(ProofAssessment::default()));
        evaluation
    }

    fn gate_report(change: NativeTestAuditChange) -> PrContextReport {
        PrContextReport {
            contract_version: PR_CONTEXT_REPORT_VERSION.into(),
            semantic_base: SemanticBase {
                status: "complete".into(),
                reason: None,
            },
            revision: RevisionContext {
                base_sha: "base".into(),
                head_sha: "head".into(),
                inventory_profile: "default".into(),
            },
            changed_artifacts: vec![],
            related_specifications: vec![],
            verification_evidence: vec![],
            inventory_profiles: vec![ProfileInventoryComparison {
                profile: "default".into(),
                base: Some(InventoryProfileAssessment {
                    profile: "default".into(),
                    completeness: InventoryCompleteness::Complete,
                    error: None,
                    scopes: vec![],
                }),
                head: Some(InventoryProfileAssessment {
                    profile: "default".into(),
                    completeness: InventoryCompleteness::Complete,
                    error: None,
                    scopes: vec![],
                }),
            }],
            profile_proof_changes: vec![],
            native_test_audit_changes: vec![change],
            scope_changes: vec![],
            evidence_gaps: vec![],
            gate: None,
        }
    }

    #[test]
    fn active_native_test_audit_changes_are_classified_by_the_pr_gate() {
        let base = profile_with_audit(Some(audit_assignment()));
        let removed = profile_with_audit(None);
        let removed = compare_native_test_audit(Some(&base), &removed);
        assert_eq!(removed.len(), 1);
        let gate = assess_pr_gate(&gate_report(removed[0].clone()));
        assert_eq!(gate.outcome, PrGateOutcome::Fail);
        assert_eq!(gate.regressions[0].code, "native-test-audit-removed");

        let before = profile_with_audit(None);
        let after = profile_with_audit(Some(audit_assignment()));
        let added = compare_native_test_audit(Some(&before), &after);
        assert_eq!(added.len(), 1);
        let gate = assess_pr_gate(&gate_report(added[0].clone()));
        assert_eq!(gate.outcome, PrGateOutcome::Pass);
        assert_eq!(gate.review_required[0].code, "native-test-audit-changed");

        let newly_active = compare_native_test_audit(
            Some(&profile_without_tests()),
            &profile_with_audit(Some(audit_assignment())),
        );
        assert_eq!(newly_active.len(), 1);
        assert_eq!(newly_active[0].before, None);
        assert_eq!(newly_active[0].after, Some(audit_assignment()));
        let gate = assess_pr_gate(&gate_report(newly_active[0].clone()));
        assert_eq!(gate.review_required[0].code, "native-test-audit-changed");

        let base_without_profile = WorkspaceProfileEvaluation {
            active_profile: "default".into(),
            profiles: vec![],
        };
        let mut head_with_new_profile = profile_with_audit(Some(audit_assignment()));
        head_with_new_profile.profiles[0].profile = "new-profile".into();
        head_with_new_profile.profiles[0].inventory.profile = "new-profile".into();
        let added_profile =
            compare_native_test_audit(Some(&base_without_profile), &head_with_new_profile);
        assert_eq!(added_profile.len(), 1);
        assert_eq!(added_profile[0].profile, "new-profile");
        assert_eq!(added_profile[0].before, None);
        assert_eq!(added_profile[0].after, Some(audit_assignment()));
        let gate = assess_pr_gate(&gate_report(added_profile[0].clone()));
        assert_eq!(gate.review_required[0].code, "native-test-audit-changed");
    }
}
