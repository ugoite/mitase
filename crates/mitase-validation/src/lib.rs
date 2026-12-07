#![forbid(unsafe_code)]
mod contract_boundary;
pub mod pr_context;
mod quality;
use anyhow::{Context, Result, bail};
pub use contract_boundary::ContractBoundaryIdentity;
use contract_boundary::{
    CriterionContractBoundaries, artifact_boundaries_overlap, resolve_contract_boundary_identity,
};
use mitase_diagnostics::{
    Diagnostic, DiagnosticSubject, Evidence, RelationRef, Severity, ValidationPhase,
    ValidationResult,
};
use mitase_inventory::{
    ArtifactExposure, ArtifactReachability, ArtifactUnit, ArtifactUnitKind,
    InventoryScopeAssessment, InventoryScopeStatus, InventoryTestApplicability, NativeTestIdentity,
    SourceSpan,
};
use mitase_project_model::{
    EffectiveProjectConfig, NativeTestAuditRole, ProjectConfig, ValidationPreset,
    ValidationSeverity, is_legacy_config_source,
};
use mitase_spec_model::{
    ArtifactTargetLifecycle, BindingRole, BoundTargetRef, ItemStatus, LocalAnchorKind,
    OwnershipSelector, RepoPath, Selector, SemanticDocument, SpecAnchor, TargetClaim,
};
use mitase_workspace::{
    AnchorValue, ArtifactResolution, ResolutionFailure, ResolvedTarget, SpecIndex, SpecWorkspace,
    map_target_resolutions, resolve_target_against_inventory, selector_supports_adapter,
    selector_supports_editable,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tempfile::TempDir;

/// The semantic status of a declared proof-owner relationship. It does not
/// execute the linked test or checker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VerificationAssessmentStatus {
    Valid,
    Invalid,
    CatalogOnly,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VerificationAssessmentReason {
    TargetNotFound,
    NotVerificationBinding,
    CatalogPlanned,
    CatalogDeprecated,
    CatalogAbsent,
    NotCurrentExactTarget,
    ConditionalTarget,
    NotProofOwnerTarget,
    CriterionNotFound,
    ProofNotFound,
    MissingCriterionClaim,
    MultipleCriterionClaims,
}

/// Execution-free semantic assessment for one declared Verification Claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VerificationAssessment {
    pub status: VerificationAssessmentStatus,
    pub verification: BoundTargetRef,
    pub proof: mitase_spec_model::ProofRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<VerificationAssessmentReason>,
}

/// One canonical native test or trusted checker identity and all authored
/// aliases that resolve to it. Aliases do not create additional proof owners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProofOwnerAssessment {
    pub proof: mitase_spec_model::ProofRef,
    pub identity: String,
    pub targets: Vec<BoundTargetRef>,
}

/// Canonical structural boundary for one proof obligation. Display names,
/// observations, aliases, facets, and participant counts never create a
/// boundary; only an existing Criterion, guaranteed Contract, or exact
/// resolved implementation identity can do so. Contract identity is separate
/// from this projection's authored anchor provenance; duplicate detection uses
/// the canonical key rather than the serialized provenance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ProofBoundary {
    Criterion {
        criterion: SpecAnchor,
    },
    Contract {
        contract: SpecAnchor,
        identity: ContractBoundaryIdentity,
        contracts: Vec<SpecAnchor>,
    },
    Artifact {
        identity: String,
    },
}

/// Structural key used for duplicate Proof detection. `ProofBoundary` also
/// carries display provenance, which must not change this identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ProofBoundaryKey {
    Criterion(SpecAnchor),
    Contract(ContractBoundaryIdentity),
    Artifact(String),
}

impl ProofBoundary {
    fn key(&self) -> ProofBoundaryKey {
        match self {
            Self::Criterion { criterion } => ProofBoundaryKey::Criterion(criterion.clone()),
            Self::Contract { identity, .. } => ProofBoundaryKey::Contract(identity.clone()),
            Self::Artifact { identity } => ProofBoundaryKey::Artifact(identity.clone()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProofBoundaryIssue {
    ScopeOutsideCriterion,
    UnresolvedScope,
    UnresolvedContractBoundary,
    UnknownScopeApplicability,
    AmbiguousContract,
}

/// Owner-resolution facts for one explicit or implicit proof obligation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProofObligationAssessment {
    pub proof: mitase_spec_model::ProofRef,
    pub boundary: Option<ProofBoundary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary_issue: Option<ProofBoundaryIssue>,
    pub boundary_scope: Option<BoundTargetRef>,
    pub duplicate_with: Vec<mitase_spec_model::ProofRef>,
    pub owners: Vec<ProofOwnerAssessment>,
    pub invalid_claims: Vec<BoundTargetRef>,
    pub catalog_claims: Vec<BoundTargetRef>,
    pub unknown_claims: Vec<BoundTargetRef>,
}

impl ProofObligationAssessment {
    pub fn has_unique_boundary(&self) -> bool {
        self.boundary.is_some() && self.boundary_issue.is_none() && self.duplicate_with.is_empty()
    }

    pub fn has_one_owner(&self) -> bool {
        self.has_unique_boundary() && self.owners.len() == 1
    }
}

/// The derived proof obligation for one current Criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionProofAssessment {
    pub criterion: SpecAnchor,
    pub implementations: Vec<BoundTargetRef>,
    pub proofs: Vec<ProofObligationAssessment>,
}

impl CriterionProofAssessment {
    pub fn has_implementation(&self) -> bool {
        !self.implementations.is_empty()
    }

    pub fn has_one_owner(&self) -> bool {
        !self.proofs.is_empty()
            && self
                .proofs
                .iter()
                .all(ProofObligationAssessment::has_one_owner)
    }

    pub fn has_owner_conflict(&self) -> bool {
        self.proofs.iter().any(|proof| proof.owners.len() > 1)
    }
}

/// Immutable proof facts derived once from a workspace index snapshot.
/// Consumers project this result rather than rechecking ownership rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProofAssessment {
    pub obligations: BTreeMap<SpecAnchor, CriterionProofAssessment>,
    pub native_tests: Vec<NativeTestAssessment>,
    pub native_test_audit_issues: Vec<NativeTestAuditIssue>,
    claims: BTreeMap<mitase_spec_model::ProofRef, BTreeMap<BoundTargetRef, VerificationAssessment>>,
    contract_boundaries: BTreeMap<SpecAnchor, CriterionContractBoundaries>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProofReport {
    pub obligations: Vec<ProofReportEntry>,
    pub claims: Vec<VerificationAssessment>,
    pub native_tests: Vec<NativeTestAssessment>,
}

/// Static ownership state for one exact native test identity found by the
/// repository inventory. It does not imply that the test ran or passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeTestOwnershipStatus {
    Owned,
    Unclaimed,
    Unknown,
    Inactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeTestOwnershipReason {
    ConditionalReachability,
    MissingNativeIdentity,
    ConflictingInventoryRecords,
    ConflictingProofOwners,
}

/// Exact source provenance for a discovered native test identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTestSource {
    pub path: RepoPath,
    pub span: SourceSpan,
}

/// Inventory-derived reverse view of native tests and canonical Proof owners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTestAssessment {
    pub identity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_test: Option<NativeTestIdentity>,
    /// Applicability is independent of collection completeness and ownership.
    pub applicability: InventoryTestApplicability,
    /// An exact authored link exists, even if it did not resolve as an owner.
    #[serde(skip)]
    pub has_declared_owner: bool,
    pub status: NativeTestOwnershipStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<NativeTestOwnershipReason>,
    pub sources: Vec<NativeTestSource>,
    pub proofs: Vec<mitase_spec_model::ProofRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit: Option<NativeTestAuditAssignment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTestAuditAssignment {
    pub group: String,
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeTestAuditIssue {
    pub group: Option<String>,
    pub identity: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProofReportEntry {
    pub source: String,
    pub assessment: CriterionProofAssessment,
}

pub fn build_proof_report_from_assessment(
    workspace: &SpecWorkspace,
    index: &SpecIndex,
    assessment: &ProofAssessment,
) -> ProofReport {
    let obligations = assessment
        .obligations
        .values()
        .map(|obligation| ProofReportEntry {
            source: index
                .item_paths
                .get(&obligation.criterion.item)
                .map(|path| {
                    path.strip_prefix(&workspace.root)
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/")
                })
                .unwrap_or_default(),
            assessment: obligation.clone(),
        })
        .collect();
    let claims = assessment
        .claims
        .values()
        .flat_map(|claims| claims.values().cloned())
        .collect();
    ProofReport {
        obligations,
        claims,
        native_tests: assessment.native_tests.clone(),
    }
}

type NativeTestSourceLocation = (String, RepoPath, usize, usize, usize, usize);

fn native_test_source_location(unit: &ArtifactUnit) -> NativeTestSourceLocation {
    (
        unit.adapter.clone(),
        unit.path.clone(),
        unit.span.byte_start,
        unit.span.byte_end,
        unit.span.line_start,
        unit.span.line_end,
    )
}

fn artifact_test_records_agree(first: &ArtifactUnit, other: &ArtifactUnit) -> bool {
    first.identity == other.identity
        && first.adapter == other.adapter
        && first.path == other.path
        && first.kind == other.kind
        && first.exposure == other.exposure
        && first.reachability == other.reachability
        && first.span == other.span
        && first.digest == other.digest
        && first.structural_digest == other.structural_digest
        && first.native_test == other.native_test
        && first.native_test_applicability == other.native_test_applicability
}

fn derive_native_test_assessments(
    index: &SpecIndex,
    obligations: &BTreeMap<SpecAnchor, CriterionProofAssessment>,
    claims: &BTreeMap<
        mitase_spec_model::ProofRef,
        BTreeMap<BoundTargetRef, VerificationAssessment>,
    >,
) -> Vec<NativeTestAssessment> {
    let mut units_by_identity = BTreeMap::<String, Vec<(usize, &ArtifactUnit)>>::new();
    for (position, unit) in index.artifact_units.iter().enumerate() {
        if unit.exposure == ArtifactExposure::Test {
            units_by_identity
                .entry(unit.identity.clone())
                .or_default()
                .push((position, unit));
        }
    }

    // A source-level test symbol and its resolved native test are separate
    // inventory units. Collapse the source symbol only when the exact same
    // adapter, path, and span has one consistent native identity. Multiple
    // harnesses can legitimately give one source function several native
    // identities, so ambiguous and unresolved source rows remain visible.
    let reliable_native_identities = units_by_identity
        .iter()
        .filter_map(|(identity, units)| {
            let first = units.first()?.1;
            (first.native_test.is_some()
                && units
                    .iter()
                    .all(|(_, unit)| artifact_test_records_agree(first, unit)))
            .then(|| identity.clone())
        })
        .collect::<BTreeSet<_>>();
    let mut native_identities_by_location =
        BTreeMap::<NativeTestSourceLocation, BTreeSet<String>>::new();
    for identity in &reliable_native_identities {
        let units = &units_by_identity[identity];
        let unit = units[0].1;
        native_identities_by_location
            .entry(native_test_source_location(unit))
            .or_default()
            .insert(identity.clone());
    }
    let aliased_source_units = units_by_identity
        .values()
        .flatten()
        .filter_map(|(position, unit)| {
            if unit.native_test.is_some() {
                return None;
            }
            native_identities_by_location
                .get(&native_test_source_location(unit))
                .is_some_and(|identities| identities.len() == 1)
                .then_some(*position)
        })
        .collect::<BTreeSet<_>>();

    let mut proofs_by_identity = BTreeMap::<String, BTreeSet<mitase_spec_model::ProofRef>>::new();
    let conflicting_proof_owners = obligations
        .values()
        .flat_map(|obligation| obligation.proofs.iter())
        .filter(|proof| proof.owners.len() > 1)
        .flat_map(|proof| proof.owners.iter().map(|owner| owner.identity.clone()))
        .collect::<BTreeSet<_>>();
    for proof in obligations
        .values()
        .flat_map(|obligation| obligation.proofs.iter())
    {
        for owner in &proof.owners {
            proofs_by_identity
                .entry(owner.identity.clone())
                .or_default()
                .insert(proof.proof.clone());
        }
    }

    let current_proofs = obligations
        .values()
        .flat_map(|obligation| obligation.proofs.iter().map(|proof| proof.proof.clone()))
        .collect::<BTreeSet<_>>();
    let mut declared_proofs_by_identity = proofs_by_identity.clone();
    for (proof, targets) in claims {
        if !current_proofs.contains(proof) {
            continue;
        }
        for target in targets.keys() {
            if let Some(identity) = index
                .target_to_artifact
                .get(target)
                .or_else(|| index.conditional_target_to_artifact.get(target))
            {
                declared_proofs_by_identity
                    .entry(identity.clone())
                    .or_default()
                    .insert(proof.clone());
            }
        }
    }

    units_by_identity
        .into_iter()
        .filter_map(|(identity, indexed_units)| {
            let units = indexed_units
                .into_iter()
                .filter_map(|(position, unit)| {
                    (!aliased_source_units.contains(&position)).then_some(unit)
                })
                .collect::<Vec<_>>();
            if units.is_empty() {
                return None;
            }
            let mut sources = units
                .iter()
                .map(|unit| NativeTestSource {
                    path: unit.path.clone(),
                    span: unit.span.clone(),
                })
                .collect::<Vec<_>>();
            sources.sort_by(|left, right| {
                (
                    &left.path,
                    left.span.byte_start,
                    left.span.byte_end,
                    left.span.line_start,
                    left.span.line_end,
                )
                    .cmp(&(
                        &right.path,
                        right.span.byte_start,
                        right.span.byte_end,
                        right.span.line_start,
                        right.span.line_end,
                    ))
            });
            sources.dedup();

            let first_reachability = &units[0].reachability;
            let first_unit = units[0];
            let records_agree = units
                .iter()
                .all(|unit| artifact_test_records_agree(first_unit, unit));
            let first_native_test = &units[0].native_test;
            let native_identity_agrees = units
                .iter()
                .all(|unit| unit.native_test == *first_native_test);
            let native_test = native_identity_agrees
                .then(|| first_native_test.clone())
                .flatten();
            let first_applicability = units[0].native_test_applicability;
            let applicability_agrees = units
                .iter()
                .all(|unit| unit.native_test_applicability == first_applicability);
            let applicability = if !applicability_agrees {
                InventoryTestApplicability::Unknown
            } else if let Some(applicability) = first_applicability {
                applicability
            } else if native_test.is_some() {
                match first_reachability {
                    ArtifactReachability::Active => InventoryTestApplicability::Active,
                    ArtifactReachability::Inactive => InventoryTestApplicability::Inactive,
                    ArtifactReachability::Conditional { .. } => InventoryTestApplicability::Unknown,
                }
            } else {
                // A source-level test candidate without a canonical runner
                // identity cannot establish native applicability.
                InventoryTestApplicability::Unknown
            };

            let (status, reason) = if !records_agree || !native_identity_agrees {
                (
                    NativeTestOwnershipStatus::Unknown,
                    Some(NativeTestOwnershipReason::ConflictingInventoryRecords),
                )
            } else {
                match first_reachability {
                    ArtifactReachability::Inactive => (NativeTestOwnershipStatus::Inactive, None),
                    ArtifactReachability::Conditional { .. } => (
                        NativeTestOwnershipStatus::Unknown,
                        Some(NativeTestOwnershipReason::ConditionalReachability),
                    ),
                    ArtifactReachability::Active => match &native_test {
                        None => (
                            NativeTestOwnershipStatus::Unknown,
                            Some(NativeTestOwnershipReason::MissingNativeIdentity),
                        ),
                        Some(_) if conflicting_proof_owners.contains(&identity) => (
                            NativeTestOwnershipStatus::Unknown,
                            Some(NativeTestOwnershipReason::ConflictingProofOwners),
                        ),
                        Some(_) => {
                            if proofs_by_identity
                                .get(&identity)
                                .is_some_and(|proofs| !proofs.is_empty())
                            {
                                (NativeTestOwnershipStatus::Owned, None)
                            } else {
                                (NativeTestOwnershipStatus::Unclaimed, None)
                            }
                        }
                    },
                }
            };
            let proofs = if status == NativeTestOwnershipStatus::Owned {
                proofs_by_identity
                    .get(&identity)
                    .into_iter()
                    .flat_map(|proofs| proofs.iter().cloned())
                    .collect()
            } else {
                Vec::new()
            };
            let has_declared_owner = declared_proofs_by_identity
                .get(&identity)
                .is_some_and(|proofs| !proofs.is_empty());

            Some(NativeTestAssessment {
                identity,
                native_test,
                applicability,
                has_declared_owner,
                status,
                reason,
                sources,
                proofs,
                audit: None,
            })
        })
        .collect()
}

fn derive_native_test_audit(
    index: &SpecIndex,
    obligations: &BTreeMap<SpecAnchor, CriterionProofAssessment>,
    native_tests: &mut [NativeTestAssessment],
) -> Vec<NativeTestAuditIssue> {
    let Some(manifest) = &index.native_test_audit else {
        return Vec::new();
    };

    let mut issues = Vec::new();
    let group_id_counts = manifest
        .groups
        .iter()
        .fold(BTreeMap::new(), |mut counts, group| {
            *counts.entry(group.id.as_str()).or_insert(0usize) += 1;
            counts
        });
    let mut candidate_assignments = BTreeMap::<String, Vec<NativeTestAuditAssignment>>::new();
    let inventory_is_complete = index.inventory_error.is_none()
        && index
            .inventory_scopes
            .iter()
            .all(|scope| scope.status == InventoryScopeStatus::Complete);
    for group in &manifest.groups {
        let group_has_identity = !group.id.trim().is_empty();
        let group_is_unique = group_has_identity && group_id_counts[group.id.as_str()] == 1;
        let group_has_rationale = !group.rationale.trim().is_empty();
        let group_has_tests = !group.tests.is_empty();
        let profile_exists = index.inventory_profile_ids.contains(&group.profile);
        if !group_is_unique || !group_has_identity {
            issues.push(NativeTestAuditIssue {
                group: Some(group.id.clone()),
                identity: None,
                message: "native test audit group IDs must be non-empty and unique".into(),
            });
        }
        if !profile_exists {
            issues.push(NativeTestAuditIssue {
                group: Some(group.id.clone()),
                identity: None,
                message: format!(
                    "native test audit references unknown profile {:?}",
                    group.profile
                ),
            });
        }
        if !group_has_rationale {
            issues.push(NativeTestAuditIssue {
                group: Some(group.id.clone()),
                identity: None,
                message: "native test audit rationale must not be empty".into(),
            });
        }
        if !group_has_tests {
            issues.push(NativeTestAuditIssue {
                group: Some(group.id.clone()),
                identity: None,
                message: "native test audit groups must list at least one exact test identity"
                    .into(),
            });
        }
        if group.profile != index.active_inventory_profile || !profile_exists {
            continue;
        }

        let (role, proof) = match &group.role {
            NativeTestAuditRole::SupportsProof { proof } => {
                let parsed = proof
                    .rsplit_once("/proof.")
                    .and_then(|(criterion, local_id)| {
                        let criterion = criterion.parse::<SpecAnchor>().ok()?;
                        if criterion.kind != LocalAnchorKind::Criterion {
                            return None;
                        }
                        let obligation = obligations.get(&criterion)?;
                        let proof_ref = obligation
                            .proofs
                            .iter()
                            .find(|candidate| candidate.proof.id.0 == local_id)?;
                        (proof_ref.proof.to_string() == *proof).then(|| proof_ref.proof.clone())
                    });
                if parsed.is_none() {
                    issues.push(NativeTestAuditIssue {
                        group: Some(group.id.clone()),
                        identity: None,
                        message: format!(
                            "native test audit references unknown current Proof {proof:?}"
                        ),
                    });
                }
                ("supports-proof", parsed)
            }
            NativeTestAuditRole::Regression => ("regression", None),
        };

        let unique_tests = group.tests.iter().collect::<BTreeSet<_>>();
        let mut group_valid = group_is_unique
            && group_has_identity
            && group_has_rationale
            && group_has_tests
            && unique_tests.len() == group.tests.len()
            && profile_exists
            && (!matches!(&group.role, NativeTestAuditRole::SupportsProof { .. })
                || proof.is_some());
        if unique_tests.len() != group.tests.len() {
            issues.push(NativeTestAuditIssue {
                group: Some(group.id.clone()),
                identity: None,
                message: "native test audit groups must not repeat an identity".into(),
            });
        }
        let mut members = Vec::new();
        for identity in &group.tests {
            let Some(test) = native_tests.iter().find(|test| test.identity == *identity) else {
                if inventory_is_complete {
                    issues.push(NativeTestAuditIssue {
                        group: Some(group.id.clone()),
                        identity: Some(identity.clone()),
                        message: "native test audit identity does not resolve in this complete profile inventory".into(),
                    });
                    group_valid = false;
                }
                continue;
            };
            if test.native_test.is_none()
                || test.applicability != InventoryTestApplicability::Active
                || matches!(
                    test.reason,
                    Some(
                        NativeTestOwnershipReason::ConditionalReachability
                            | NativeTestOwnershipReason::MissingNativeIdentity
                            | NativeTestOwnershipReason::ConflictingInventoryRecords
                    )
                )
                || test.status == NativeTestOwnershipStatus::Inactive
            {
                issues.push(NativeTestAuditIssue {
                    group: Some(group.id.clone()),
                    identity: Some(identity.clone()),
                    message:
                        "native test audit identity must resolve to one active exact native test"
                            .into(),
                });
                group_valid = false;
                continue;
            }
            if let Some(proof) = &proof
                && obligations
                    .get(&proof.criterion)
                    .and_then(|obligation| {
                        obligation.proofs.iter().find(|entry| entry.proof == *proof)
                    })
                    .is_some_and(|entry| {
                        entry.owners.iter().any(|owner| owner.identity == *identity)
                    })
            {
                issues.push(NativeTestAuditIssue {
                    group: Some(group.id.clone()),
                    identity: Some(identity.clone()),
                    message: "a Proof's primary owner cannot also be listed as supporting evidence for the same Proof".into(),
                });
                group_valid = false;
                continue;
            }
            members.push(identity.clone());
        }
        if group_valid {
            for identity in members {
                candidate_assignments.entry(identity).or_default().push(
                    NativeTestAuditAssignment {
                        group: group.id.clone(),
                        role: role.into(),
                        proof: proof.as_ref().map(ToString::to_string),
                        rationale: group.rationale.clone(),
                    },
                );
            }
        }
    }

    let mut assignments = BTreeMap::new();
    for (identity, candidates) in candidate_assignments {
        if candidates.len() != 1 {
            issues.push(NativeTestAuditIssue {
                group: None,
                identity: Some(identity),
                message:
                    "an exact native test identity can belong to only one audit group per profile"
                        .into(),
            });
            continue;
        }
        assignments.insert(
            identity,
            candidates.into_iter().next().expect("one assignment"),
        );
    }
    for test in native_tests {
        test.audit = assignments.remove(&test.identity);
    }
    issues
}

impl ProofAssessment {
    pub fn evaluate(index: &SpecIndex) -> Self {
        let mut claims = BTreeMap::new();
        for (proof, candidates) in &index.all_proofs_to_verification_targets {
            let mut candidates = candidates.clone();
            candidates.sort();
            candidates.dedup();
            let assessments: BTreeMap<BoundTargetRef, VerificationAssessment> = candidates
                .into_iter()
                .map(|target| {
                    let assessment = assess_verification_reference(index, &target, proof);
                    (target, assessment)
                })
                .collect();
            claims.insert(proof.clone(), assessments);
        }

        let mut contract_boundaries = BTreeMap::<SpecAnchor, CriterionContractBoundaries>::new();
        for (contract_anchor, contract) in &index.contracts {
            if index.item_status.get(&contract_anchor.item) != Some(&ItemStatus::Implemented) {
                continue;
            }
            let identity = resolve_contract_boundary_identity(index, contract);
            for criterion in &contract.guarantees {
                let boundaries = contract_boundaries.entry(criterion.clone()).or_default();
                if let Some(identity) = &identity {
                    boundaries
                        .resolved
                        .entry(identity.clone())
                        .or_default()
                        .push(contract_anchor.clone());
                } else {
                    boundaries.unresolved.push(contract_anchor.clone());
                }
            }
        }
        for boundaries in contract_boundaries.values_mut() {
            for contracts in boundaries.resolved.values_mut() {
                contracts.sort();
                contracts.dedup();
            }
            boundaries.unresolved.sort();
            boundaries.unresolved.dedup();
        }

        let obligations = index
            .criterion_status
            .iter()
            .filter(|(criterion, _)| index.criterion_is_current(criterion))
            .map(|(criterion, _)| {
                let mut implementations = index
                    .criteria_to_implementation_targets
                    .get(criterion)
                    .cloned()
                    .unwrap_or_default();
                implementations.sort();
                implementations.dedup();

                let mut proofs: Vec<ProofObligationAssessment> = match index.anchor(criterion) {
                    Some(AnchorValue::Criterion(criterion_value)) => criterion_value
                        .proofs
                        .iter()
                        .map(|proof_value| {
                            let proof = mitase_spec_model::ProofRef {
                                criterion: criterion.clone(),
                                id: proof_value.id.clone(),
                            };
                            let (boundary, boundary_issue) = resolve_proof_boundary(
                                index,
                                criterion,
                                proof_value.scope.as_ref(),
                                contract_boundaries.get(criterion),
                            );
                            let mut owners: BTreeMap<String, Vec<BoundTargetRef>> = BTreeMap::new();
                            let mut invalid_claims = Vec::new();
                            let mut catalog_claims = Vec::new();
                            let mut unknown_claims = Vec::new();
                            for (target, assessment) in claims.get(&proof).into_iter().flatten() {
                                match assessment.status {
                                    VerificationAssessmentStatus::Valid => {
                                        if let Some(identity) = index.target_to_artifact.get(target)
                                        {
                                            owners
                                                .entry(identity.clone())
                                                .or_default()
                                                .push(target.clone());
                                        }
                                    }
                                    VerificationAssessmentStatus::Invalid => {
                                        invalid_claims.push(target.clone())
                                    }
                                    VerificationAssessmentStatus::CatalogOnly => {
                                        catalog_claims.push(target.clone())
                                    }
                                    VerificationAssessmentStatus::Unknown => {
                                        unknown_claims.push(target.clone())
                                    }
                                }
                            }
                            let owners = owners
                                .into_iter()
                                .map(|(identity, mut targets)| {
                                    targets.sort();
                                    targets.dedup();
                                    ProofOwnerAssessment {
                                        proof: proof.clone(),
                                        identity,
                                        targets,
                                    }
                                })
                                .collect();
                            invalid_claims.sort();
                            invalid_claims.dedup();
                            catalog_claims.sort();
                            catalog_claims.dedup();
                            unknown_claims.sort();
                            unknown_claims.dedup();
                            ProofObligationAssessment {
                                proof,
                                boundary,
                                boundary_issue,
                                boundary_scope: proof_value.scope.clone(),
                                duplicate_with: Vec::new(),
                                owners,
                                invalid_claims,
                                catalog_claims,
                                unknown_claims,
                            }
                        })
                        .collect(),
                    _ => Vec::new(),
                };

                let mut proofs_by_boundary = BTreeMap::<ProofBoundaryKey, Vec<usize>>::new();
                for (position, proof) in proofs.iter().enumerate() {
                    if let (Some(boundary), None) = (&proof.boundary, proof.boundary_issue) {
                        proofs_by_boundary
                            .entry(boundary.key())
                            .or_default()
                            .push(position);
                    }
                }
                let mut duplicate_with = vec![BTreeSet::new(); proofs.len()];
                for positions in proofs_by_boundary
                    .values()
                    .filter(|positions| positions.len() > 1)
                {
                    for position in positions {
                        duplicate_with[*position].extend(
                            positions
                                .iter()
                                .filter(|other| *other != position)
                                .map(|other| proofs[*other].proof.clone()),
                        );
                    }
                }

                let contract_boundaries = proofs_by_boundary
                    .iter()
                    .filter_map(|(boundary, positions)| match boundary {
                        ProofBoundaryKey::Contract(identity) => Some((identity, positions)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                for left in 0..contract_boundaries.len() {
                    for right in (left + 1)..contract_boundaries.len() {
                        let (left_identity, left_positions) = contract_boundaries[left];
                        let (right_identity, right_positions) = contract_boundaries[right];
                        if left_identity.is_independent_from_in(right_identity, index) {
                            continue;
                        }
                        for left_position in left_positions {
                            for right_position in right_positions {
                                duplicate_with[*left_position]
                                    .insert(proofs[*right_position].proof.clone());
                                duplicate_with[*right_position]
                                    .insert(proofs[*left_position].proof.clone());
                            }
                        }
                    }
                }
                for left in 0..proofs.len() {
                    for right in (left + 1)..proofs.len() {
                        let (
                            Some(ProofBoundary::Artifact {
                                identity: left_identity,
                            }),
                            Some(ProofBoundary::Artifact {
                                identity: right_identity,
                            }),
                        ) = (&proofs[left].boundary, &proofs[right].boundary)
                        else {
                            continue;
                        };
                        if artifact_boundaries_overlap(index, left_identity, right_identity) {
                            duplicate_with[left].insert(proofs[right].proof.clone());
                            duplicate_with[right].insert(proofs[left].proof.clone());
                        }
                    }
                }
                for (proof, duplicates) in proofs.iter_mut().zip(duplicate_with) {
                    proof.duplicate_with = duplicates.into_iter().collect();
                }
                (
                    criterion.clone(),
                    CriterionProofAssessment {
                        criterion: criterion.clone(),
                        implementations,
                        proofs,
                    },
                )
            })
            .collect();

        let mut native_tests = derive_native_test_assessments(index, &obligations, &claims);
        let native_test_audit_issues =
            derive_native_test_audit(index, &obligations, &mut native_tests);
        Self {
            obligations,
            native_tests,
            native_test_audit_issues,
            claims,
            contract_boundaries,
        }
    }

    pub fn obligation(&self, criterion: &SpecAnchor) -> Option<&CriterionProofAssessment> {
        self.obligations.get(criterion)
    }

    pub fn verification_claim(
        &self,
        proof: &mitase_spec_model::ProofRef,
        verification: &BoundTargetRef,
    ) -> Option<&VerificationAssessment> {
        self.claims.get(proof)?.get(verification)
    }

    pub fn verification_claims_for_proof(
        &self,
        proof: &mitase_spec_model::ProofRef,
    ) -> impl Iterator<Item = (&BoundTargetRef, &VerificationAssessment)> {
        self.claims
            .get(proof)
            .into_iter()
            .flat_map(|claims| claims.iter())
    }

    pub fn verification_claims_for_criterion(
        &self,
        criterion: &SpecAnchor,
    ) -> impl Iterator<Item = (&BoundTargetRef, &VerificationAssessment)> {
        self.claims
            .iter()
            .filter(move |(proof, _)| &proof.criterion == criterion)
            .flat_map(|(_, claims)| claims.iter())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OverridePolicy {
    FixedError,
    Suppressible,
    Advisory,
}

#[derive(Debug, Clone, Copy)]
pub struct RuleMetadata {
    pub id: &'static str,
    pub title: &'static str,
    pub standard_severity: Option<Severity>,
    pub strict_severity: Option<Severity>,
    pub override_policy: OverridePolicy,
}
macro_rules! metadata {
    ($id:literal) => {
        RuleMetadata {
            id: $id,
            title: $id,
            standard_severity: None,
            strict_severity: None,
            override_policy: OverridePolicy::Suppressible,
        }
    };
}
macro_rules! strict_metadata {
    ($id:literal) => {
        RuleMetadata {
            id: $id,
            title: $id,
            standard_severity: Some(Severity::Warning),
            strict_severity: Some(Severity::Error),
            override_policy: OverridePolicy::Suppressible,
        }
    };
}
macro_rules! fixed_metadata {
    ($id:literal) => {
        RuleMetadata {
            id: $id,
            title: $id,
            standard_severity: None,
            strict_severity: None,
            override_policy: OverridePolicy::FixedError,
        }
    };
}
/// Advisory findings do not fail Standard validation by default. They can be
/// promoted explicitly when a repository adopts them as a gate.
macro_rules! advisory_metadata {
    ($id:literal) => {
        RuleMetadata {
            id: $id,
            title: $id,
            standard_severity: None,
            strict_severity: None,
            override_policy: OverridePolicy::Advisory,
        }
    };
}
macro_rules! strict_warning_metadata {
    ($id:literal) => {
        RuleMetadata {
            id: $id,
            title: $id,
            standard_severity: None,
            strict_severity: Some(Severity::Warning),
            override_policy: OverridePolicy::Suppressible,
        }
    };
}
macro_rules! graduated_metadata {
    ($id:literal) => {
        RuleMetadata {
            id: $id,
            title: $id,
            standard_severity: Some(Severity::Warning),
            strict_severity: Some(Severity::Error),
            override_policy: OverridePolicy::Suppressible,
        }
    };
}
pub static RULES: &[RuleMetadata] = &[
    fixed_metadata!("MITASE-SCHEMA-001"),
    fixed_metadata!("MITASE-SCHEMA-002"),
    fixed_metadata!("MITASE-ID-001"),
    fixed_metadata!("MITASE-ID-002"),
    fixed_metadata!("MITASE-ANCHOR-001"),
    fixed_metadata!("MITASE-ANCHOR-002"),
    fixed_metadata!("MITASE-ANCHOR-003"),
    fixed_metadata!("MITASE-AUTHORING-005"),
    metadata!("MITASE-PHILOSOPHY-001"),
    metadata!("MITASE-POLICY-001"),
    metadata!("MITASE-POLICY-002"),
    metadata!("MITASE-REQUIREMENT-001"),
    metadata!("MITASE-REQUIREMENT-002"),
    metadata!("MITASE-FEATURE-001"),
    fixed_metadata!("MITASE-FEATURE-002"),
    fixed_metadata!("MITASE-FEATURE-003"),
    metadata!("MITASE-BINDING-001"),
    metadata!("MITASE-BINDING-002"),
    fixed_metadata!("MITASE-BINDING-004"),
    fixed_metadata!("MITASE-TARGET-001"),
    fixed_metadata!("MITASE-TARGET-002"),
    fixed_metadata!("MITASE-TARGET-003"),
    fixed_metadata!("MITASE-TARGET-004"),
    fixed_metadata!("MITASE-TARGET-005"),
    fixed_metadata!("MITASE-INVENTORY-001"),
    graduated_metadata!("MITASE-INVENTORY-002"),
    metadata!("MITASE-FACET-001"),
    metadata!("MITASE-FACET-002"),
    fixed_metadata!("MITASE-CONTRACT-001"),
    fixed_metadata!("MITASE-CONTRACT-002"),
    fixed_metadata!("MITASE-CONTRACT-003"),
    metadata!("MITASE-CONTRACT-004"),
    fixed_metadata!("MITASE-CONTRACT-005"),
    fixed_metadata!("MITASE-CONTRACT-007"),
    metadata!("MITASE-DOC-001"),
    metadata!("MITASE-DOC-002"),
    fixed_metadata!("MITASE-GENERATED-001"),
    fixed_metadata!("MITASE-GENERATED-002"),
    metadata!("MITASE-OPERATION-001"),
    strict_metadata!("MITASE-CHANGE-001"),
    strict_metadata!("MITASE-CHANGE-002"),
    strict_metadata!("MITASE-CHANGE-003"),
    strict_metadata!("MITASE-CHANGE-004"),
    strict_metadata!("MITASE-CHANGE-005"),
    fixed_metadata!("MITASE-BASELINE-001"),
    fixed_metadata!("MITASE-CONFIG-RULE-001"),
    fixed_metadata!("MITASE-CONFIG-RULE-002"),
    fixed_metadata!("MITASE-CLI-001"),
    graduated_metadata!("MITASE-SCOPE-001"),
    graduated_metadata!("MITASE-SCOPE-002"),
    fixed_metadata!("MITASE-FEATURE-004"),
    fixed_metadata!("MITASE-VERIFICATION-001"),
    fixed_metadata!("MITASE-VERIFICATION-002"),
    graduated_metadata!("MITASE-PROOF-001"),
    graduated_metadata!("MITASE-PROOF-002"),
    graduated_metadata!("MITASE-PROOF-003"),
    fixed_metadata!("MITASE-PROOF-004"),
    graduated_metadata!("MITASE-PROOF-005"),
    strict_warning_metadata!("MITASE-TEST-001"),
    graduated_metadata!("MITASE-TEST-002"),
    fixed_metadata!("MITASE-TEST-003"),
    advisory_metadata!("MITASE-QUALITY-001"),
    advisory_metadata!("MITASE-QUALITY-002"),
    advisory_metadata!("MITASE-QUALITY-003"),
    graduated_metadata!("MITASE-QUALITY-004"),
    advisory_metadata!("MITASE-QUALITY-005"),
];

/// Canonical rule-to-phase classification for presentation clients.  This is
/// intentionally kept beside the validator so no caller needs to infer
/// semantics from a rule-id string.
pub fn phase_for_rule(rule: &str) -> ValidationPhase {
    if rule.starts_with("MITASE-CHANGE-")
        || rule == "MITASE-BASELINE-001"
        || rule == "MITASE-OPERATION-001"
        || rule.starts_with("MITASE-SCOPE-")
        || rule.starts_with("MITASE-INVENTORY-")
    {
        ValidationPhase::Scope
    } else if [
        "MITASE-BINDING-",
        "MITASE-TARGET-",
        "MITASE-CONTRACT-",
        "MITASE-FACET-",
        "MITASE-GENERATED-",
        "MITASE-VERIFICATION-",
        "MITASE-PROOF-",
        "MITASE-TEST-",
    ]
    .iter()
    .any(|prefix| rule.starts_with(prefix))
    {
        ValidationPhase::Targets
    } else if [
        "MITASE-ID-",
        "MITASE-ANCHOR-",
        "MITASE-AUTHORING-",
        "MITASE-PHILOSOPHY-",
        "MITASE-POLICY-",
        "MITASE-REQUIREMENT-",
        "MITASE-FEATURE-",
        "MITASE-DOC-",
        "MITASE-QUALITY-",
    ]
    .iter()
    .any(|prefix| rule.starts_with(prefix))
    {
        ValidationPhase::Graph
    } else if rule.starts_with("MITASE-CONFIG-") || rule.starts_with("MITASE-SCHEMA-") {
        ValidationPhase::Config
    } else {
        ValidationPhase::Graph
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Binary,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedRange {
    pub old_start: usize,
    pub old_end: usize,
    pub new_start: usize,
    pub new_end: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub status: ChangeStatus,
    pub old_path: Option<RepoPath>,
    pub new_path: Option<RepoPath>,
    pub hunks: Vec<ChangedRange>,
}

/// Return the complete working-tree diff against a plan basis revision,
/// including staged, unstaged, and untracked files. Result validation uses
/// this canonical representation so callers cannot omit a changed artifact
/// by reporting only a hand-picked file list.
pub fn changed_files_against_revision(root: &Path, revision: &str) -> Result<Vec<ChangedFile>> {
    let status_output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args(["diff", "--name-status", "-z", "-M", "--relative", revision])
        .output()?;
    if !status_output.status.success() {
        bail!("git diff --name-status {revision} failed");
    }
    let untracked_output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args(["ls-files", "--others", "--exclude-standard", "-z"])
        .output()?;
    if !untracked_output.status.success() {
        bail!("git ls-files --others failed");
    }
    let patch_output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args([
            "diff",
            "-M",
            "--relative",
            "--unified=0",
            "--no-color",
            revision,
        ])
        .output()?;
    if !patch_output.status.success() {
        bail!("git diff --unified=0 {revision} failed");
    }
    let mut files = parse_changed_files(
        &status_output.stdout,
        &untracked_output.stdout,
        &String::from_utf8(patch_output.stdout)?,
    )?;
    synthesize_untracked_ranges(root, &mut files)?;
    Ok(files)
}

fn parse_changed_files(status: &[u8], untracked: &[u8], patch: &str) -> Result<Vec<ChangedFile>> {
    let mut files = Vec::new();
    let mut entries = status
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty());
    while let Some(kind) = entries.next() {
        let kind = String::from_utf8(kind.to_vec())?;
        let (status, old_path, new_path) = match kind.chars().next().unwrap_or('M') {
            'A' => (
                ChangeStatus::Added,
                None,
                Some(String::from_utf8(
                    entries.next().context("missing added path")?.to_vec(),
                )?),
            ),
            'M' => {
                let path =
                    String::from_utf8(entries.next().context("missing modified path")?.to_vec())?;
                (ChangeStatus::Modified, Some(path.clone()), Some(path))
            }
            'D' => (
                ChangeStatus::Deleted,
                Some(String::from_utf8(
                    entries.next().context("missing deleted path")?.to_vec(),
                )?),
                None,
            ),
            'R' => (
                ChangeStatus::Renamed,
                Some(String::from_utf8(
                    entries.next().context("missing rename source")?.to_vec(),
                )?),
                Some(String::from_utf8(
                    entries.next().context("missing rename target")?.to_vec(),
                )?),
            ),
            _ => {
                let path = entries
                    .next()
                    .map(|value| String::from_utf8(value.to_vec()))
                    .transpose()?;
                (ChangeStatus::Modified, path.clone(), path)
            }
        };
        files.push(ChangedFile {
            status,
            old_path: old_path
                .map(RepoPath::new)
                .transpose()
                .map_err(anyhow::Error::msg)?,
            new_path: new_path
                .map(RepoPath::new)
                .transpose()
                .map_err(anyhow::Error::msg)?,
            hunks: Vec::new(),
        });
    }
    for path in untracked
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
    {
        files.push(ChangedFile {
            status: ChangeStatus::Untracked,
            old_path: None,
            new_path: Some(
                RepoPath::new(String::from_utf8(path.to_vec())?).map_err(anyhow::Error::msg)?,
            ),
            hunks: Vec::new(),
        });
    }
    let mut current: Option<usize> = None;
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            current = None;
            continue;
        }
        if let Some(path) = line.strip_prefix("+++ b/") {
            current = files.iter().position(|file| {
                file.new_path
                    .as_ref()
                    .is_some_and(|value| value.to_string_lossy() == path)
            });
            continue;
        }
        if line == "+++ /dev/null" {
            continue;
        }
        if let Some(path) = line.strip_prefix("--- a/") {
            current = files.iter().position(|file| {
                file.old_path
                    .as_ref()
                    .is_some_and(|value| value.to_string_lossy() == path)
            });
            continue;
        }
        if let Some((old_path, new_path)) = parse_binary_patch_paths(line) {
            if let Some(index) = files.iter().position(|file| {
                file.old_path
                    .as_ref()
                    .is_some_and(|value| value.to_string_lossy() == old_path)
                    || file
                        .new_path
                        .as_ref()
                        .is_some_and(|value| value.to_string_lossy() == new_path)
            }) {
                files[index].status = ChangeStatus::Binary;
            }
            current = None;
            continue;
        }
        if let Some(hunk) = line.strip_prefix("@@ ")
            && let Some(index) = current
        {
            files[index].hunks.push(parse_hunk_header(hunk)?);
        }
    }
    Ok(files)
}

fn synthesize_untracked_ranges(root: &Path, files: &mut [ChangedFile]) -> Result<()> {
    for file in files {
        if file.status != ChangeStatus::Untracked || !file.hunks.is_empty() {
            continue;
        }
        let Some(path) = file.new_path.as_ref() else {
            continue;
        };
        let contents = match fs::read(root.join(path.as_path())) {
            Ok(contents) => contents,
            Err(_) => continue,
        };
        if std::str::from_utf8(&contents).is_err() {
            continue;
        }
        let line_count = contents.iter().filter(|byte| **byte == b'\n').count()
            + usize::from(!contents.is_empty() && *contents.last().unwrap_or(&b'\n') != b'\n');
        file.hunks.push(ChangedRange {
            old_start: 0,
            old_end: 0,
            new_start: 1,
            new_end: line_count.max(1),
        });
    }
    Ok(())
}

fn parse_binary_patch_paths(line: &str) -> Option<(&str, &str)> {
    let paths = line.strip_prefix("Binary files ")?;
    let (old_path, remainder) = paths.split_once(" and ")?;
    let new_path = remainder.strip_suffix(" differ")?;
    let old_path = old_path.strip_prefix("a/").unwrap_or(old_path);
    let new_path = new_path.strip_prefix("b/").unwrap_or(new_path);
    Some((old_path, new_path))
}

fn parse_hunk_header(header: &str) -> Result<ChangedRange> {
    let range = header
        .split(" @@")
        .next()
        .context("malformed hunk header")?;
    let mut parts = range.split_whitespace();
    let old = parts.next().context("missing old hunk range")?;
    let new = parts.next().context("missing new hunk range")?;
    let (old_start, old_end) = parse_diff_span(old.trim_start_matches('-'))?;
    let (new_start, new_end) = parse_diff_span(new.trim_start_matches('+'))?;
    Ok(ChangedRange {
        old_start,
        old_end,
        new_start,
        new_end,
    })
}

fn parse_diff_span(span: &str) -> Result<(usize, usize)> {
    let (start, len) = span
        .split_once(',')
        .map_or((span, "1"), |(start, len)| (start, len));
    let start = start.parse::<usize>()?;
    let len = len.parse::<usize>()?;
    if len == 0 {
        return Ok((0, 0));
    }
    Ok((start, start + len - 1))
}

pub struct ValidationContext<'a> {
    pub config: &'a ProjectConfig,
    pub workspace: &'a SpecWorkspace,
    pub index: &'a SpecIndex,
    pub changed_files: Option<&'a [ChangedFile]>,
    pub reported_changed_files: Option<&'a [ChangedFile]>,
    pub revision: Option<&'a str>,
    pub change_base_revision: Option<&'a str>,
    pub baseline: Option<&'a BaselineResolution>,
}

pub trait ValidationRule {
    fn metadata(&self) -> &'static RuleMetadata;
    fn evaluate(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>);
}

/// Completeness of the profile-wide static assessment, including inventory
/// collection and bounded ownership expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InventoryCompleteness {
    Complete,
    Partial,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryProfileAssessment {
    pub profile: String,
    /// Overall evidence completeness for this profile; `scopes` below gives
    /// the narrower state of each configured collection.
    pub completeness: InventoryCompleteness,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub scopes: Vec<InventoryScopeAssessment>,
}

/// One profile's resolved repository snapshot and its immutable Proof facts.
/// The projection is built once and shared by validation and report consumers.
#[derive(Clone)]
pub struct ProfileEvaluation {
    pub profile: String,
    pub workspace: Option<Arc<SpecWorkspace>>,
    pub index: Option<Arc<SpecIndex>>,
    pub proof_assessment: Option<Arc<ProofAssessment>>,
    pub inventory: InventoryProfileAssessment,
}

/// Common evaluation of every configured inventory profile for one loaded
/// repository snapshot. The active profile is recorded for local UI selection
/// only; it does not limit the profile set.
#[derive(Clone)]
pub struct WorkspaceProfileEvaluation {
    pub active_profile: String,
    pub profiles: Vec<ProfileEvaluation>,
}

impl WorkspaceProfileEvaluation {
    /// Resolve every configured profile once, including its Proof assessment.
    pub fn build(workspace: &SpecWorkspace) -> Self {
        Self::build_with_active_index(workspace, None)
    }

    /// Build every profile while reusing an index a caller already resolved
    /// for the active profile in this repository snapshot.
    pub fn build_with_index(workspace: &SpecWorkspace, active_index: &SpecIndex) -> Self {
        Self::build_with_active_index(workspace, Some(active_index))
    }

    fn build_with_active_index(
        workspace: &SpecWorkspace,
        active_index: Option<&SpecIndex>,
    ) -> Self {
        let active_profile = workspace.config.inventory.active_profile.clone();
        let mut profile_ids = workspace
            .config
            .inventory
            .profiles
            .iter()
            .map(|profile| profile.id.clone())
            .collect::<Vec<_>>();
        profile_ids.sort();
        profile_ids.dedup();

        let profiles = profile_ids
            .into_iter()
            .map(|profile| {
                let projected = if profile == active_profile {
                    Ok(workspace.clone())
                } else {
                    workspace.for_inventory_profile(&profile)
                };
                match projected.and_then(|profile_workspace| {
                    let index = if profile == active_profile {
                        active_index
                            .cloned()
                            .map(Ok)
                            .unwrap_or_else(|| profile_workspace.index())
                    } else {
                        profile_workspace.index()
                    }?;
                    let proof_assessment = ProofAssessment::evaluate(&index);
                    let inventory =
                        inventory_profile_assessment(&profile, &index, &proof_assessment);
                    Ok((profile_workspace, index, proof_assessment, inventory))
                }) {
                    Ok((profile_workspace, index, proof_assessment, inventory)) => {
                        ProfileEvaluation {
                            profile,
                            workspace: Some(Arc::new(profile_workspace)),
                            index: Some(Arc::new(index)),
                            proof_assessment: Some(Arc::new(proof_assessment)),
                            inventory,
                        }
                    }
                    Err(error) => ProfileEvaluation {
                        profile: profile.clone(),
                        workspace: None,
                        index: None,
                        proof_assessment: None,
                        inventory: InventoryProfileAssessment {
                            profile,
                            completeness: InventoryCompleteness::Unavailable,
                            error: Some(error.to_string()),
                            scopes: Vec::new(),
                        },
                    },
                }
            })
            .collect();

        Self {
            active_profile,
            profiles,
        }
    }

    pub fn profile(&self, profile: &str) -> Option<&ProfileEvaluation> {
        self.profiles.iter().find(|entry| entry.profile == profile)
    }

    pub fn active(&self) -> Option<&ProfileEvaluation> {
        self.profile(&self.active_profile)
    }
}

/// One validation result over the configured profile set. Each profile is a
/// projection of the same authoring graph, with its own inventory and exact
/// resolution facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceValidationResult {
    pub diagnostics: Vec<Diagnostic>,
    pub profiles: Vec<InventoryProfileAssessment>,
}

impl WorkspaceValidationResult {
    pub fn is_valid(&self) -> bool {
        !self
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }

    pub fn is_partial(&self) -> bool {
        self.profiles
            .iter()
            .any(|profile| profile.completeness != InventoryCompleteness::Complete)
    }
}

pub fn validate(ctx: &ValidationContext<'_>) -> WorkspaceValidationResult {
    let evaluation =
        WorkspaceProfileEvaluation::build_with_active_index(ctx.workspace, Some(ctx.index));
    validate_with_profiles(ctx, &evaluation)
}

/// Apply validation rules to an already-built profile evaluation. Report
/// surfaces use the same object so Proof and inventory facts are not
/// independently reconstructed.
pub fn validate_with_profiles(
    ctx: &ValidationContext<'_>,
    evaluation: &WorkspaceProfileEvaluation,
) -> WorkspaceValidationResult {
    let multiple_profiles = evaluation.profiles.len() > 1;
    let mut profile_assessments = Vec::new();
    let mut diagnostics_by_key = BTreeMap::<String, (Diagnostic, Vec<String>)>::new();
    for profile in &evaluation.profiles {
        let Some((workspace, index, proof_assessment)) = profile
            .workspace
            .as_deref()
            .zip(profile.index.as_deref())
            .zip(profile.proof_assessment.as_deref())
            .map(|((workspace, index), proof)| (workspace, index, proof))
        else {
            let diagnostic = Diagnostic::error(
                "MITASE-INVENTORY-001",
                format!(
                    "could not evaluate inventory profile {}: {}",
                    profile.profile,
                    profile
                        .inventory
                        .error
                        .as_deref()
                        .unwrap_or("profile evaluation unavailable")
                ),
                "mitase.yaml",
            );
            append_profile_diagnostics(
                &mut diagnostics_by_key,
                &profile.profile,
                vec![diagnostic],
                multiple_profiles,
            );
            profile_assessments.push(profile.inventory.clone());
            continue;
        };

        // Inventory profiles change their resolved providers, while the
        // caller's validation policy remains global to this evaluation.
        // Preserve the profile's effective workspace config and overlay the
        // caller's preset/rule policy so CLI severity overrides are identical
        // for active and non-active profiles.
        let mut profile_config = workspace.config.clone();
        profile_config.validation = ctx.config.validation.clone();
        let profile_context = ValidationContext {
            config: &profile_config,
            workspace,
            index,
            changed_files: ctx.changed_files,
            reported_changed_files: ctx.reported_changed_files,
            revision: ctx.revision,
            change_base_revision: ctx.change_base_revision,
            baseline: ctx.baseline,
        };
        let validation = validate_profile(&profile_context, proof_assessment);
        profile_assessments.push(profile.inventory.clone());
        append_profile_diagnostics(
            &mut diagnostics_by_key,
            &profile.profile,
            validation.diagnostics,
            multiple_profiles,
        );
    }

    let mut diagnostics = diagnostics_by_key
        .into_values()
        .map(|(mut diagnostic, mut profiles)| {
            profiles.sort();
            profiles.dedup();
            if multiple_profiles {
                diagnostic
                    .evidence
                    .retain(|evidence| evidence.kind != "inventory-profile");
                diagnostic
                    .evidence
                    .extend(profiles.iter().map(|profile| Evidence {
                        kind: "inventory-profile".into(),
                        value: profile.clone(),
                    }));
                diagnostic.message = format!(
                    "{} [inventory profiles: {}]",
                    diagnostic.message,
                    profiles.join(", ")
                );
            }
            diagnostic
        })
        .collect::<Vec<_>>();
    diagnostics.sort_by(|a, b| {
        (&a.rule_id, &a.primary.path, &a.message).cmp(&(&b.rule_id, &b.primary.path, &b.message))
    });
    WorkspaceValidationResult {
        diagnostics,
        profiles: profile_assessments,
    }
}

pub(crate) fn inventory_profile_assessment(
    profile: &str,
    index: &SpecIndex,
    proof_assessment: &ProofAssessment,
) -> InventoryProfileAssessment {
    let has_unknown_applicability = proof_assessment.native_tests.iter().any(|test| {
        test.native_test.is_some() && test.applicability == InventoryTestApplicability::Unknown
    });
    let completeness = if index.inventory_error.is_some() {
        InventoryCompleteness::Unavailable
    } else if index.assessment_is_partial() || has_unknown_applicability {
        InventoryCompleteness::Partial
    } else {
        InventoryCompleteness::Complete
    };
    InventoryProfileAssessment {
        profile: profile.to_owned(),
        completeness,
        error: index.inventory_error.clone(),
        scopes: index.inventory_scopes.clone(),
    }
}

fn append_profile_diagnostics(
    grouped: &mut BTreeMap<String, (Diagnostic, Vec<String>)>,
    profile: &str,
    diagnostics: Vec<Diagnostic>,
    multiple_profiles: bool,
) {
    for mut diagnostic in diagnostics {
        if multiple_profiles {
            diagnostic.evidence.push(Evidence {
                kind: "inventory-profile".into(),
                value: profile.to_owned(),
            });
        }
        let key = diagnostic_key(&diagnostic);
        let entry = grouped.entry(key).or_insert((diagnostic, Vec::new()));
        entry.1.push(profile.to_owned());
    }
}

fn diagnostic_key(diagnostic: &Diagnostic) -> String {
    let mut diagnostic = diagnostic.clone();
    diagnostic
        .evidence
        .retain(|evidence| evidence.kind != "inventory-profile");
    serde_json::to_string(&diagnostic).expect("diagnostic serialization is infallible")
}

fn validate_profile(
    ctx: &ValidationContext<'_>,
    proof_assessment: &ProofAssessment,
) -> ValidationResult {
    let mut diagnostics = Vec::new();
    let start = diagnostics.len();
    validate_config(ctx, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Config);
    let start = diagnostics.len();
    validate_authoring_limits(ctx, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Graph);
    let start = diagnostics.len();
    validate_document_shapes(ctx, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Graph);
    let start = diagnostics.len();
    validate_graph(ctx, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Graph);
    let start = diagnostics.len();
    validate_ownership_conflicts(ctx.index, &ctx.workspace.root, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Graph);
    let start = diagnostics.len();
    quality::validate_quality(ctx.workspace, ctx.index, proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Graph);
    let start = diagnostics.len();
    validate_targets(ctx, proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Targets);
    let start = diagnostics.len();
    validate_unclaimed_native_tests(proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Targets);
    let start = diagnostics.len();
    validate_native_test_audit(ctx, proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Targets);
    let start = diagnostics.len();
    validate_unknown_native_test_applicability(proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Targets);
    let start = diagnostics.len();
    validate_changes(ctx, proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Scope);
    let start = diagnostics.len();
    validate_scope_completeness(ctx, proof_assessment, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Scope);
    let start = diagnostics.len();
    validate_inventory_completeness(ctx, &mut diagnostics);
    set_phase(&mut diagnostics[start..], ValidationPhase::Scope);
    resolve_diagnostic_severities(ctx, &mut diagnostics);
    diagnostics.sort_by(|a, b| {
        (&a.rule_id, &a.primary.path, &a.message).cmp(&(&b.rule_id, &b.primary.path, &b.message))
    });
    ValidationResult { diagnostics }
}

fn set_phase(diagnostics: &mut [Diagnostic], phase: ValidationPhase) {
    for diagnostic in diagnostics {
        diagnostic.phase = phase;
    }
}

fn validate_ownership_conflicts(index: &SpecIndex, root: &Path, out: &mut Vec<Diagnostic>) {
    for conflict in &index.ownership_conflicts {
        let path = index
            .artifact_units
            .iter()
            .find(|unit| unit.identity == conflict.identity)
            .and_then(|unit| workspace_relative_display(&root.join(unit.path.as_path()), root))
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "workspace".into());
        let owners = conflict
            .feature_ids
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let mut diagnostic = Diagnostic::error(
            "MITASE-FEATURE-004",
            format!(
                "artifact {} has canonical ownership from multiple Features: {owners}",
                conflict.identity
            ),
            path,
        );
        if let Some(owner) = conflict.owners.first() {
            diagnostic.set_subject_anchor(&owner.binding);
        }
        diagnostic.evidence = conflict
            .feature_ids
            .iter()
            .map(|feature| Evidence {
                kind: "feature-owner".into(),
                value: feature.to_string(),
            })
            .collect();
        out.push(diagnostic);
    }
}

fn validate_unclaimed_native_tests(assessment: &ProofAssessment, out: &mut Vec<Diagnostic>) {
    for test in assessment
        .native_tests
        .iter()
        .filter(|test| test.status == NativeTestOwnershipStatus::Unclaimed && test.audit.is_none())
    {
        let Some(source) = test.sources.first() else {
            continue;
        };
        let name = test
            .native_test
            .as_ref()
            .map(|identity| identity.name.as_str())
            .unwrap_or("<unknown>");
        let mut diagnostic = Diagnostic::info(
            "MITASE-TEST-001",
            format!("discovered native test {name:?} has no current Proof owner"),
            source.path.to_string_lossy(),
        )
        .with_label("unclaimed native test")
        .with_help(
            "review whether this test should own an existing independent Proof or is redundant; this finding does not require a Requirement per test",
        );
        diagnostic.primary.line = u32::try_from(source.span.line_start).ok();
        diagnostic.primary.end_line = u32::try_from(source.span.line_end).ok();
        diagnostic.subject = Some(DiagnosticSubject {
            kind: "native-test-identity".into(),
            value: test.identity.clone(),
        });
        diagnostic.evidence.push(Evidence {
            kind: "native-test-identity".into(),
            value: test.identity.clone(),
        });
        if let Some(native_test) = &test.native_test {
            diagnostic.evidence.push(Evidence {
                kind: "native-test-provider".into(),
                value: native_test.provider.clone(),
            });
        }
        out.push(diagnostic);
    }
}

fn validate_native_test_audit(
    ctx: &ValidationContext<'_>,
    assessment: &ProofAssessment,
    out: &mut Vec<Diagnostic>,
) {
    let Some(path) = ctx.config.validation.native_test_audit.as_ref() else {
        return;
    };
    for issue in &assessment.native_test_audit_issues {
        let mut diagnostic = Diagnostic::error(
            "MITASE-TEST-003",
            issue.message.clone(),
            path.to_string_lossy(),
        )
        .with_label("invalid native test audit entry");
        if let Some(group) = &issue.group {
            diagnostic.evidence.push(Evidence {
                kind: "native-test-audit-group".into(),
                value: group.clone(),
            });
        }
        if let Some(identity) = &issue.identity {
            diagnostic.subject = Some(DiagnosticSubject {
                kind: "native-test-identity".into(),
                value: identity.clone(),
            });
            diagnostic.evidence.push(Evidence {
                kind: "native-test-identity".into(),
                value: identity.clone(),
            });
        }
        out.push(diagnostic);
    }
}

fn validate_unknown_native_test_applicability(
    assessment: &ProofAssessment,
    out: &mut Vec<Diagnostic>,
) {
    for test in assessment.native_tests.iter().filter(|test| {
        test.native_test.is_some()
            && !test.has_declared_owner
            && test.applicability == InventoryTestApplicability::Unknown
    }) {
        let Some(source) = test.sources.first() else {
            continue;
        };
        let name = test
            .native_test
            .as_ref()
            .map(|identity| identity.name.as_str())
            .unwrap_or("<unknown>");
        let mut diagnostic = Diagnostic::warning(
            "MITASE-TEST-002",
            format!("native test {name:?} has unresolved applicability"),
            source.path.to_string_lossy(),
        )
        .with_label("test applicability unknown")
        .with_help(
            "use the native runner's collection result to establish whether this exact test is active or inactive; collection completeness is assessed separately",
        );
        diagnostic.primary.line = u32::try_from(source.span.line_start).ok();
        diagnostic.primary.end_line = u32::try_from(source.span.line_end).ok();
        diagnostic.subject = Some(DiagnosticSubject {
            kind: "native-test-identity".into(),
            value: test.identity.clone(),
        });
        diagnostic.evidence.push(Evidence {
            kind: "native-test-identity".into(),
            value: test.identity.clone(),
        });
        if let Some(native_test) = &test.native_test {
            diagnostic.evidence.push(Evidence {
                kind: "native-test-provider".into(),
                value: native_test.provider.clone(),
            });
        }
        out.push(diagnostic);
    }
}

fn validate_scope_completeness(
    ctx: &ValidationContext<'_>,
    proof_assessment: &ProofAssessment,
    out: &mut Vec<Diagnostic>,
) {
    for scope in &ctx.index.ownership_scope_limits {
        let path = ctx
            .index
            .item_paths
            .get(&scope.binding.item)
            .and_then(|path| workspace_relative_display(path, &ctx.workspace.root))
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "workspace".into());
        let mut diagnostic = Diagnostic::warning(
            "MITASE-SCOPE-002",
            format!(
                "ownership scope {} could not be fully resolved: {} active units exceed the configured limit {}",
                scope.scope_id, scope.matched_units, scope.limit
            ),
            path,
        );
        diagnostic.set_subject_anchor(&scope.binding);
        diagnostic.evidence.extend([
            Evidence {
                kind: "matched-units".into(),
                value: scope.matched_units.to_string(),
            },
            Evidence {
                kind: "configured-limit".into(),
                value: scope.limit.to_string(),
            },
        ]);
        out.push(diagnostic);
    }

    let has_active_production_code = ctx.index.artifact_units.iter().any(|unit| {
        matches!(unit.reachability, ArtifactReachability::Active)
            && matches!(
                unit.exposure,
                ArtifactExposure::Public | ArtifactExposure::Workspace | ArtifactExposure::Private
            )
            && matches!(
                unit.kind,
                ArtifactUnitKind::Symbol
                    | ArtifactUnitKind::Operation
                    | ArtifactUnitKind::SchemaNode
            )
    });
    if ctx.index.inventory_error.is_none()
        && proof_assessment.obligations.is_empty()
        && has_active_production_code
    {
        push(
            out,
            "MITASE-SCOPE-001",
            "active production code exists but no applicable current Criterion is declared",
            "workspace",
            None,
        );
    }
}

fn validate_inventory_completeness(ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
    // A malformed or stale supplied snapshot already has the fixed
    // MITASE-INVENTORY-001 failure. Avoid repeating it as a scope-state
    // finding; this rule covers valid snapshots whose admitted scopes are
    // absent, selected, partial, or otherwise unknown.
    if ctx.index.inventory_error.is_some() {
        return;
    }
    for scope in &ctx.index.inventory_scopes {
        if scope.status == InventoryScopeStatus::Complete {
            continue;
        }
        let status = match scope.status {
            InventoryScopeStatus::Complete => unreachable!(),
            InventoryScopeStatus::SelectedOnly => "selected-only",
            InventoryScopeStatus::Partial => "partial",
            InventoryScopeStatus::Missing => "missing",
            InventoryScopeStatus::Unknown => "unknown",
        };
        let path = scope.scope.to_string_lossy().into_owned();
        let root = scope
            .root
            .as_ref()
            .map(|root| root.to_string_lossy().into_owned())
            .unwrap_or_else(|| "workspace".into());
        let mut diagnostic = Diagnostic::warning(
            "MITASE-INVENTORY-002",
            format!(
                "{} inventory for {} under {} is {status}; the configured test scope is not fully assessed",
                scope.provider, path, root
            ),
            path.clone(),
        );
        diagnostic.evidence.extend([
            Evidence {
                kind: "inventory-provider".into(),
                value: scope.provider.clone(),
            },
            Evidence {
                kind: "inventory-scope".into(),
                value: path,
            },
            Evidence {
                kind: "inventory-root".into(),
                value: root,
            },
            Evidence {
                kind: "inventory-status".into(),
                value: status.into(),
            },
        ]);
        out.push(diagnostic);
    }
}

fn validate_config(ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
    if !ctx
        .config
        .inventory
        .profiles
        .iter()
        .any(|profile| profile.id == ctx.config.inventory.active_profile)
    {
        push(
            out,
            "MITASE-SCHEMA-002",
            format!(
                "active inventory profile {} is not defined",
                ctx.config.inventory.active_profile
            ),
            "mitase.yaml",
            None,
        );
    }
    for (rule, severity) in &ctx.config.validation.rules {
        let Some(metadata) = rule_metadata(rule) else {
            push(
                out,
                "MITASE-CONFIG-RULE-001",
                format!("validation.rules references unknown diagnostic {rule}"),
                "mitase.yaml",
                None,
            );
            continue;
        };
        let forbidden = match metadata.override_policy {
            OverridePolicy::FixedError => *severity != ValidationSeverity::Error,
            OverridePolicy::Advisory => *severity == ValidationSeverity::Error,
            OverridePolicy::Suppressible => false,
        };
        if forbidden {
            push(
                out,
                "MITASE-CONFIG-RULE-002",
                format!("validation.rules cannot set {rule} to {severity:?}"),
                "mitase.yaml",
                None,
            );
        }
    }
}

fn resolve_diagnostic_severities(ctx: &ValidationContext<'_>, diagnostics: &mut [Diagnostic]) {
    for diagnostic in diagnostics {
        if let Some(metadata) = rule_metadata(&diagnostic.rule_id) {
            let preset_severity = match ctx.config.validation.preset {
                ValidationPreset::Standard => metadata.standard_severity,
                ValidationPreset::Strict => metadata.strict_severity,
            };
            if let Some(severity) = preset_severity {
                diagnostic.severity = severity;
            }
        }
        if let Some(severity) = ctx
            .config
            .validation
            .rules
            .get(&diagnostic.rule_id)
            .copied()
        {
            let allowed = rule_metadata(&diagnostic.rule_id).is_some_and(|metadata| match metadata
                .override_policy
            {
                OverridePolicy::FixedError => severity == ValidationSeverity::Error,
                OverridePolicy::Advisory => severity != ValidationSeverity::Error,
                OverridePolicy::Suppressible => true,
            });
            if allowed {
                diagnostic.severity = match severity {
                    ValidationSeverity::Error => Severity::Error,
                    ValidationSeverity::Warning => Severity::Warning,
                    ValidationSeverity::Info => Severity::Info,
                };
            }
        }
    }
}

fn rule_metadata(rule_id: &str) -> Option<&'static RuleMetadata> {
    RULES.iter().find(|metadata| metadata.id == rule_id)
}

fn requires_change_ownership(
    unit: &mitase_inventory::ArtifactUnit,
    owners: &[mitase_workspace::OwnershipRef],
) -> bool {
    // Support artifacts describe repository machinery rather than product
    // behavior, and inactive units do not participate in the selected
    // workspace snapshot. Neither should acquire an ownership obligation just
    // because its file changed. Declared file units likewise belong to the
    // repository's support boundary.
    owners.is_empty()
        && unit.exposure != ArtifactExposure::Support
        && unit.reachability != ArtifactReachability::Inactive
        && !(unit.adapter == "declared"
            && matches!(unit.kind, mitase_inventory::ArtifactUnitKind::File))
}

fn target_applies_to_profile(
    index: &mitase_workspace::SpecIndex,
    target: &mitase_spec_model::ArtifactTarget,
) -> bool {
    let criteria = target
        .claims
        .iter()
        .filter_map(|claim| match claim {
            TargetClaim::Satisfies { criterion } => Some(criterion),
            TargetClaim::Verifies { proof } => Some(&proof.criterion),
            _ => None,
        })
        .collect::<Vec<_>>();
    criteria.is_empty()
        || criteria
            .into_iter()
            .any(|criterion| index.criterion_applies_to_profile(criterion))
}

fn validate_changes(
    ctx: &ValidationContext<'_>,
    proof_assessment: &ProofAssessment,
    out: &mut Vec<Diagnostic>,
) {
    let Some(files) = ctx.changed_files else {
        return;
    };
    let fallback_baseline = if ctx.baseline.is_none() {
        ctx.change_base_revision
            .or(ctx.revision)
            .map(|revision| load_workspace_at_revision(&ctx.workspace.root, revision))
    } else {
        None
    };
    let baseline_resolution = ctx.baseline.or_else(|| {
        fallback_baseline
            .as_ref()
            .and_then(|result| result.as_ref().ok())
    });
    if let Some(Err(error)) = &fallback_baseline {
        push(
            out,
            "MITASE-BASELINE-001",
            format!("could not read selected change baseline: {error:#}"),
            "mitase.yaml",
            None,
        );
    }
    let baseline = match baseline_resolution {
        Some(BaselineResolution::Available(baseline)) => baseline
            .profiles
            .get(&ctx.workspace.config.inventory.active_profile),
        Some(BaselineResolution::Legacy) => {
            let revision = ctx
                .change_base_revision
                .or(ctx.revision)
                .unwrap_or("selected base");
            push(
                out,
                "MITASE-BASELINE-001",
                format!(
                    "change baseline {revision} uses an unsupported pre-v1 Mitase configuration"
                ),
                "mitase.yaml",
                None,
            );
            None
        }
        None => None,
    };
    let changed_spec_documents = files
        .iter()
        .flat_map(|file| file.old_path.iter().chain(file.new_path.iter()))
        .filter(|path| ctx.workspace.path_is_spec(path.as_path()))
        .cloned()
        .collect::<BTreeSet<_>>();
    for file in files {
        let Some(path) = file.new_path.as_ref().or(file.old_path.as_ref()) else {
            continue;
        };
        let rendered = path.to_string_lossy();
        if ctx.workspace.path_is_spec(path.as_path()) {
            continue;
        }
        if ctx.workspace.path_is_excluded(path.as_path()) {
            continue;
        }
        if !ctx.workspace.path_is_artifact(path.as_path()) {
            if ctx.config.validation.changed.require_owned_changes {
                push(
                    out,
                    "MITASE-CHANGE-001",
                    format!("changed file is outside the active inventory: {rendered}"),
                    rendered.to_string(),
                    None,
                );
            }
            continue;
        }
        let current_units = ctx
            .index
            .artifact_units
            .iter()
            .filter(|unit| unit.path.to_string_lossy() == rendered)
            .filter(|unit| {
                file.hunks.is_empty()
                    || file.hunks.iter().any(|hunk| {
                        changed_side_overlaps(
                            hunk.new_start,
                            hunk.new_end,
                            (unit.span.line_start, unit.span.line_end),
                        ) || changed_side_overlaps(
                            hunk.old_start,
                            hunk.old_end,
                            (unit.span.line_start, unit.span.line_end),
                        ) || (matches!(unit.kind, ArtifactUnitKind::File)
                            && hunk.new_start == 0
                            && hunk.new_end == 0)
                    })
            })
            .cloned()
            .collect::<Vec<_>>();
        let baseline_units = baseline
            .as_ref()
            .map(|baseline| {
                baseline
                    .index
                    .artifact_units
                    .iter()
                    .filter(|unit| unit.path.to_string_lossy() == rendered)
                    .filter(|unit| {
                        file.hunks.is_empty()
                            || file.hunks.iter().any(|hunk| {
                                changed_side_overlaps(
                                    hunk.old_start,
                                    hunk.old_end,
                                    (unit.span.line_start, unit.span.line_end),
                                )
                            })
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut units = current_units
            .into_iter()
            .map(|unit| (unit, false))
            .chain(baseline_units.into_iter().map(|unit| (unit, true)))
            .collect::<Vec<_>>();
        let semantic_units = units
            .iter()
            .filter(|(unit, _)| !matches!(unit.kind, mitase_inventory::ArtifactUnitKind::File))
            .cloned()
            .collect::<Vec<_>>();
        if !semantic_units.is_empty() {
            units = semantic_units;
        } else if file
            .hunks
            .iter()
            .any(|hunk| hunk.new_end > hunk.new_start || hunk.old_end > hunk.old_start)
            && units
                .iter()
                .any(|(unit, _)| semantic_change_adapter(&unit.adapter))
        {
            // A source-file unit is only a file-level inventory fact. It must
            // never stand in for a changed symbol when a language provider is
            // enabled. Keeping it here would let a broad file owner hide a
            // hunk that has no exact semantic identity in the current or
            // baseline inventory.
            units.clear();
        }
        if units.is_empty()
            && matches!(file.status, ChangeStatus::Deleted)
            && let Some(old_path) = file.old_path.clone()
        {
            let end = file
                .hunks
                .iter()
                .map(|hunk| hunk.old_end)
                .max()
                .unwrap_or(1);
            units.push((
                mitase_inventory::ArtifactUnit {
                    adapter: "declared".into(),
                    identity: format!("declared:{}", old_path.to_string_lossy()),
                    path: old_path,
                    kind: mitase_inventory::ArtifactUnitKind::File,
                    exposure: mitase_inventory::ArtifactExposure::Workspace,
                    reachability: mitase_inventory::ArtifactReachability::Active,
                    span: mitase_inventory::SourceSpan {
                        byte_start: 0,
                        byte_end: 0,
                        line_start: 1,
                        line_end: end.max(1),
                    },
                    digest: "deleted".into(),
                    structural_digest: "deleted".into(),
                    native_test: None,
                    native_test_applicability: None,
                },
                // A deleted file may not be present in a reconstructed
                // baseline inventory when another provider fails. It still
                // belongs to the baseline ownership graph.
                baseline.is_some(),
            ));
        }
        if units.is_empty() {
            if ctx.config.validation.changed.require_owned_changes {
                push(
                    out,
                    "MITASE-CHANGE-001",
                    format!("changed hunk has no active semantic artifact identity: {rendered}"),
                    rendered.to_string(),
                    None,
                );
            }
            continue;
        }
        for (unit, from_baseline) in units {
            let index = from_baseline
                .then(|| baseline.as_ref().map(|baseline| &baseline.index))
                .flatten()
                .unwrap_or(ctx.index);
            let mut owned = index
                .artifact_owners
                .get(&unit.identity)
                .cloned()
                .unwrap_or_else(|| {
                    index
                        .bindings
                        .iter()
                        .flat_map(|(binding_anchor, binding)| {
                            binding.owns.iter().filter_map(|scope| {
                                let matches = scope.adapter == unit.adapter
                                    && scope.path == unit.path
                                    && match &scope.selector {
                                        OwnershipSelector::File => true,
                                        OwnershipSelector::Module { name } => name == "*",
                                        OwnershipSelector::PathPrefix { .. } => false,
                                    };
                                matches.then(|| mitase_workspace::OwnershipRef {
                                    binding: binding_anchor.clone(),
                                    scope_id: scope.id.clone(),
                                    target_id: None,
                                })
                            })
                        })
                        .collect::<Vec<_>>()
                });
            if owned.is_empty() && from_baseline {
                // Ownership changes are part of the current specification boundary. A
                // changed artifact that was unowned in the baseline must be checked against
                // the current exact owner before it is rejected; otherwise a code change and
                // its first explicit ownership binding can never land atomically.
                owned = ctx
                    .index
                    .artifact_owners
                    .get(&unit.identity)
                    .cloned()
                    .unwrap_or_default();
            }
            let owners = Some(owned.as_slice());
            // Cargo build scripts are compiler-owned entrypoints. Their semantic inventory
            // includes historical helper symbols so branch diffs can be compared across
            // versions, but they are governed as one declared build artifact rather than as
            // user-facing specification targets.
            if unit.path.as_path() == Path::new("build.rs") {
                continue;
            }
            let still_present = ctx
                .index
                .artifact_units
                .iter()
                .any(|current| current.identity == unit.identity);
            if from_baseline && owned.is_empty() && !still_present {
                // Removing an unowned semantic artifact cannot introduce an
                // unowned implementation. This permits retiring orphaned
                // transitional code while preserving ownership checks for
                // deleted artifacts that are still part of the specification.
                continue;
            }
            if ctx.config.validation.changed.require_owned_changes
                && !is_audited_native_test(proof_assessment, &unit)
                && owners.is_some_and(|owners| requires_change_ownership(&unit, owners))
            {
                push(
                    out,
                    "MITASE-CHANGE-001",
                    format!(
                        "changed semantic artifact has no ownership binding: {}",
                        unit.identity
                    ),
                    rendered.to_string(),
                    None,
                );
                continue;
            }
            for owner in owners.into_iter().flatten() {
                if let Some(binding) = ctx.index.bindings.get(&owner.binding)
                    && binding.role == BindingRole::Implementation
                    && !binding.targets.iter().any(|target| {
                        target.claims.iter().any(|claim| match claim {
                            mitase_spec_model::TargetClaim::Satisfies { .. } => true,
                            mitase_spec_model::TargetClaim::Exposes { target } => {
                                ctx.index.target(target).is_some_and(|exposed| {
                                    exposed.claims.iter().any(|claim| {
                                        matches!(
                                            claim,
                                            mitase_spec_model::TargetClaim::Satisfies { .. }
                                        )
                                    })
                                })
                            }
                            _ => false,
                        })
                    })
                {
                    push(
                        out,
                        "MITASE-CHANGE-002",
                        "changed implementation has no Criterion",
                        rendered.to_string(),
                        Some(owner.binding.clone()),
                    );
                }
            }
        }
    }
    validate_changed_spec_impact(ctx, &changed_spec_documents, files, baseline, out);
}

fn is_audited_native_test(assessment: &ProofAssessment, unit: &ArtifactUnit) -> bool {
    if unit.exposure != ArtifactExposure::Test {
        return false;
    }
    if unit.native_test.is_some() {
        return assessment
            .native_tests
            .iter()
            .any(|test| test.identity == unit.identity && test.audit.is_some());
    }
    let matching = assessment
        .native_tests
        .iter()
        .filter(|test| {
            test.native_test.is_some()
                && test
                    .sources
                    .iter()
                    .any(|source| source.path == unit.path && source.span == unit.span)
        })
        .collect::<Vec<_>>();
    matches!(matching.as_slice(), [test] if test.audit.is_some())
}

fn semantic_change_adapter(adapter: &str) -> bool {
    matches!(
        adapter,
        "rust" | "javascript" | "typescript" | "python" | "go" | "shell"
    )
}

fn validate_changed_spec_impact(
    ctx: &ValidationContext<'_>,
    changed_spec_documents: &BTreeSet<RepoPath>,
    changed_files: &[ChangedFile],
    baseline: Option<&BaselineProfile>,
    out: &mut Vec<Diagnostic>,
) {
    if changed_spec_documents.is_empty() {
        return;
    }

    for anchor in changed_anchors_for_documents(
        changed_spec_documents,
        ctx.workspace,
        ctx.index,
        baseline.as_ref().map(|baseline| &baseline.workspace),
        baseline.as_ref().map(|baseline| &baseline.index),
        LocalAnchorKind::Criterion,
    ) {
        if !anchor_changed(
            &anchor,
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
        ) {
            continue;
        }
        let criterion_removed = baseline
            .as_ref()
            .and_then(|baseline| baseline.index.anchor(&anchor))
            .is_some()
            && ctx.index.anchor(&anchor).is_none();
        let implementation_changed = binding_set_for_criterion(
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
            &anchor,
            true,
        )
        .iter()
        .any(|binding| {
            binding_targets_changed_across_indexes(
                baseline.as_ref().map(|baseline| &baseline.index),
                baseline.as_ref().map(|baseline| &baseline.workspace),
                ctx.index,
                ctx.workspace,
                binding,
                changed_files,
            )
        });
        let verification_changed = binding_set_for_criterion(
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
            &anchor,
            false,
        )
        .iter()
        .any(|binding| {
            binding_targets_changed_across_indexes(
                baseline.as_ref().map(|baseline| &baseline.index),
                baseline.as_ref().map(|baseline| &baseline.workspace),
                ctx.index,
                ctx.workspace,
                binding,
                changed_files,
            )
        });
        let retired_binding_changed = criterion_removed
            && binding_set_for_criterion(
                baseline.as_ref().map(|baseline| &baseline.index),
                ctx.index,
                &anchor,
                true,
            )
            .iter()
            .any(|binding| {
                anchor_changed(
                    binding,
                    baseline.as_ref().map(|baseline| &baseline.index),
                    ctx.index,
                ) && changed_spec_documents.iter().any(|document| {
                    document.to_string_lossy()
                        == changed_anchor_path(
                            binding,
                            baseline.as_ref().map(|baseline| &baseline.workspace),
                            baseline.as_ref().map(|baseline| &baseline.index),
                            ctx.workspace,
                            ctx.index,
                        )
                })
            });
        if !(implementation_changed || verification_changed || retired_binding_changed) {
            push(
                out,
                "MITASE-CHANGE-003",
                format!(
                    "changed criterion has no impacted implementation or verification update: {anchor}"
                ),
                changed_anchor_path(
                    &anchor,
                    baseline.as_ref().map(|baseline| &baseline.workspace),
                    baseline.as_ref().map(|baseline| &baseline.index),
                    ctx.workspace,
                    ctx.index,
                ),
                Some(anchor.clone()),
            );
        }
    }

    for anchor in changed_anchors_for_documents(
        changed_spec_documents,
        ctx.workspace,
        ctx.index,
        baseline.as_ref().map(|baseline| &baseline.workspace),
        baseline.as_ref().map(|baseline| &baseline.index),
        LocalAnchorKind::Contract,
    ) {
        if !anchor_changed(
            &anchor,
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
        ) {
            continue;
        }
        let participants = participant_bindings_for_contract(
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
            &anchor,
        );
        if participants.is_empty()
            || participants.iter().any(|binding| {
                !binding_targets_changed_across_indexes(
                    baseline.as_ref().map(|baseline| &baseline.index),
                    baseline.as_ref().map(|baseline| &baseline.workspace),
                    ctx.index,
                    ctx.workspace,
                    binding,
                    changed_files,
                )
            })
        {
            push(
                out,
                "MITASE-CHANGE-004",
                format!("changed contract has no full participant artifact update: {anchor}"),
                changed_anchor_path(
                    &anchor,
                    baseline.as_ref().map(|baseline| &baseline.workspace),
                    baseline.as_ref().map(|baseline| &baseline.index),
                    ctx.workspace,
                    ctx.index,
                ),
                Some(anchor.clone()),
            );
        }
    }

    for anchor in changed_anchors_for_documents(
        changed_spec_documents,
        ctx.workspace,
        ctx.index,
        baseline.as_ref().map(|baseline| &baseline.workspace),
        baseline.as_ref().map(|baseline| &baseline.index),
        LocalAnchorKind::Binding,
    ) {
        if !anchor_changed(
            &anchor,
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
        ) {
            continue;
        }
        if !binding_targets_changed_across_indexes(
            baseline.as_ref().map(|baseline| &baseline.index),
            baseline.as_ref().map(|baseline| &baseline.workspace),
            ctx.index,
            ctx.workspace,
            &anchor,
            changed_files,
        ) && !binding_definition_changed(
            baseline.as_ref().map(|baseline| &baseline.index),
            ctx.index,
            &anchor,
        ) {
            push(
                out,
                "MITASE-CHANGE-005",
                format!("changed binding has no impacted target update: {anchor}"),
                changed_anchor_path(
                    &anchor,
                    baseline.as_ref().map(|baseline| &baseline.workspace),
                    baseline.as_ref().map(|baseline| &baseline.index),
                    ctx.workspace,
                    ctx.index,
                ),
                Some(anchor.clone()),
            );
        }
    }
}

fn binding_definition_changed(
    baseline: Option<&SpecIndex>,
    current: &SpecIndex,
    binding: &SpecAnchor,
) -> bool {
    baseline.and_then(|index| index.bindings.get(binding)) != current.bindings.get(binding)
}

fn binding_targets_changed_across_indexes(
    baseline: Option<&SpecIndex>,
    baseline_workspace: Option<&SpecWorkspace>,
    current: &SpecIndex,
    current_workspace: &SpecWorkspace,
    binding: &SpecAnchor,
    changed_files: &[ChangedFile],
) -> bool {
    binding_targets_for_index(baseline, binding)
        .into_iter()
        .chain(binding_targets_for_index(Some(current), binding))
        .any(|reference| {
            target_changed_by_files(
                baseline_workspace,
                baseline,
                current_workspace,
                current,
                &reference,
                changed_files,
            )
        })
}

pub enum BaselineResolution {
    Available(Box<BaselineWorkspace>),
    Legacy,
}

pub struct BaselineWorkspace {
    _tempdir: TempDir,
    profiles: BTreeMap<String, BaselineProfile>,
}

pub struct BaselineProfile {
    pub workspace: SpecWorkspace,
    pub index: SpecIndex,
}

/// Load one exact repository snapshot for change or PR comparison.
/// Recognized pre-v1 config schemas are reported as a distinct, unavailable
/// semantic baseline; all other read/parse failures remain operational errors.
pub fn load_workspace_at_revision(root: &Path, revision: &str) -> Result<BaselineResolution> {
    let mitase_config = git_show(root, revision, Path::new("mitase.yaml"))
        .map_err(anyhow::Error::msg)
        .context("read baseline mitase.yaml")?;
    if is_legacy_config_source(&mitase_config) {
        return Ok(BaselineResolution::Legacy);
    }
    let tempdir = tempfile::Builder::new()
        .prefix("mitase-baseline-")
        .tempdir()
        .context("create baseline workspace")?;
    let workspace_dir = tempdir.path();
    let files = git_ls_tree(root, revision)
        .map_err(anyhow::Error::msg)
        .context("list baseline files")?;
    for relative in &files {
        if relative == Path::new("mitase.yaml") {
            continue;
        }
        let contents = match git_show(root, revision, relative) {
            Ok(contents) => contents,
            Err(_) => continue,
        };
        let destination = workspace_dir.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).context("create baseline parent directory")?;
        }
        fs::write(destination, contents).context("write baseline file")?;
    }
    // Resolve the exact v0.3 config against files from this tree so provider
    // defaults use the baseline revision itself. No old fields are scrubbed.
    let config = EffectiveProjectConfig::from_source(workspace_dir, &mitase_config)
        .map_err(anyhow::Error::msg)
        .context("parse baseline v0.3 config")?;
    let normalized_config =
        serde_yaml::to_string(&config.config).context("serialize effective baseline config")?;
    fs::write(workspace_dir.join("mitase.yaml"), normalized_config)
        .context("write normalized baseline config")?;
    let workspace = SpecWorkspace::load(workspace_dir).context("load baseline workspace")?;
    let profiles = workspace
        .inventory_profile_workspaces()
        .context("project baseline inventory profiles")?
        .into_iter()
        .map(|workspace| {
            let profile = workspace.config.inventory.active_profile.clone();
            let index = workspace.index().context("index baseline profile")?;
            Ok((profile, BaselineProfile { workspace, index }))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    Ok(BaselineResolution::Available(Box::new(BaselineWorkspace {
        _tempdir: tempdir,
        profiles,
    })))
}

fn git_show(root: &Path, revision: &str, relative: &Path) -> Result<String, String> {
    let (repo_root, prefix) = git_workspace_context(root)?;
    let repo_relative = if prefix.as_os_str().is_empty() {
        relative.to_path_buf()
    } else {
        prefix.join(relative)
    };
    let spec = format!("{revision}:{}", repo_relative.to_string_lossy());
    let output = Command::new("git")
        .arg("-C")
        .arg(&repo_root)
        .args(["show", &spec])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

fn git_ls_tree(root: &Path, revision: &str) -> Result<Vec<PathBuf>, String> {
    let (repo_root, prefix) = git_workspace_context(root)?;
    let output = Command::new("git")
        .arg("-C")
        .arg(&repo_root)
        .args(["ls-tree", "-r", "-z", "--name-only", revision])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let path = PathBuf::from(String::from_utf8_lossy(entry).to_string());
            if prefix.as_os_str().is_empty() {
                return Some(path);
            }
            path.strip_prefix(&prefix).ok().map(PathBuf::from)
        })
        .collect())
}

fn git_workspace_context(root: &Path) -> Result<(PathBuf, PathBuf), String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let repo_root = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let canonical_repo_root = repo_root
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let canonical_root = root.canonicalize().map_err(|error| error.to_string())?;
    let prefix = canonical_root
        .strip_prefix(&canonical_repo_root)
        .map(PathBuf::from)
        .map_err(|error| error.to_string())?;
    Ok((canonical_repo_root, prefix))
}

fn changed_anchors_for_documents(
    changed_documents: &BTreeSet<RepoPath>,
    current_workspace: &SpecWorkspace,
    current_index: &SpecIndex,
    baseline_workspace: Option<&SpecWorkspace>,
    baseline_index: Option<&SpecIndex>,
    kind: LocalAnchorKind,
) -> BTreeSet<SpecAnchor> {
    let mut anchors = BTreeSet::new();
    collect_changed_anchors(
        &mut anchors,
        changed_documents,
        current_workspace,
        current_index,
        kind,
    );
    if let (Some(workspace), Some(index)) = (baseline_workspace, baseline_index) {
        collect_changed_anchors(&mut anchors, changed_documents, workspace, index, kind);
    }
    anchors
}

fn collect_changed_anchors(
    out: &mut BTreeSet<SpecAnchor>,
    changed_documents: &BTreeSet<RepoPath>,
    workspace: &SpecWorkspace,
    index: &SpecIndex,
    kind: LocalAnchorKind,
) {
    for (item, path) in &index.item_paths {
        let Some(relative_path) = workspace_relative_repo_path(path, &workspace.root) else {
            continue;
        };
        if !changed_documents.contains(&relative_path) {
            continue;
        }
        for anchor in index.item_anchors.get(item).into_iter().flatten() {
            if anchor.kind == kind {
                out.insert(anchor.clone());
            }
        }
    }
}

fn anchor_changed(anchor: &SpecAnchor, baseline: Option<&SpecIndex>, current: &SpecIndex) -> bool {
    match (
        baseline.and_then(|index| index.anchor(anchor)),
        current.anchor(anchor),
    ) {
        (Some(AnchorValue::Criterion(left)), Some(AnchorValue::Criterion(right))) => left != right,
        (Some(AnchorValue::Contract(left)), Some(AnchorValue::Contract(right))) => left != right,
        (Some(AnchorValue::Binding(left)), Some(AnchorValue::Binding(right))) => left != right,
        (None, None) => false,
        _ => true,
    }
}

fn binding_set_for_criterion(
    baseline: Option<&SpecIndex>,
    current: &SpecIndex,
    criterion: &SpecAnchor,
    implementation: bool,
) -> BTreeSet<SpecAnchor> {
    let mut bindings = BTreeSet::new();
    if let Some(index) = baseline {
        let source = if implementation {
            &index.criteria_to_implementations
        } else {
            &index.criteria_to_verifications
        };
        bindings.extend(source.get(criterion).into_iter().flatten().cloned());
    }
    let source = if implementation {
        &current.criteria_to_implementations
    } else {
        &current.criteria_to_verifications
    };
    bindings.extend(source.get(criterion).into_iter().flatten().cloned());
    bindings
}

fn participant_bindings_for_contract(
    baseline: Option<&SpecIndex>,
    current: &SpecIndex,
    contract: &SpecAnchor,
) -> BTreeSet<SpecAnchor> {
    let mut bindings = BTreeSet::new();
    if let Some(index) = baseline
        && let Some(old_contract) = index.contracts.get(contract)
    {
        bindings.extend(
            old_contract
                .participants
                .iter()
                .map(|participant| participant.target.binding.clone()),
        );
    }
    if let Some(new_contract) = current.contracts.get(contract) {
        bindings.extend(
            new_contract
                .participants
                .iter()
                .map(|participant| participant.target.binding.clone()),
        );
    }
    bindings
}

fn binding_targets_for_index(
    index: Option<&SpecIndex>,
    binding: &SpecAnchor,
) -> BTreeSet<BoundTargetRef> {
    index
        .and_then(|index| index.bindings.get(binding))
        .map(|artifact| {
            artifact
                .targets
                .iter()
                .map(|target| BoundTargetRef {
                    binding: binding.clone(),
                    target_id: target.id.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn target_changed_by_files(
    baseline_workspace: Option<&SpecWorkspace>,
    baseline_index: Option<&SpecIndex>,
    current_workspace: &SpecWorkspace,
    current_index: &SpecIndex,
    reference: &BoundTargetRef,
    changed_files: &[ChangedFile],
) -> bool {
    let baseline_hit = baseline_workspace
        .zip(baseline_index)
        .and_then(|(workspace, index)| {
            index.target(reference).and_then(|target| {
                let resolution =
                    resolve_target_against_inventory(workspace, target, &index.artifact_units);
                resolution.resolved().map(|resolved| {
                    changed_files.iter().any(|file| {
                        changed_file_impacts_target(
                            TargetRangeSide::Old,
                            &resolved.path.to_string_lossy(),
                            Some(resolved),
                            file,
                        )
                    })
                })
            })
        })
        .unwrap_or(false);
    if baseline_hit {
        return true;
    }
    current_index
        .target(reference)
        .and_then(|target| {
            let resolution = resolve_target_against_inventory(
                current_workspace,
                target,
                &current_index.artifact_units,
            );
            resolution.resolved().map(|resolved| {
                changed_files.iter().any(|file| {
                    changed_file_impacts_target(
                        TargetRangeSide::New,
                        &resolved.path.to_string_lossy(),
                        Some(resolved),
                        file,
                    )
                })
            })
        })
        .unwrap_or(false)
}

fn changed_file_impacts_target(
    side: TargetRangeSide,
    target_path: &str,
    resolved: Option<&ResolvedTarget>,
    file: &ChangedFile,
) -> bool {
    let target_range = resolved.map(|resolved| (resolved.line_start, resolved.line_end));
    let target_matches_side =
        |path: Option<&RepoPath>| path.is_some_and(|path| path.to_string_lossy() == target_path);
    let structural_change = file.old_path != file.new_path
        || matches!(
            file.status,
            ChangeStatus::Added
                | ChangeStatus::Deleted
                | ChangeStatus::Renamed
                | ChangeStatus::Binary
        );
    let side_path_matches = match side {
        TargetRangeSide::Old => target_matches_side(file.old_path.as_ref()),
        TargetRangeSide::New => target_matches_side(file.new_path.as_ref()),
    };
    if resolved.is_none() {
        return side_path_matches;
    }
    if structural_change && side_path_matches {
        return true;
    }
    if target_range.is_none() {
        return false;
    }
    file.hunks.iter().any(|hunk| match side {
        TargetRangeSide::Old => {
            side_path_matches
                && changed_side_overlaps(hunk.old_start, hunk.old_end, target_range.unwrap())
        }
        TargetRangeSide::New => {
            side_path_matches
                && changed_side_overlaps(hunk.new_start, hunk.new_end, target_range.unwrap())
        }
    })
}

#[derive(Debug, Clone, Copy)]
enum TargetRangeSide {
    Old,
    New,
}

fn changed_anchor_path(
    anchor: &SpecAnchor,
    baseline_workspace: Option<&SpecWorkspace>,
    baseline_index: Option<&SpecIndex>,
    current_workspace: &SpecWorkspace,
    current_index: &SpecIndex,
) -> String {
    current_index
        .item_paths
        .get(&anchor.item)
        .and_then(|path| workspace_relative_display(path, &current_workspace.root))
        .map(|path| path.to_string_lossy().into_owned())
        .or_else(|| {
            baseline_index.and_then(|index| {
                baseline_workspace.and_then(|workspace| {
                    index
                        .item_paths
                        .get(&anchor.item)
                        .and_then(|path| workspace_relative_display(path, &workspace.root))
                        .map(|path| path.to_string_lossy().into_owned())
                })
            })
        })
        .unwrap_or_else(|| "mitase-spec".into())
}

fn normalize_workspace_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn workspace_relative_repo_path(path: &Path, root: &Path) -> Option<RepoPath> {
    workspace_relative_display(path, root).and_then(|relative| RepoPath::from_path(relative).ok())
}

fn workspace_relative_display(path: &Path, root: &Path) -> Option<PathBuf> {
    path.strip_prefix(root).ok().map(PathBuf::from).or_else(|| {
        let normalized_path = normalize_workspace_path(path);
        let normalized_root = normalize_workspace_path(root);
        normalized_path
            .strip_prefix(&normalized_root)
            .ok()
            .map(PathBuf::from)
    })
}
fn validate_document_shapes(ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
    for loaded in &ctx.workspace.documents {
        let path = loaded.path.to_string_lossy().into_owned();
        match &loaded.document {
            SemanticDocument::Philosophies { philosophies, .. } => {
                for item in philosophies {
                    if item.principles.is_empty() {
                        push(
                            out,
                            "MITASE-PHILOSOPHY-001",
                            "philosophy has no Principle",
                            &path,
                            None,
                        );
                    }
                    if item.bindings.iter().any(|binding| {
                        !matches!(
                            binding.role,
                            BindingRole::Documentation | BindingRole::Evidence
                        )
                    }) {
                        push(
                            out,
                            "MITASE-BINDING-002",
                            "philosophy binding role is not allowed",
                            &path,
                            None,
                        );
                    }
                }
            }
            SemanticDocument::Policies { policies, .. } => {
                for item in policies {
                    if item.rules.is_empty() {
                        push(out, "MITASE-POLICY-001", "policy has no Rule", &path, None);
                    }
                }
            }
            SemanticDocument::Requirements { requirements, .. } => {
                for item in requirements {
                    if item.status == ItemStatus::Implemented && item.criteria.is_empty() {
                        push(
                            out,
                            "MITASE-REQUIREMENT-001",
                            "implemented requirement has no Criterion",
                            &path,
                            None,
                        );
                    }
                }
            }
            SemanticDocument::Features { features, .. } => {
                for item in features {
                    let implementation_bindings = item
                        .bindings
                        .iter()
                        .filter(|binding| binding.role == BindingRole::Implementation)
                        .collect::<Vec<_>>();
                    if item.status == ItemStatus::Implemented && implementation_bindings.is_empty()
                    {
                        push(
                            out,
                            "MITASE-FEATURE-001",
                            "implemented feature has no implementation binding",
                            &path,
                            None,
                        );
                    }
                    if item.status == ItemStatus::Planned
                        && item.bindings.iter().any(|binding| !binding.owns.is_empty())
                    {
                        push(
                            out,
                            "MITASE-FEATURE-003",
                            "planned feature must not declare current artifact ownership",
                            &path,
                            None,
                        );
                    }
                    if item.status != ItemStatus::Implemented {
                        continue;
                    }
                    for binding in implementation_bindings {
                        let binding_anchor = SpecAnchor {
                            item: item.id.clone(),
                            kind: LocalAnchorKind::Binding,
                            local_id: binding.id.clone(),
                        };
                        for target in &binding.targets {
                            if target.lifecycle
                                == mitase_spec_model::ArtifactTargetLifecycle::Absent
                            {
                                continue;
                            }
                            let target_ref = BoundTargetRef {
                                binding: binding_anchor.clone(),
                                target_id: target.id.clone(),
                            };
                            let mut acceptance = Vec::new();
                            for claim in &target.claims {
                                match claim {
                                    TargetClaim::Satisfies { criterion } => {
                                        acceptance.push((criterion.clone(), target_ref.clone()));
                                    }
                                    TargetClaim::Exposes { target: exposed } => {
                                        let Some(exposed_target) = ctx.index.target(exposed) else {
                                            continue;
                                        };
                                        acceptance.extend(exposed_target.claims.iter().filter_map(
                                            |claim| match claim {
                                                TargetClaim::Satisfies { criterion } => {
                                                    Some((criterion.clone(), exposed.clone()))
                                                }
                                                _ => None,
                                            },
                                        ));
                                    }
                                    _ => {}
                                }
                            }
                            if acceptance.is_empty() {
                                push(
                                    out,
                                    "MITASE-FEATURE-002",
                                    format!(
                                        "implemented feature target {target_ref} has no direct or exposed acceptance criterion"
                                    ),
                                    &path,
                                    Some(binding_anchor.clone()),
                                );
                                continue;
                            }
                            let applicable_acceptance = acceptance
                                .into_iter()
                                .filter(|(criterion, _)| {
                                    ctx.index.criterion_applies_to_profile(criterion)
                                })
                                .collect::<Vec<_>>();
                            if applicable_acceptance.is_empty() {
                                // This target is accepted only by criteria
                                // scoped to other configured profiles. It is
                                // catalog context here, not a broken active
                                // Feature contract.
                                continue;
                            }
                            for (criterion, _) in applicable_acceptance {
                                if !ctx.index.criterion_is_current(&criterion) {
                                    push(
                                        out,
                                        "MITASE-FEATURE-002",
                                        format!(
                                            "implemented feature target {target_ref} references a non-implemented criterion {criterion}"
                                        ),
                                        &path,
                                        Some(binding_anchor.clone()),
                                    );
                                    continue;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn validate_authoring_limits(ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
    let limits = &ctx.config.validation.authoring.limits;
    for loaded in &ctx.workspace.documents {
        let path = workspace_relative_display(&loaded.path, &ctx.workspace.root)
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| loaded.path.to_string_lossy().into_owned());
        let metrics = loaded.authoring_metrics;
        if metrics.nonblank_lines > limits.max_nonblank_lines {
            let mut diagnostic = Diagnostic::error(
                "MITASE-AUTHORING-005",
                format!(
                    "authoring document has {} nonblank lines; configured maximum is {}",
                    metrics.nonblank_lines, limits.max_nonblank_lines
                ),
                &path,
            )
            .with_help(
                "split this authoring document, or raise validation.authoring.limits.max_nonblank_lines in mitase.yaml",
            );
            diagnostic.evidence.extend([
                Evidence {
                    kind: "actual".into(),
                    value: metrics.nonblank_lines.to_string(),
                },
                Evidence {
                    kind: "configured-limit".into(),
                    value: limits.max_nonblank_lines.to_string(),
                },
            ]);
            out.push(diagnostic);
        }
    }
}

fn push(
    out: &mut Vec<Diagnostic>,
    rule: &str,
    msg: impl Into<String>,
    path: impl Into<String>,
    anchor: Option<SpecAnchor>,
) {
    let mut d = Diagnostic::error(rule, msg, path);
    d.help =
        Some("inspect the reported location and update the specification or configuration".into());
    if let Some(anchor) = anchor.as_ref() {
        d.set_subject_anchor(anchor);
        d = d.with_next_read("show", anchor.item.to_string());
    }
    out.push(d);
}

fn push_proof_diagnostic(
    _ctx: &ValidationContext<'_>,
    out: &mut Vec<Diagnostic>,
    rule: &str,
    message: impl Into<String>,
    path: impl Into<String>,
    criterion: SpecAnchor,
) {
    let mut diagnostic = Diagnostic::warning(rule, message, path);
    diagnostic.help = Some(
        "add one exact implementation relation and one eligible test or trusted checker owner"
            .into(),
    );
    diagnostic.set_subject_anchor(&criterion);
    diagnostic = diagnostic.with_next_read("show", criterion.item.to_string());
    out.push(diagnostic);
}

fn push_resolution(
    out: &mut Vec<Diagnostic>,
    rule: &str,
    failure: &ResolutionFailure,
    path: impl Into<String>,
    anchor: Option<SpecAnchor>,
    target: &BoundTargetRef,
    relation: Option<RelationRef>,
) {
    let mut diagnostic = Diagnostic::error(rule, &failure.message, path);
    if let Some(anchor) = anchor.as_ref() {
        diagnostic.set_subject_anchor(anchor);
        diagnostic = diagnostic.with_next_read("show", anchor.item.to_string());
    }
    diagnostic.set_reference_target(target);
    diagnostic.relation = relation;
    diagnostic.candidates = failure.candidates.clone();
    diagnostic.evidence.push(Evidence {
        kind: "resolution-status".into(),
        value: resolution_status(rule, failure).into(),
    });
    diagnostic
        .evidence
        .extend(failure.candidates.iter().map(|candidate| Evidence {
            kind: "resolution-candidate".into(),
            value: candidate.clone(),
        }));
    diagnostic.primary.label = Some(format!("{} target", failure.selector.as_str()));
    diagnostic.help = Some(match resolution_status(rule, failure) {
        "ambiguous" => "choose one exact candidate or make the selector unique".into(),
        "unsupported" => {
            "configure the adapter or choose a selector kind supported by it".into()
        }
        _ => "correct the target path or selector, or mark the target absent if it is intentionally absent".into(),
    });
    out.push(diagnostic);
}

fn target_relation(target: &BoundTargetRef, claim: &TargetClaim) -> Option<RelationRef> {
    let (relation, targets) = match claim {
        TargetClaim::Satisfies { criterion } => (
            "satisfies",
            vec![DiagnosticSubject {
                kind: "spec-anchor".into(),
                value: criterion.to_string(),
            }],
        ),
        TargetClaim::Verifies { proof } => (
            "verifies",
            vec![DiagnosticSubject {
                kind: "proof-ref".into(),
                value: proof.to_string(),
            }],
        ),
        TargetClaim::Documents { anchor } => (
            "documents",
            vec![DiagnosticSubject {
                kind: "spec-anchor".into(),
                value: anchor.to_string(),
            }],
        ),
        TargetClaim::Enforces { rule } => (
            "enforces",
            vec![DiagnosticSubject {
                kind: "spec-anchor".into(),
                value: rule.to_string(),
            }],
        ),
        TargetClaim::Evidences { anchor } => (
            "evidences",
            vec![DiagnosticSubject {
                kind: "spec-anchor".into(),
                value: anchor.to_string(),
            }],
        ),
        TargetClaim::GeneratedFrom { targets } => {
            if targets.is_empty() {
                return None;
            }
            (
                "generated-from",
                targets
                    .iter()
                    .map(|source| DiagnosticSubject {
                        kind: "bound-target".into(),
                        value: source.to_string(),
                    })
                    .collect(),
            )
        }
        TargetClaim::Exposes { target } => (
            "exposes",
            vec![DiagnosticSubject {
                kind: "bound-target".into(),
                value: target.to_string(),
            }],
        ),
    };
    let source = DiagnosticSubject {
        kind: "bound-target".into(),
        value: target.to_string(),
    };
    Some(RelationRef {
        relation: relation.into(),
        source,
        targets,
    })
}

fn resolution_status(rule: &str, failure: &ResolutionFailure) -> &'static str {
    match rule {
        "MITASE-TARGET-005" => "unsupported",
        _ if failure.candidates.len() > 1 => "ambiguous",
        _ => "unresolved",
    }
}

fn validate_graph(ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
    for (anchor, value) in &ctx.index.anchors {
        let path = ctx
            .index
            .item_paths
            .get(&anchor.item)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        match value {
            AnchorValue::Principle(_) => {}
            AnchorValue::Rule(rule) => {
                if rule.governed_by.is_empty() {
                    push(
                        out,
                        "MITASE-POLICY-002",
                        "rule has no governing Principle",
                        &path,
                        Some(anchor.clone()),
                    );
                }
                for target in &rule.governed_by {
                    check_kind(ctx, out, target, LocalAnchorKind::Principle, &path);
                }
            }
            AnchorValue::Criterion(criterion) => {
                // An empty governing relation is the explicit seed form used
                // by the v2 short authoring contract. When rules are present,
                // every authored relation is still checked below.
                for target in &criterion.governed_by {
                    check_kind(ctx, out, target, LocalAnchorKind::Rule, &path);
                }
            }
            AnchorValue::Binding(binding) => {
                if binding.role != BindingRole::Verification
                    && binding.targets.iter().any(|target| {
                        target
                            .claims
                            .iter()
                            .any(|claim| matches!(claim, TargetClaim::Verifies { .. }))
                    })
                {
                    push(
                        out,
                        "MITASE-BINDING-001",
                        "verifies relation must belong to a verification binding",
                        &path,
                        Some(anchor.clone()),
                    );
                }
                if binding.targets.is_empty() {
                    push(
                        out,
                        "MITASE-BINDING-004",
                        "binding has no exact target",
                        &path,
                        Some(anchor.clone()),
                    );
                }
                let relation = binding
                    .targets
                    .iter()
                    .flat_map(|target| target.claims.iter())
                    .filter_map(|claim| match claim {
                        mitase_spec_model::TargetClaim::Satisfies { criterion }
                            if binding.role == BindingRole::Implementation =>
                        {
                            Some(criterion)
                        }
                        mitase_spec_model::TargetClaim::Verifies { proof }
                            if binding.role == BindingRole::Verification =>
                        {
                            Some(&proof.criterion)
                        }
                        mitase_spec_model::TargetClaim::Documents { anchor }
                            if binding.role == BindingRole::Documentation =>
                        {
                            Some(anchor)
                        }
                        mitase_spec_model::TargetClaim::Enforces { rule }
                            if binding.role == BindingRole::Enforcement =>
                        {
                            Some(rule)
                        }
                        mitase_spec_model::TargetClaim::Evidences { anchor }
                            if binding.role == BindingRole::Evidence =>
                        {
                            Some(anchor)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                let has_exposes = binding.targets.iter().any(|target| {
                    target
                        .claims
                        .iter()
                        .any(|claim| matches!(claim, TargetClaim::Exposes { .. }))
                });
                if matches!(
                    binding.role,
                    BindingRole::Implementation
                        | BindingRole::Verification
                        | BindingRole::Documentation
                        | BindingRole::Enforcement
                        | BindingRole::Evidence
                ) && relation.is_empty()
                    && !(binding.role == BindingRole::Implementation && has_exposes)
                {
                    push(
                        out,
                        "MITASE-BINDING-001",
                        "binding role requires its canonical relation",
                        &path,
                        Some(anchor.clone()),
                    );
                }
                for target in &relation {
                    if !ctx.index.anchors.contains_key(target) {
                        push(
                            out,
                            "MITASE-ANCHOR-002",
                            format!("unresolved relation {target}"),
                            &path,
                            Some(anchor.clone()),
                        );
                    }
                }
                for artifact_target in &binding.targets {
                    let exposure_count = artifact_target
                        .claims
                        .iter()
                        .filter(|claim| matches!(claim, TargetClaim::Exposes { .. }))
                        .count();
                    if exposure_count > 1
                        || (binding.facet == "public"
                            && (exposure_count != 1
                                || artifact_target
                                    .claims
                                    .iter()
                                    .any(|claim| matches!(claim, TargetClaim::Satisfies { .. }))))
                    {
                        push(
                            out,
                            "MITASE-EXPOSURE-001",
                            "public governance targets must expose exactly one capability target and must not claim capability acceptance directly",
                            &path,
                            Some(anchor.clone()),
                        );
                    }
                    for claim in &artifact_target.claims {
                        match claim {
                            mitase_spec_model::TargetClaim::Verifies { .. } => {}
                            mitase_spec_model::TargetClaim::Exposes { target } => {
                                let valid = ctx.index.target(target).is_some()
                                    && ctx.index.bindings.get(&target.binding).is_some_and(
                                        |exposed_binding| {
                                            exposed_binding.role == BindingRole::Implementation
                                                && !matches!(
                                                    ctx.index.item_status.get(&target.binding.item),
                                                    Some(ItemStatus::Planned)
                                                )
                                        },
                                    );
                                if binding.role != BindingRole::Implementation || !valid {
                                    push(
                                        out,
                                        "MITASE-EXPOSURE-001",
                                        format!(
                                            "exposes must reference a current exact implementation target: {target}"
                                        ),
                                        &path,
                                        Some(anchor.clone()),
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                }
                let expected_kind = match binding.role {
                    BindingRole::Implementation | BindingRole::Verification => {
                        Some(LocalAnchorKind::Criterion)
                    }
                    BindingRole::Enforcement => Some(LocalAnchorKind::Rule),
                    BindingRole::Documentation | BindingRole::Evidence => None,
                    _ => None,
                };
                if let Some(expected) = expected_kind {
                    for target in &relation {
                        check_kind(ctx, out, target, expected, &path);
                    }
                }
                for target in &binding.targets {
                    let generated_from = target
                        .claims
                        .iter()
                        .filter_map(|claim| match claim {
                            mitase_spec_model::TargetClaim::GeneratedFrom { targets } => {
                                Some(targets.as_slice())
                            }
                            _ => None,
                        })
                        .flatten()
                        .collect::<Vec<_>>();
                    if binding.role == BindingRole::Generated && generated_from.is_empty() {
                        push(
                            out,
                            "MITASE-GENERATED-001",
                            format!(
                                "generated target {} has no generated_from source",
                                target.id
                            ),
                            &path,
                            Some(anchor.clone()),
                        );
                    } else if binding.role == BindingRole::Generated {
                        validate_generated_target(ctx, anchor, &generated_from, out, &path);
                    } else if !generated_from.is_empty() {
                        push(
                            out,
                            "MITASE-GENERATED-001",
                            format!(
                                "non-generated target {} cannot declare generated_from sources",
                                target.id
                            ),
                            &path,
                            Some(anchor.clone()),
                        );
                    }
                }
                if binding.role == BindingRole::Generated
                    && generated_binding_has_cycle(
                        ctx,
                        anchor,
                        &mut BTreeSet::new(),
                        &mut BTreeSet::new(),
                    )
                {
                    push(
                        out,
                        "MITASE-GENERATED-002",
                        "generated binding contains a generated_from cycle",
                        &path,
                        Some(anchor.clone()),
                    );
                }
            }
            AnchorValue::Contract(contract) => {
                if ctx.index.target(&contract.source).is_none() {
                    push(
                        out,
                        "MITASE-CONTRACT-001",
                        "contract source target does not exist",
                        &path,
                        Some(anchor.clone()),
                    );
                } else if ctx
                    .index
                    .bindings
                    .get(&contract.source.binding)
                    .map(|b| b.role)
                    != Some(BindingRole::ContractSource)
                {
                    push(
                        out,
                        "MITASE-CONTRACT-002",
                        "contract source is not owned by a contract-source binding",
                        &path,
                        Some(anchor.clone()),
                    );
                }
                let mut seen_guarantees = BTreeSet::new();
                for guarantee in &contract.guarantees {
                    if !seen_guarantees.insert(guarantee) {
                        push(
                            out,
                            "MITASE-CONTRACT-005",
                            format!("contract guarantee is duplicated: {guarantee}"),
                            &path,
                            Some(anchor.clone()),
                        );
                        continue;
                    }
                    match ctx.index.anchor(guarantee) {
                        None => push(
                            out,
                            "MITASE-CONTRACT-005",
                            format!("contract guarantee target does not exist: {guarantee}"),
                            &path,
                            Some(anchor.clone()),
                        ),
                        Some(AnchorValue::Criterion(_)) | Some(AnchorValue::Rule(_)) => {}
                        Some(_) => push(
                            out,
                            "MITASE-CONTRACT-005",
                            format!(
                                "contract guarantee must reference a rule or criterion: {guarantee}"
                            ),
                            &path,
                            Some(anchor.clone()),
                        ),
                    }
                }
                let mut seen_participants = BTreeSet::new();
                for p in &contract.participants {
                    if p.role.trim().is_empty() {
                        push(
                            out,
                            "MITASE-CONTRACT-007",
                            "contract participant role must not be empty",
                            &path,
                            Some(anchor.clone()),
                        );
                    }
                    if !seen_participants.insert((p.target.clone(), p.role.clone())) {
                        push(
                            out,
                            "MITASE-CONTRACT-007",
                            format!(
                                "contract participant is duplicated: {} {}",
                                p.target, p.role
                            ),
                            &path,
                            Some(anchor.clone()),
                        );
                    }
                    if ctx.index.target(&p.target).is_none() {
                        push(
                            out,
                            "MITASE-CONTRACT-003",
                            format!("contract participant {} does not exist", p.target),
                            &path,
                            Some(anchor.clone()),
                        );
                    }
                }
            }
        }
    }
}

fn validate_generated_target(
    ctx: &ValidationContext<'_>,
    anchor: &SpecAnchor,
    generated_from: &[&BoundTargetRef],
    out: &mut Vec<Diagnostic>,
    path: &str,
) {
    let mut seen = BTreeSet::<BoundTargetRef>::new();
    for generated in generated_from {
        if generated.binding == *anchor {
            push(
                out,
                "MITASE-GENERATED-002",
                format!("generated binding cannot reference itself: {generated}"),
                path,
                Some(anchor.clone()),
            );
            continue;
        }
        if !seen.insert((*generated).clone()) {
            push(
                out,
                "MITASE-GENERATED-002",
                format!("generated_from target is duplicated: {generated}"),
                path,
                Some(anchor.clone()),
            );
        }
        if ctx.index.target(generated).is_none() {
            push(
                out,
                "MITASE-GENERATED-002",
                format!("generated_from target does not exist: {generated}"),
                path,
                Some(anchor.clone()),
            );
        }
    }
}

fn generated_binding_has_cycle(
    ctx: &ValidationContext<'_>,
    anchor: &SpecAnchor,
    visiting: &mut BTreeSet<SpecAnchor>,
    visited: &mut BTreeSet<SpecAnchor>,
) -> bool {
    if !visiting.insert(anchor.clone()) {
        return true;
    }
    if !visited.insert(anchor.clone()) {
        visiting.remove(anchor);
        return false;
    }
    let Some(binding) = ctx.index.bindings.get(anchor) else {
        visiting.remove(anchor);
        return false;
    };
    if binding.role != BindingRole::Generated {
        visiting.remove(anchor);
        return false;
    }
    let cycle = binding
        .targets
        .iter()
        .flat_map(|target| target.claims.iter())
        .filter_map(|claim| match claim {
            mitase_spec_model::TargetClaim::GeneratedFrom { targets } => Some(targets),
            _ => None,
        })
        .flatten()
        .any(|reference| {
            reference.binding == *anchor
                || ctx
                    .index
                    .bindings
                    .get(&reference.binding)
                    .is_some_and(|next| {
                        next.role == BindingRole::Generated
                            && (visiting.contains(&reference.binding)
                                || generated_binding_has_cycle(
                                    ctx,
                                    &reference.binding,
                                    visiting,
                                    visited,
                                ))
                    })
        });
    visiting.remove(anchor);
    cycle
}

fn check_kind(
    ctx: &ValidationContext<'_>,
    out: &mut Vec<Diagnostic>,
    target: &SpecAnchor,
    expected: LocalAnchorKind,
    path: &str,
) {
    if ctx.index.anchor(target).is_some() {
        if target.kind != expected {
            push(
                out,
                "MITASE-ANCHOR-003",
                format!("{target} must reference a {}", expected.label()),
                path,
                Some(target.clone()),
            );
        }
    } else {
        push(
            out,
            "MITASE-ANCHOR-002",
            format!("unresolved anchor {target}"),
            path,
            Some(target.clone()),
        );
    }
}

fn is_proof_owner_target(index: &SpecIndex, reference: &BoundTargetRef) -> bool {
    index.target_to_artifact.contains_key(reference)
        && index.target(reference).is_some_and(|target| {
            matches!(
                &target.selector,
                Selector::Test { .. } | Selector::Check { .. }
            )
        })
}

fn resolve_proof_boundary(
    index: &SpecIndex,
    criterion: &SpecAnchor,
    scope: Option<&BoundTargetRef>,
    guaranteed_contracts: Option<&CriterionContractBoundaries>,
) -> (Option<ProofBoundary>, Option<ProofBoundaryIssue>) {
    if let Some(scope) = scope {
        let scope_identity = index.target_to_artifact.get(scope);
        if scope_identity.is_none() && index.conditional_target_to_artifact.contains_key(scope) {
            return (None, Some(ProofBoundaryIssue::UnknownScopeApplicability));
        }
        let Some(guaranteed_contracts) = guaranteed_contracts else {
            return implementation_proof_boundary(index, criterion, scope, scope_identity);
        };
        if guaranteed_contracts
            .unresolved
            .iter()
            .any(|contract| contract_contains_scope(index, contract, scope, scope_identity))
        {
            return (None, Some(ProofBoundaryIssue::UnresolvedContractBoundary));
        }
        let matching_contracts = guaranteed_contracts
            .resolved
            .iter()
            .filter(|(identity, contracts)| {
                scope_identity
                    .is_some_and(|artifact| identity.contains_artifact_in(artifact, index))
                    || contracts.iter().any(|contract| {
                        contract_references_scope(index, contract, scope, scope_identity)
                    })
            })
            .collect::<Vec<_>>();
        match matching_contracts.as_slice() {
            [(identity, contracts)] => {
                if scope_identity.is_none() {
                    return (None, Some(ProofBoundaryIssue::UnresolvedScope));
                }
                let Some(contract) = contracts.first() else {
                    return (None, Some(ProofBoundaryIssue::UnresolvedContractBoundary));
                };
                return (
                    Some(ProofBoundary::Contract {
                        contract: contract.clone(),
                        identity: (*identity).clone(),
                        contracts: (*contracts).clone(),
                    }),
                    None,
                );
            }
            [_, _, ..] => return (None, Some(ProofBoundaryIssue::AmbiguousContract)),
            [] => {}
        }
        return implementation_proof_boundary(index, criterion, scope, scope_identity);
    }

    let Some(guaranteed_contracts) = guaranteed_contracts else {
        return (
            Some(ProofBoundary::Criterion {
                criterion: criterion.clone(),
            }),
            None,
        );
    };
    if !guaranteed_contracts.unresolved.is_empty() {
        return (None, Some(ProofBoundaryIssue::UnresolvedContractBoundary));
    }
    match guaranteed_contracts
        .resolved
        .iter()
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => (
            Some(ProofBoundary::Criterion {
                criterion: criterion.clone(),
            }),
            None,
        ),
        [(identity, contracts)] => {
            let Some(contract) = contracts.first() else {
                return (None, Some(ProofBoundaryIssue::UnresolvedContractBoundary));
            };
            (
                Some(ProofBoundary::Contract {
                    contract: contract.clone(),
                    identity: (*identity).clone(),
                    contracts: (*contracts).clone(),
                }),
                None,
            )
        }
        _ => (None, Some(ProofBoundaryIssue::AmbiguousContract)),
    }
}

fn contract_contains_scope(
    index: &SpecIndex,
    contract_anchor: &SpecAnchor,
    scope: &BoundTargetRef,
    scope_identity: Option<&String>,
) -> bool {
    index
        .contracts
        .get(contract_anchor)
        .is_some_and(|contract| {
            std::iter::once(&contract.source)
                .chain(
                    contract
                        .participants
                        .iter()
                        .map(|participant| &participant.target),
                )
                .any(|target| {
                    target == scope
                        || scope_identity.is_some_and(|identity| {
                            index
                                .target_to_artifact
                                .get(target)
                                .is_some_and(|target_identity| {
                                    artifact_boundaries_overlap(index, target_identity, identity)
                                })
                        })
                })
        })
}

fn contract_references_scope(
    index: &SpecIndex,
    contract_anchor: &SpecAnchor,
    scope: &BoundTargetRef,
    scope_identity: Option<&String>,
) -> bool {
    index
        .contracts
        .get(contract_anchor)
        .is_some_and(|contract| {
            std::iter::once(&contract.source)
                .chain(
                    contract
                        .participants
                        .iter()
                        .map(|participant| &participant.target),
                )
                .any(|target| target == scope)
                || scope_identity.is_some_and(|identity| {
                    std::iter::once(&contract.source)
                        .chain(
                            contract
                                .participants
                                .iter()
                                .map(|participant| &participant.target),
                        )
                        .any(|target| {
                            index
                                .target_to_artifact
                                .get(target)
                                .is_some_and(|target_identity| {
                                    artifact_boundaries_overlap(index, target_identity, identity)
                                })
                        })
                })
        })
}

fn implementation_proof_boundary(
    index: &SpecIndex,
    criterion: &SpecAnchor,
    scope: &BoundTargetRef,
    scope_identity: Option<&String>,
) -> (Option<ProofBoundary>, Option<ProofBoundaryIssue>) {
    let implementation_targets = index
        .all_criteria_to_implementation_targets
        .get(criterion)
        .or_else(|| index.criteria_to_implementation_targets.get(criterion));
    if !implementation_targets.is_some_and(|targets| targets.contains(scope)) {
        return (None, Some(ProofBoundaryIssue::ScopeOutsideCriterion));
    }
    if let Some(identity) = scope_identity {
        return (
            Some(ProofBoundary::Artifact {
                identity: identity.clone(),
            }),
            None,
        );
    }
    if index.conditional_target_to_artifact.contains_key(scope) {
        return (None, Some(ProofBoundaryIssue::UnknownScopeApplicability));
    }
    (None, Some(ProofBoundaryIssue::UnresolvedScope))
}

/// Assess one declared verification relationship without running the linked
/// test. Catalog-only claims remain visible for planned, deprecated, or absent
/// items; invalid claims describe why a current relationship is not trusted.
fn assess_verification_reference(
    index: &SpecIndex,
    verification: &BoundTargetRef,
    proof: &mitase_spec_model::ProofRef,
) -> VerificationAssessment {
    let base = |status, reason| VerificationAssessment {
        status,
        verification: verification.clone(),
        proof: proof.clone(),
        reason,
    };

    let Some(binding) = index.bindings.get(&verification.binding) else {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::TargetNotFound),
        );
    };
    if binding.role != BindingRole::Verification {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::NotVerificationBinding),
        );
    }
    let Some(target) = index.target(verification) else {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::TargetNotFound),
        );
    };
    if index.item_status.get(&verification.binding.item) == Some(&ItemStatus::Planned) {
        return base(
            VerificationAssessmentStatus::CatalogOnly,
            Some(VerificationAssessmentReason::CatalogPlanned),
        );
    }
    if index.item_status.get(&verification.binding.item) == Some(&ItemStatus::Deprecated) {
        return base(
            VerificationAssessmentStatus::CatalogOnly,
            Some(VerificationAssessmentReason::CatalogDeprecated),
        );
    }
    if target.lifecycle == ArtifactTargetLifecycle::Absent {
        return base(
            VerificationAssessmentStatus::CatalogOnly,
            Some(VerificationAssessmentReason::CatalogAbsent),
        );
    }
    let Some(AnchorValue::Criterion(criterion)) = index.anchor(&proof.criterion) else {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::CriterionNotFound),
        );
    };
    if !criterion
        .proofs
        .iter()
        .any(|declared| declared.id == proof.id)
    {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::ProofNotFound),
        );
    }
    if !index.target_to_artifact.contains_key(verification) {
        if index
            .conditional_target_to_artifact
            .contains_key(verification)
        {
            return base(
                VerificationAssessmentStatus::Unknown,
                Some(VerificationAssessmentReason::ConditionalTarget),
            );
        }
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::NotCurrentExactTarget),
        );
    }
    if !is_proof_owner_target(index, verification) {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::NotProofOwnerTarget),
        );
    }

    let mut claims = target.claims.iter().filter_map(|claim| match claim {
        TargetClaim::Verifies { proof: actual } if actual == proof => Some(()),
        _ => None,
    });
    let Some(()) = claims.next() else {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::MissingCriterionClaim),
        );
    };
    if claims.next().is_some() {
        return base(
            VerificationAssessmentStatus::Invalid,
            Some(VerificationAssessmentReason::MultipleCriterionClaims),
        );
    }
    base(VerificationAssessmentStatus::Valid, None)
}

fn validate_targets(
    ctx: &ValidationContext<'_>,
    proof_assessment: &ProofAssessment,
    out: &mut Vec<Diagnostic>,
) {
    let inventory_available = ctx.index.inventory_error.is_none();
    if let Some(error) = &ctx.index.inventory_error {
        push(
            out,
            "MITASE-INVENTORY-001",
            format!("repository inventory could not be completed: {error}"),
            "mitase.yaml",
            None,
        );
    }
    // Planned items are an advisory catalog, not current ownership. Their
    // exact targets can intentionally be absent until a later implementation
    // change creates them.
    let advisory_absent_targets = ctx
        .index
        .bindings
        .iter()
        .filter(|(anchor, _)| ctx.index.item_status.get(&anchor.item) == Some(&ItemStatus::Planned))
        .flat_map(|(anchor, binding)| {
            binding.targets.iter().map(|target| BoundTargetRef {
                binding: anchor.clone(),
                target_id: target.id.clone(),
            })
        })
        .collect::<BTreeSet<_>>();
    let targets = ctx
        .index
        .bindings
        .values()
        .flat_map(|binding| &binding.targets)
        .collect::<Vec<_>>();
    let mut resolutions = map_target_resolutions(
        ctx.workspace,
        &targets,
        &ctx.index.artifact_units,
        |resolution| match resolution {
            ArtifactResolution::Resolved(_) => None,
            failure => Some(failure),
        },
    )
    .into_iter();
    let known_facets = BTreeSet::<String>::new();
    for (anchor, binding) in &ctx.index.bindings {
        let path = ctx
            .index
            .item_paths
            .get(&anchor.item)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        if !known_facets.is_empty() && !known_facets.contains(&binding.facet) {
            push(
                out,
                "MITASE-FACET-001",
                format!(
                    "facet {} is not defined by an active profile",
                    binding.facet
                ),
                &path,
                Some(anchor.clone()),
            );
        }
        let mut ids = BTreeSet::new();
        for target in &binding.targets {
            if !ids.insert(&target.id) {
                push(
                    out,
                    "MITASE-TARGET-003",
                    format!("duplicate target id {}", target.id),
                    target.path.to_string_lossy(),
                    Some(anchor.clone()),
                );
            }
            match &target.selector {
                Selector::File => {}
                Selector::Symbol { name } => {
                    if name.trim().is_empty() {
                        push(
                            out,
                            "MITASE-TARGET-001",
                            "symbol selector must contain at least one name",
                            target.path.to_string_lossy(),
                            Some(anchor.clone()),
                        );
                    }
                }
                Selector::Test { name, .. } if name.trim().is_empty() => {
                    push(
                        out,
                        "MITASE-TARGET-001",
                        "test selector must not be empty",
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
                Selector::Heading { value } if value.trim().is_empty() => {
                    push(
                        out,
                        "MITASE-TARGET-001",
                        "heading selector must not be empty",
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
                Selector::Marker { value } if value.trim().is_empty() => {
                    push(
                        out,
                        "MITASE-TARGET-001",
                        "marker selector must not be empty",
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
                Selector::Operation { method, path }
                    if method.trim().is_empty() || path.trim().is_empty() =>
                {
                    push(
                        out,
                        "MITASE-TARGET-001",
                        "operation selector must not be empty",
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
                Selector::JsonPointer { value } if value.trim().is_empty() => {
                    push(
                        out,
                        "MITASE-TARGET-001",
                        "json pointer selector must not be empty",
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
                _ => {}
            }
            let expected = selector_supports_adapter(&target.adapter, &target.selector);
            if !expected {
                push(
                    out,
                    "MITASE-TARGET-005",
                    "adapter and selector kind are incompatible",
                    target.path.to_string_lossy(),
                    Some(anchor.clone()),
                );
            }
            if binding.role == BindingRole::Implementation
                && !selector_supports_editable(&target.selector)
            {
                push(
                    out,
                    "MITASE-TARGET-004",
                    "implementation target must use an exact editable selector",
                    target.path.to_string_lossy(),
                    Some(anchor.clone()),
                );
            }
            let target_ref = BoundTargetRef {
                binding: anchor.clone(),
                target_id: target.id.clone(),
            };
            let advisory = advisory_absent_targets.contains(&target_ref);
            let conditional = ctx
                .index
                .conditional_target_to_artifact
                .contains_key(&target_ref);
            let resolution = resolutions.next().expect("one resolution per target");
            // A profile-specific guarantee is resolved only in profiles where
            // that guarantee applies. Structural selector and relation checks
            // above still run for every authored target.
            if !target_applies_to_profile(ctx.index, target) {
                continue;
            }
            match resolution {
                _ if !inventory_available => {}
                None if target.lifecycle == ArtifactTargetLifecycle::Absent && !advisory => {
                    push(
                        out,
                        "MITASE-TARGET-002",
                        "target is declared absent but still resolves in the workspace",
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
                Some(ArtifactResolution::Unresolved(failure))
                | Some(ArtifactResolution::Ambiguous(failure))
                    if target.lifecycle == ArtifactTargetLifecycle::Present
                        && !advisory
                        && !conditional =>
                {
                    push_resolution(
                        out,
                        "MITASE-TARGET-002",
                        &failure,
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                        &target_ref,
                        target
                            .claims
                            .iter()
                            .find_map(|claim| target_relation(&target_ref, claim)),
                    );
                }
                Some(ArtifactResolution::Unsupported(failure))
                    if target.lifecycle == ArtifactTargetLifecycle::Present
                        && !advisory
                        && expected =>
                {
                    push_resolution(
                        out,
                        "MITASE-TARGET-005",
                        &failure,
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                        &target_ref,
                        target
                            .claims
                            .iter()
                            .find_map(|claim| target_relation(&target_ref, claim)),
                    );
                }
                _ => {}
            }
        }
    }
    if !inventory_available {
        return;
    }
    for (anchor, binding) in &ctx.index.bindings {
        if binding.role != BindingRole::Verification {
            continue;
        }
        let mut assessed_claims = BTreeSet::new();
        for target in &binding.targets {
            let reference = BoundTargetRef {
                binding: anchor.clone(),
                target_id: target.id.clone(),
            };
            for claim in &target.claims {
                let TargetClaim::Verifies { proof } = claim else {
                    continue;
                };
                if !ctx.index.criterion_applies_to_profile(&proof.criterion) {
                    continue;
                }
                if !assessed_claims.insert((reference.clone(), proof.clone())) {
                    continue;
                }
                let Some(assessment) = proof_assessment.verification_claim(proof, &reference)
                else {
                    continue;
                };
                if assessment.status == VerificationAssessmentStatus::CatalogOnly {
                    continue;
                }
                if assessment.status == VerificationAssessmentStatus::Unknown {
                    continue;
                }
                if assessment.status == VerificationAssessmentStatus::Invalid {
                    if matches!(
                        assessment.reason,
                        Some(
                            VerificationAssessmentReason::TargetNotFound
                                | VerificationAssessmentReason::NotCurrentExactTarget
                                | VerificationAssessmentReason::CriterionNotFound
                                | VerificationAssessmentReason::ProofNotFound,
                        )
                    ) {
                        continue;
                    }
                    let rule = match assessment.reason {
                        Some(
                            VerificationAssessmentReason::MissingCriterionClaim
                            | VerificationAssessmentReason::MultipleCriterionClaims,
                        ) => "MITASE-VERIFICATION-001",
                        _ => "MITASE-VERIFICATION-002",
                    };
                    push(
                        out,
                        rule,
                        format!(
                            "verification target {reference} is invalid for {:?}: {:?}",
                            proof, assessment.reason
                        ),
                        target.path.to_string_lossy(),
                        Some(anchor.clone()),
                    );
                }
            }
        }
    }
    for obligation in proof_assessment.obligations.values() {
        let path = ctx
            .index
            .item_paths
            .get(&obligation.criterion.item)
            .and_then(|path| workspace_relative_display(path, &ctx.workspace.root))
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "workspace".into());
        if !obligation.has_implementation() {
            push_proof_diagnostic(
                ctx,
                out,
                "MITASE-PROOF-001",
                format!(
                    "current criterion {} has no exact implementation target",
                    obligation.criterion
                ),
                &path,
                obligation.criterion.clone(),
            );
        }
        for proof in &obligation.proofs {
            if let Some(issue) = proof.boundary_issue {
                let (rule, message) = match issue {
                    ProofBoundaryIssue::UnknownScopeApplicability => (
                        "MITASE-PROOF-005",
                        format!(
                            "proof {} has a boundary whose applicability is unknown",
                            proof.proof.id
                        ),
                    ),
                    ProofBoundaryIssue::ScopeOutsideCriterion => (
                        "MITASE-PROOF-004",
                        format!(
                            "proof {} scope is outside criterion {} implementation and contract boundaries",
                            proof.proof.id, obligation.criterion
                        ),
                    ),
                    ProofBoundaryIssue::UnresolvedScope => (
                        "MITASE-PROOF-004",
                        format!(
                            "proof {} scope does not resolve to a current exact boundary",
                            proof.proof.id
                        ),
                    ),
                    ProofBoundaryIssue::UnresolvedContractBoundary => (
                        "MITASE-PROOF-004",
                        format!(
                            "proof {} depends on a Contract boundary whose exact artifacts do not resolve",
                            proof.proof.id
                        ),
                    ),
                    ProofBoundaryIssue::AmbiguousContract => (
                        "MITASE-PROOF-004",
                        format!(
                            "proof {} cannot select one contract boundary for criterion {}",
                            proof.proof.id, obligation.criterion
                        ),
                    ),
                };
                push_proof_diagnostic(ctx, out, rule, message, &path, obligation.criterion.clone());
            }
            if let Some(other) = proof
                .duplicate_with
                .iter()
                .find(|other| proof.proof < **other)
            {
                push_proof_diagnostic(
                    ctx,
                    out,
                    "MITASE-PROOF-004",
                    format!(
                        "proofs {} and {} do not resolve to independent canonical boundaries",
                        proof.proof.id, other.id
                    ),
                    &path,
                    obligation.criterion.clone(),
                );
            }
            if !proof.unknown_claims.is_empty() {
                push_proof_diagnostic(
                    ctx,
                    out,
                    "MITASE-PROOF-005",
                    format!(
                        "proof {} has verification evidence whose applicability is unknown",
                        proof.proof.id
                    ),
                    &path,
                    obligation.criterion.clone(),
                );
            }
            if proof.owners.is_empty()
                && proof.invalid_claims.is_empty()
                && proof.unknown_claims.is_empty()
            {
                push_proof_diagnostic(
                    ctx,
                    out,
                    "MITASE-PROOF-002",
                    format!(
                        "proof {} has no valid test or trusted checker owner",
                        proof.proof.id
                    ),
                    &path,
                    obligation.criterion.clone(),
                );
            }
            if proof.owners.len() > 1 {
                let owners = proof
                    .owners
                    .iter()
                    .map(|owner| owner.identity.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                push_proof_diagnostic(
                    ctx,
                    out,
                    "MITASE-PROOF-003",
                    format!(
                        "proof {} has multiple distinct owners: {owners}",
                        proof.proof.id
                    ),
                    &path,
                    obligation.criterion.clone(),
                );
            }
        }
    }
}

fn changed_side_overlaps(changed_start: usize, changed_end: usize, target: (usize, usize)) -> bool {
    if changed_start == 0 && changed_end == 0 {
        return false;
    }
    let changed_end = normalize_end(changed_start, changed_end);
    let target_end = normalize_end(target.0, target.1);
    changed_start <= target_end && target.0 <= changed_end
}

fn normalize_end(start: usize, end: usize) -> usize {
    if end == 0 { start } else { end }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::SIMILARITY_THRESHOLD;
    use mitase_workspace::AuthoringMetrics;
    use std::fs;
    use std::process::Command;
    use tempfile::tempdir;

    fn fixture_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/acceptance/valid-web-app-v3")
            .canonicalize()
            .expect("fixture root")
    }

    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).expect("create dir");
        for entry in fs::read_dir(from).expect("read dir") {
            let entry = entry.expect("entry");
            let path = entry.path();
            let destination = to.join(entry.file_name());
            if entry.file_type().expect("file type").is_dir() {
                copy_dir(&path, &destination);
            } else {
                let contents = fs::read(&path).expect("read file");
                if let Ok(text) = String::from_utf8(contents.clone()) {
                    fs::write(&destination, text).expect("copy text file");
                } else {
                    fs::write(&destination, contents).expect("copy file");
                }
            }
        }
    }

    fn load_fixture_workspace() -> (tempfile::TempDir, SpecWorkspace, SpecIndex) {
        let tempdir = tempdir().expect("tempdir");
        copy_dir(&fixture_root(), tempdir.path());
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        (tempdir, workspace, index)
    }

    fn validate_loaded_workspace(
        workspace: &SpecWorkspace,
        index: &SpecIndex,
    ) -> WorkspaceValidationResult {
        validate(&ValidationContext {
            config: &workspace.config,
            workspace,
            index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        })
    }

    fn load_profile_comparison_fixture(planned: bool) -> (TempDir, SpecWorkspace, SpecIndex) {
        let tempdir = tempdir().expect("tempdir");
        copy_dir(&fixture_root(), tempdir.path());

        let config_path = tempdir.path().join("mitase.yaml");
        let mut config: serde_yaml::Value =
            serde_yaml::from_str(&fs::read_to_string(&config_path).expect("read config"))
                .expect("parse config");
        let profiles = config
            .get_mut("inventory")
            .and_then(serde_yaml::Value::as_mapping_mut)
            .and_then(|inventory| inventory.get_mut("profiles"))
            .and_then(serde_yaml::Value::as_sequence_mut)
            .expect("profile list");
        let mut alternate = profiles[0].clone();
        alternate["id"] = serde_yaml::Value::String("alternate".into());
        profiles.push(alternate);
        fs::write(
            &config_path,
            serde_yaml::to_string(&config).expect("serialize config"),
        )
        .expect("write config");

        let spec_path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&spec_path).expect("read specification");
        let statement =
            "    statement: Invalid credentials return a generic error and create no session.\n";
        let mut replacement = format!("{statement}    when: [alternate]\n");
        if planned {
            replacement.push_str("    status: planned\n");
        }
        assert!(source.contains(statement));
        fs::write(&spec_path, source.replace(statement, &replacement))
            .expect("write specification");

        set_active_profile(tempdir.path(), "alternate");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        (tempdir, workspace, index)
    }

    fn set_active_profile(root: &Path, profile: &str) {
        let config_path = root.join("mitase.yaml");
        let mut config: serde_yaml::Value =
            serde_yaml::from_str(&fs::read_to_string(&config_path).expect("read config"))
                .expect("parse config");
        let inventory = config
            .get_mut("inventory")
            .and_then(serde_yaml::Value::as_mapping_mut)
            .expect("inventory config");
        inventory.insert(
            serde_yaml::Value::String("active_profile".into()),
            serde_yaml::Value::String(profile.into()),
        );
        fs::write(
            config_path,
            serde_yaml::to_string(&config).expect("serialize config"),
        )
        .expect("write config");
    }

    #[test]
    fn strict_validation_checks_current_criteria_in_non_active_profiles() {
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
                "      providers: { declared: { roots: [] } }\n",
                "    - id: alternate\n",
                "      providers: { rust: { roots: [src/alternate.rs] } }\n",
                "validation:\n",
                "  preset: strict\n",
                "  limits: { max_ownership_scope_units: 64 }\n",
                "  changed: { require_owned_changes: true }\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("src/alternate.rs"),
            "pub fn alternate_behavior() {}\n",
        )
        .expect("alternate implementation");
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
        let index = workspace.index().expect("active index");
        let context = ValidationContext {
            config: &workspace.config,
            workspace: &workspace,
            index: &index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        };
        let strict = validate(&context);
        let criterion: SpecAnchor = "REQ-PROFILE-001#criterion.default".parse().unwrap();
        let alternate_index = workspace
            .for_inventory_profile("alternate")
            .expect("alternate profile")
            .index()
            .expect("alternate index");
        assert!(!index.criterion_is_current(&criterion));
        assert!(alternate_index.criterion_is_current(&criterion));
        assert!(
            strict
                .profiles
                .iter()
                .all(|profile| { profile.completeness == InventoryCompleteness::Complete })
        );
        assert!(strict.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-002"
                && diagnostic.message.contains("inventory profiles: alternate")
                && diagnostic.evidence.iter().any(|evidence| {
                    evidence.kind == "inventory-profile" && evidence.value == "alternate"
                })
        }));
        assert!(!strict.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-TARGET-002"
                && diagnostic.evidence.iter().any(|evidence| {
                    evidence.kind == "inventory-profile" && evidence.value == "default"
                })
        }));
        assert!(!strict.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-FEATURE-002"
                && diagnostic.evidence.iter().any(|evidence| {
                    evidence.kind == "inventory-profile" && evidence.value == "default"
                })
        }));

        fs::write(
            tempdir.path().join("mitase.yaml"),
            fs::read_to_string(tempdir.path().join("mitase.yaml"))
                .expect("read strict config")
                .replace("preset: strict", "preset: standard"),
        )
        .expect("set standard preset");
        let standard_workspace = SpecWorkspace::load(tempdir.path()).expect("standard workspace");
        let standard_index = standard_workspace.index().expect("standard index");
        let standard_context = ValidationContext {
            config: &standard_workspace.config,
            workspace: &standard_workspace,
            index: &standard_index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        };
        let standard = validate(&standard_context);
        assert_eq!(strict.profiles, standard.profiles);
        assert!(standard.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-002"
                && diagnostic.severity == Severity::Warning
                && diagnostic.message.contains("inventory profiles: alternate")
        }));
    }

    #[test]
    fn pr_report_exposes_profile_proof_regressions_and_incomplete_inventory() {
        let (_base_dir, base_workspace, base_index) = load_profile_comparison_fixture(false);
        let (_head_dir, head_workspace, head_index) = load_profile_comparison_fixture(true);
        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );

        assert_eq!(
            report.contract_version,
            pr_context::PR_CONTEXT_REPORT_VERSION
        );
        let change = report
            .profile_proof_changes
            .iter()
            .find(|change| {
                change.profile == "alternate"
                    && change.criterion == "REQ-AUTH-001#criterion.default"
            })
            .expect("profile-specific criterion transition");
        assert_eq!(change.before, pr_context::ProfileProofState::Owned);
        assert_eq!(change.after, pr_context::ProfileProofState::Planned);
        assert!(change.regression);
        assert!(change.proof_identities_changed);
        assert!(
            change
                .before_proofs
                .as_ref()
                .is_some_and(|proofs| { proofs.len() == 1 && proofs[0].owners.len() == 1 })
        );
        assert!(change.after_proofs.as_ref().is_some_and(Vec::is_empty));
        assert!(report.inventory_profiles.iter().any(|profile| {
            profile.profile == "alternate" && profile.base.is_some() && profile.head.is_some()
        }));
        assert!(!report.head_inventory_is_partial());
        let gate = crate::pr_context::assess_pr_gate(&report);
        assert_eq!(gate.outcome, crate::pr_context::PrGateOutcome::Fail);
        assert!(gate.regressions.iter().any(|finding| {
            finding.code == "proof-regressed"
                && finding.profile.as_deref() == Some("alternate")
                && finding.subject == "REQ-AUTH-001#criterion.default"
        }));

        let (owner_loss_dir, _, _) = load_profile_comparison_fixture(false);
        let owner_loss_spec = owner_loss_dir.path().join("spec/specification.yaml");
        let owner_loss_source = fs::read_to_string(&owner_loss_spec).expect("read owner-loss spec");
        let owner_line = "    verifies: tests/login.rs#test=invalid_credentials\n";
        assert!(owner_loss_source.contains(owner_line));
        fs::write(&owner_loss_spec, owner_loss_source.replace(owner_line, ""))
            .expect("remove proof owner");
        let owner_loss_workspace =
            SpecWorkspace::load(owner_loss_dir.path()).expect("owner-loss workspace");
        let owner_loss_index = owner_loss_workspace.index().expect("owner-loss index");
        let owner_loss_report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &owner_loss_workspace,
                index: &owner_loss_index,
            },
            &[],
            &[],
            None,
        );
        let owner_loss = owner_loss_report
            .profile_proof_changes
            .iter()
            .find(|change| {
                change.profile == "alternate"
                    && change.criterion == "REQ-AUTH-001#criterion.default"
            })
            .expect("owner-loss transition");
        assert_eq!(
            owner_loss.after,
            pr_context::ProfileProofState::MissingOwner
        );
        assert!(
            crate::pr_context::assess_pr_gate(&owner_loss_report)
                .regressions
                .iter()
                .any(|finding| finding.code == "proof-regressed")
        );

        let unavailable_base_report = crate::pr_context::build_pr_context_report(
            None,
            "legacy-base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            Some("legacy base has no semantic snapshot"),
        );
        let unavailable_base_gate = crate::pr_context::assess_pr_gate(&unavailable_base_report);
        assert_eq!(
            unavailable_base_gate.outcome,
            crate::pr_context::PrGateOutcome::Incomplete
        );
        assert!(
            unavailable_base_gate
                .incomplete
                .iter()
                .any(|finding| finding.code == "base-unavailable")
        );

        let mut fewer_boundaries = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        fewer_boundaries
            .profile_proof_changes
            .push(crate::pr_context::ProfileProofChange {
                profile: "default".into(),
                criterion: "REQ-AUTH-001#criterion.default".into(),
                before: crate::pr_context::ProfileProofState::Owned,
                after: crate::pr_context::ProfileProofState::Owned,
                regression: false,
                proof_identities_changed: true,
                before_implementations: Some(vec![]),
                after_implementations: Some(vec![]),
                before_proofs: Some(vec![
                    crate::pr_context::ProfileProofIdentity {
                        boundary: Some("artifact:src/auth.rs::authenticate".into()),
                        boundary_issue: None,
                        owners: vec!["rust:tests/auth.rs::test::authentication".into()],
                    },
                    crate::pr_context::ProfileProofIdentity {
                        boundary: Some("artifact:src/session.rs::create".into()),
                        boundary_issue: None,
                        owners: vec!["rust:tests/session.rs::test::session".into()],
                    },
                ]),
                after_proofs: Some(vec![crate::pr_context::ProfileProofIdentity {
                    boundary: Some("artifact:src/auth.rs::authenticate".into()),
                    boundary_issue: None,
                    owners: vec!["rust:tests/auth.rs::test::authentication".into()],
                }]),
            });
        let fewer_boundaries_gate = crate::pr_context::assess_pr_gate(&fewer_boundaries);
        assert_eq!(
            fewer_boundaries_gate.outcome,
            crate::pr_context::PrGateOutcome::Fail
        );
        assert!(
            fewer_boundaries_gate
                .regressions
                .iter()
                .any(|finding| finding.code == "proof-boundary-removed")
        );

        let (inapplicable_dir, _, _) = load_profile_comparison_fixture(false);
        let spec_path = inapplicable_dir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&spec_path).expect("read applicability fixture");
        fs::write(
            &spec_path,
            source.replace("when: [alternate]", "when: [default]"),
        )
        .expect("move criterion to another profile");
        let inapplicable_workspace =
            SpecWorkspace::load(inapplicable_dir.path()).expect("inapplicable workspace");
        let inapplicable_index = inapplicable_workspace.index().expect("head index");
        let inapplicable_report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &inapplicable_workspace,
                index: &inapplicable_index,
            },
            &[],
            &[],
            None,
        );
        let transition = inapplicable_report
            .profile_proof_changes
            .iter()
            .find(|change| {
                change.profile == "alternate"
                    && change.criterion == "REQ-AUTH-001#criterion.default"
            })
            .expect("profile applicability transition");
        assert_eq!(transition.before, pr_context::ProfileProofState::Owned);
        assert_eq!(
            transition.after,
            pr_context::ProfileProofState::Inapplicable
        );
        assert!(transition.regression);
        assert_eq!(
            crate::pr_context::assess_pr_gate(&inapplicable_report).outcome,
            crate::pr_context::PrGateOutcome::Fail
        );

        let (_partial_dir, partial_workspace, mut partial_index) =
            load_profile_comparison_fixture(false);
        let criterion: SpecAnchor = "REQ-AUTH-001#criterion.default".parse().unwrap();
        let implementation_refs = partial_index
            .all_criteria_to_implementation_targets
            .get(&criterion)
            .cloned()
            .expect("auth criterion implementation refs");
        assert!(!implementation_refs.is_empty());
        partial_index
            .criteria_to_implementation_targets
            .remove(&criterion);
        for target in implementation_refs {
            partial_index.target_to_artifact.remove(&target);
        }
        partial_index
            .inventory_scopes
            .push(InventoryScopeAssessment {
                provider: "vitest".into(),
                scope: RepoPath::new("tests/vitest.config.ts").unwrap(),
                root: None,
                status: mitase_inventory::InventoryScopeStatus::Partial,
            });
        let partial_assessment = ProofAssessment::evaluate(&partial_index);
        let partial_report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &partial_workspace,
                index: &partial_index,
            },
            &[],
            &[],
            None,
        );
        assert_eq!(
            partial_assessment
                .obligation(&criterion)
                .unwrap()
                .implementations
                .len(),
            0
        );
        let transition = partial_report
            .profile_proof_changes
            .iter()
            .find(|change| {
                change.profile == "alternate" && change.criterion == criterion.to_string()
            })
            .expect("partial inventory transition");
        assert_eq!(transition.before, pr_context::ProfileProofState::Owned);
        assert_eq!(
            transition.after,
            pr_context::ProfileProofState::IncompleteInventory
        );
        assert!(!transition.regression);
        assert!(partial_report.head_inventory_is_partial());
        assert!(partial_report.inventory_profiles.iter().any(|profile| {
            profile.profile == "alternate"
                && profile
                    .head
                    .as_ref()
                    .is_some_and(|head| head.completeness == InventoryCompleteness::Partial)
        }));
        assert_eq!(
            crate::pr_context::assess_pr_gate(&partial_report).outcome,
            crate::pr_context::PrGateOutcome::Incomplete
        );

        let mut partial_base_index = base_index.clone();
        partial_base_index
            .inventory_scopes
            .push(InventoryScopeAssessment {
                provider: "vitest".into(),
                scope: RepoPath::new("tests/vitest.config.ts").unwrap(),
                root: None,
                status: mitase_inventory::InventoryScopeStatus::Partial,
            });
        let partial_base_report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &partial_base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let partial_base_gate = crate::pr_context::assess_pr_gate(&partial_base_report);
        assert_eq!(
            partial_base_gate.outcome,
            crate::pr_context::PrGateOutcome::Incomplete
        );
        assert!(partial_base_gate.incomplete.iter().any(|finding| {
            finding.code == "inventory-scope-incomplete" && finding.subject.starts_with("base:")
        }));
        let mut missing_head_assessment = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let default_profile = missing_head_assessment
            .inventory_profiles
            .iter_mut()
            .find(|profile| profile.profile == "default")
            .expect("default profile comparison");
        default_profile.head = None;
        let missing_head_gate = crate::pr_context::assess_pr_gate(&missing_head_assessment);
        assert_eq!(
            missing_head_gate.outcome,
            crate::pr_context::PrGateOutcome::Incomplete
        );
        assert!(missing_head_gate.incomplete.iter().any(|finding| {
            finding.code == "inventory-profile-unavailable"
                && finding.profile.as_deref() == Some("default")
                && finding.subject == "head"
        }));
        for side in ["base", "head"] {
            for status in [
                mitase_inventory::InventoryScopeStatus::SelectedOnly,
                mitase_inventory::InventoryScopeStatus::Missing,
                mitase_inventory::InventoryScopeStatus::Unknown,
            ] {
                let mut incomplete_scope_report = crate::pr_context::build_pr_context_report(
                    Some(crate::pr_context::PrContextSide {
                        revision: "base",
                        workspace: &base_workspace,
                        index: &base_index,
                    }),
                    "base",
                    crate::pr_context::PrContextSide {
                        revision: "head",
                        workspace: &head_workspace,
                        index: &head_index,
                    },
                    &[],
                    &[],
                    None,
                );
                let profile = incomplete_scope_report
                    .inventory_profiles
                    .iter_mut()
                    .find(|profile| profile.profile == "default")
                    .expect("default profile comparison");
                let assessment = if side == "base" {
                    profile.base.as_mut()
                } else {
                    profile.head.as_mut()
                }
                .expect("profile inventory assessment");
                assessment.scopes.push(InventoryScopeAssessment {
                    provider: "external-runner".into(),
                    scope: RepoPath::new("tests/runner.config.ts").unwrap(),
                    root: Some(RepoPath::new("tests").unwrap()),
                    status,
                });
                let gate = crate::pr_context::assess_pr_gate(&incomplete_scope_report);
                assert_eq!(gate.outcome, crate::pr_context::PrGateOutcome::Incomplete);
                assert!(gate.incomplete.iter().any(|finding| {
                    finding.code == "inventory-scope-incomplete"
                        && finding.subject.starts_with(&format!("{side}:"))
                }));
            }
        }
        assert_pr_gate_accepts_a_new_complete_profile_without_a_base_counterpart();
        assert_pr_gate_rejects_a_removed_profile();
        assert_pr_gate_rejects_a_lost_implementation_link();
    }

    #[test]
    fn pr_report_keeps_unresolved_proof_scope_unknown_in_partial_inventory() {
        let proof_entries = concat!(
            "          local:\n",
            "            scope: spec:FEAT-TEST-001#target.implementation\n",
            "            verifies: tests/proof.rs#test=proof\n",
            "          remote:\n",
            "            scope: spec:FEAT-TEST-001#target.remote\n",
            "            verifies: tests/proof.rs#test=proof\n",
        );
        let proof_source = "#[test]\nfn proof() { assert!(true); }\n";
        let (_base_dir, base_workspace, base_index, _) =
            split_verification_fixture_with_second_target(
                proof_entries,
                proof_source,
                "remote",
                "src/lib.rs",
                "remote_implementation",
            );
        let (_head_dir, head_workspace, mut head_index, _) =
            split_verification_fixture_with_second_target(
                proof_entries,
                proof_source,
                "remote",
                "src/lib.rs",
                "remote_implementation",
            );

        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let scope = head_index
            .all_criteria_to_implementation_targets
            .get(&criterion)
            .unwrap()
            .iter()
            .find(|target| target.to_string().contains("target.remote"))
            .expect("explicit proof scope is an implementation target")
            .clone();
        head_index
            .target_to_artifact
            .remove(&scope)
            .expect("partial inventory omits the scoped implementation identity");
        head_index.inventory_scopes.push(InventoryScopeAssessment {
            provider: "external-runner".into(),
            scope: RepoPath::new("tests/runner.config.ts").unwrap(),
            root: Some(RepoPath::new("tests").unwrap()),
            status: mitase_inventory::InventoryScopeStatus::Partial,
        });

        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let change = report
            .profile_proof_changes
            .iter()
            .find(|change| change.profile == "default" && change.criterion == criterion.to_string())
            .expect("criterion comparison exists for the partial profile");
        assert_eq!(change.before, crate::pr_context::ProfileProofState::Owned);
        assert_eq!(
            change.after,
            crate::pr_context::ProfileProofState::IncompleteInventory
        );
        assert!(!change.regression);
        assert!(report.head_inventory_is_partial());
    }

    #[test]
    fn pr_report_keeps_conditional_proof_scope_unknown_without_implementations() {
        let proof_entries = concat!(
            "          local:\n",
            "            scope: spec:FEAT-TEST-001#target.implementation\n",
            "            verifies: tests/proof.rs#test=proof\n",
            "          remote:\n",
            "            scope: spec:FEAT-TEST-001#target.remote\n",
            "            verifies: tests/proof.rs#test=proof\n",
        );
        let proof_source = "#[test]\nfn proof() { assert!(true); }\n";
        let (_base_dir, base_workspace, base_index, _) =
            split_verification_fixture_with_second_target(
                proof_entries,
                proof_source,
                "remote",
                "src/lib.rs",
                "remote_implementation",
            );
        let (_head_dir, head_workspace, mut head_index, _) =
            split_verification_fixture_with_second_target(
                proof_entries,
                proof_source,
                "remote",
                "src/lib.rs",
                "remote_implementation",
            );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let implementation_refs = head_index
            .criteria_to_implementation_targets
            .remove(&criterion)
            .expect("resolved implementation refs");
        for target in implementation_refs {
            let identity = head_index
                .target_to_artifact
                .remove(&target)
                .expect("conditional implementation identity");
            head_index
                .conditional_target_to_artifact
                .insert(target, identity);
        }

        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let change = report
            .profile_proof_changes
            .iter()
            .find(|change| change.profile == "default" && change.criterion == criterion.to_string())
            .expect("criterion comparison exists for the profile");
        assert_eq!(change.before, crate::pr_context::ProfileProofState::Owned);
        assert_eq!(change.after, crate::pr_context::ProfileProofState::Unknown);
        assert!(!change.regression);
        assert!(!report.head_inventory_is_partial());
    }

    #[test]
    fn pr_report_keeps_deterministic_boundary_errors_invalid_without_implementations() {
        let proof_entries = concat!(
            "          local:\n",
            "            scope: spec:FEAT-TEST-001#target.implementation\n",
            "            verifies: tests/proof.rs#test=proof\n",
            "          remote:\n",
            "            scope: spec:FEAT-TEST-001#target.remote\n",
            "            verifies: tests/proof.rs#test=proof\n",
        );
        let proof_source = "#[test]\nfn proof() { assert!(true); }\n";
        let (base_dir, _, _, _) = split_verification_fixture_with_second_target(
            proof_entries,
            proof_source,
            "remote",
            "src/lib.rs",
            "remote_implementation",
        );
        let (head_dir, _, _, _) = split_verification_fixture_with_second_target(
            proof_entries,
            proof_source,
            "remote",
            "src/lib.rs",
            "remote_implementation",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();

        for directory in [&base_dir, &head_dir] {
            let source_path = directory.path().join("src/lib.rs");
            let mut source = fs::read_to_string(&source_path).expect("read implementations");
            source.push_str("pub fn outside_criterion() {}\n");
            fs::write(source_path, source).expect("add exact out-of-scope artifact");

            let spec_path = directory.path().join("spec/specification.yaml");
            let spec = fs::read_to_string(&spec_path).expect("read specification");
            fs::write(
                spec_path,
                spec.replace(
                    "      remote: src/lib.rs#symbol=remote_implementation\n",
                    "      remote: src/lib.rs#symbol=remote_implementation\n      outside: src/lib.rs#symbol=outside_criterion\n",
                ),
            )
            .expect("add exact out-of-scope target");
        }
        let base_workspace = SpecWorkspace::load(base_dir.path()).expect("base workspace");
        let base_index = base_workspace.index().expect("base index");
        let head_workspace = SpecWorkspace::load(head_dir.path()).expect("head workspace");
        let mut head_index = head_workspace.index().expect("head index");
        let implementation_refs = head_index
            .all_criteria_to_implementation_targets
            .get(&criterion)
            .cloned()
            .expect("criterion implementation refs");
        let outside_scope = head_index
            .target_to_artifact
            .keys()
            .find(|target| target.target_id.0 == "outside")
            .cloned()
            .expect("exact target outside the criterion");
        head_index
            .criteria_to_implementation_targets
            .remove(&criterion)
            .expect("resolved implementation refs");
        for target in &implementation_refs {
            head_index.target_to_artifact.remove(target);
        }
        let Some(AnchorValue::Criterion(criterion_value)) = head_index.anchors.get_mut(&criterion)
        else {
            panic!("criterion anchor");
        };
        let remote_proof = criterion_value
            .proofs
            .iter_mut()
            .find(|proof| proof.id.0 == "remote")
            .expect("remote proof");
        remote_proof.scope = Some(outside_scope.clone());
        head_index.inventory_scopes.push(InventoryScopeAssessment {
            provider: "external-runner".into(),
            scope: RepoPath::new("tests/runner.config.ts").unwrap(),
            root: Some(RepoPath::new("tests").unwrap()),
            status: mitase_inventory::InventoryScopeStatus::Partial,
        });

        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let change = report
            .profile_proof_changes
            .iter()
            .find(|change| change.profile == "default" && change.criterion == criterion.to_string())
            .expect("criterion comparison exists for the partial profile");
        assert_eq!(change.before, crate::pr_context::ProfileProofState::Owned);
        assert_eq!(
            change.after,
            crate::pr_context::ProfileProofState::InvalidBoundary
        );
        assert!(change.regression);
        assert!(report.head_inventory_is_partial());
    }

    #[test]
    fn pr_report_keeps_owned_to_owned_owner_replacement_visible() {
        let (_base_dir, base_workspace, base_index) = load_profile_comparison_fixture(false);
        let (head_dir, _, _) = load_profile_comparison_fixture(false);
        let spec_path = head_dir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&spec_path).expect("read head specification");
        assert!(source.contains("tests/login.rs#test=invalid_credentials"));
        fs::write(
            &spec_path,
            source.replace(
                "tests/login.rs#test=invalid_credentials",
                "tests/login.rs#test=alternate_invalid_credentials",
            ),
        )
        .expect("replace declared owner");
        let tests_path = head_dir.path().join("tests/login.rs");
        let tests = fs::read_to_string(&tests_path).expect("read native tests");
        fs::write(
            &tests_path,
            format!("{tests}\n#[test] fn alternate_invalid_credentials() {{ assert!(true); }}\n"),
        )
        .expect("add replacement native test");
        let head_workspace = SpecWorkspace::load(head_dir.path()).expect("head workspace");
        let head_index = head_workspace.index().expect("head index");
        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let change = report
            .profile_proof_changes
            .iter()
            .find(|change| {
                change.profile == "alternate"
                    && change.criterion == "REQ-AUTH-001#criterion.default"
            })
            .expect("owner replacement stays visible in the PR report");
        assert_eq!(change.before, pr_context::ProfileProofState::Owned);
        assert_eq!(change.after, pr_context::ProfileProofState::Owned);
        assert!(change.proof_identities_changed);
        let before = &change.before_proofs.as_ref().unwrap()[0].owners[0];
        let after = &change.after_proofs.as_ref().unwrap()[0].owners[0];
        assert_ne!(before, after);
        let gate = crate::pr_context::assess_pr_gate(&report);
        assert_eq!(gate.outcome, crate::pr_context::PrGateOutcome::Pass);
        assert!(gate.review_required.iter().any(|finding| {
            finding.code == "proof-identity-changed"
                && finding.subject == "REQ-AUTH-001#criterion.default"
        }));
    }

    fn assert_pr_gate_accepts_a_new_complete_profile_without_a_base_counterpart() {
        let (_base_dir, base_workspace, base_index) = load_profile_comparison_fixture(false);
        let (head_dir, _, _) = load_profile_comparison_fixture(false);
        let config_path = head_dir.path().join("mitase.yaml");
        let mut config: serde_yaml::Value =
            serde_yaml::from_str(&fs::read_to_string(&config_path).expect("read config"))
                .expect("parse config");
        let profiles = config["inventory"]["profiles"]
            .as_sequence_mut()
            .expect("configured profiles");
        let mut added = profiles[0].clone();
        added["id"] = serde_yaml::Value::String("added-profile".into());
        profiles.push(added);
        fs::write(
            &config_path,
            serde_yaml::to_string(&config).expect("serialize config"),
        )
        .expect("write config");
        let head_workspace = SpecWorkspace::load(head_dir.path()).expect("head workspace");
        let head_index = head_workspace.index().expect("head index");
        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        assert!(report.scope_changes.iter().any(|change| {
            change.kind == "profile-added"
                && change.profile.as_deref() == Some("added-profile")
                && change.impact == pr_context::ScopeChangeImpact::Expanded
        }));
        let gate = crate::pr_context::assess_pr_gate(&report);
        assert_eq!(gate.outcome, crate::pr_context::PrGateOutcome::Pass);
        assert!(gate.incomplete.is_empty());
        assert!(gate.regressions.is_empty());
    }

    fn assert_pr_gate_rejects_a_removed_profile() {
        let (_base_dir, base_workspace, base_index) = load_profile_comparison_fixture(false);
        let (head_dir, _, _) = load_profile_comparison_fixture(false);
        let config_path = head_dir.path().join("mitase.yaml");
        let mut config: serde_yaml::Value =
            serde_yaml::from_str(&fs::read_to_string(&config_path).expect("read config"))
                .expect("parse config");
        let profiles = config["inventory"]["profiles"]
            .as_sequence_mut()
            .expect("configured profiles");
        profiles.retain(|profile| profile["id"].as_str() != Some("alternate"));
        config["inventory"]["active_profile"] = serde_yaml::Value::String("default".into());
        fs::write(
            &config_path,
            serde_yaml::to_string(&config).expect("serialize config"),
        )
        .expect("write config");
        let spec_path = head_dir.path().join("spec/specification.yaml");
        let spec = fs::read_to_string(&spec_path).expect("read specification");
        fs::write(
            &spec_path,
            spec.replace("when: [alternate]", "when: [default]"),
        )
        .expect("move profile-specific requirement before removing its profile");
        let head_workspace = SpecWorkspace::load(head_dir.path()).expect("head workspace");
        let head_index = head_workspace.index().expect("head index");
        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        assert!(report.scope_changes.iter().any(|change| {
            change.kind == "profile-removed"
                && change.profile.as_deref() == Some("alternate")
                && change.impact == pr_context::ScopeChangeImpact::Reduced
        }));
        assert_eq!(
            crate::pr_context::assess_pr_gate(&report).outcome,
            crate::pr_context::PrGateOutcome::Fail
        );
    }

    fn assert_pr_gate_rejects_a_lost_implementation_link() {
        let (base_dir, _, _) = load_profile_comparison_fixture(false);
        let (head_dir, _, _) = load_profile_comparison_fixture(false);
        for directory in [&base_dir, &head_dir] {
            let spec_path = directory.path().join("spec/specification.yaml");
            let spec = fs::read_to_string(&spec_path).expect("read specification");
            let spec = spec.replace("    contract: spec:FEAT-AUTH-001#contract.login-http\n", "");
            fs::write(spec_path, spec).expect("use the implicit Criterion boundary");
        }
        let base_workspace = SpecWorkspace::load(base_dir.path()).expect("base workspace");
        let base_index = base_workspace.index().expect("base index");

        let head_spec_path = head_dir.path().join("spec/specification.yaml");
        let head_spec = fs::read_to_string(&head_spec_path).expect("read head specification");
        let implementation_link = "      - spec:FEAT-AUTH-001#target.submit\n";
        assert!(head_spec.contains(implementation_link));
        fs::write(&head_spec_path, head_spec.replace(implementation_link, ""))
            .expect("remove one of two implementation links");
        let head_workspace = SpecWorkspace::load(head_dir.path()).expect("head workspace");
        let head_index = head_workspace.index().expect("head index");
        let criterion: SpecAnchor = "REQ-AUTH-001#criterion.default".parse().unwrap();
        let mut report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        let change = report
            .profile_proof_changes
            .iter()
            .find(|change| {
                change.profile == "alternate" && change.criterion == criterion.to_string()
            })
            .expect("implementation identity comparison");
        assert_eq!(change.before, pr_context::ProfileProofState::Owned);
        assert_eq!(change.after, pr_context::ProfileProofState::Owned);
        assert!(!change.regression);
        assert_eq!(change.before_implementations.as_ref().unwrap().len(), 2);
        assert_eq!(change.after_implementations.as_ref().unwrap().len(), 1);
        let gate = crate::pr_context::assess_pr_gate(&report);
        assert_eq!(gate.outcome, crate::pr_context::PrGateOutcome::Fail);
        assert!(gate.regressions.iter().any(|finding| {
            finding.code == "implementation-link-removed"
                && finding.subject == criterion.to_string()
        }));
        let profile = report
            .inventory_profiles
            .iter_mut()
            .find(|profile| profile.profile == "alternate")
            .expect("alternate profile comparison");
        let base_inventory = profile.base.as_mut().expect("base inventory");
        base_inventory.completeness = InventoryCompleteness::Partial;
        base_inventory.scopes.push(InventoryScopeAssessment {
            provider: "external-runner".into(),
            scope: RepoPath::new("tests/runner.config.ts").unwrap(),
            root: Some(RepoPath::new("tests").unwrap()),
            status: mitase_inventory::InventoryScopeStatus::Partial,
        });
        let incomplete_gate = crate::pr_context::assess_pr_gate(&report);
        assert_eq!(
            incomplete_gate.outcome,
            crate::pr_context::PrGateOutcome::Incomplete
        );
        assert!(
            !incomplete_gate
                .regressions
                .iter()
                .any(|finding| finding.code == "implementation-link-removed")
        );
    }

    #[test]
    fn pr_report_shows_effective_scope_and_gate_reductions() {
        let (_base_dir, base_workspace, base_index) = load_profile_comparison_fixture(false);
        let (head_dir, _, _) = load_profile_comparison_fixture(false);
        fs::write(
            head_dir.path().join("api/unowned.rs"),
            "pub fn independently_discovered() {}\n",
        )
        .expect("write unowned implementation artifact");
        let config_path = head_dir.path().join("mitase.yaml");
        let source = fs::read_to_string(&config_path).expect("read config");
        let mut config: serde_yaml::Value = serde_yaml::from_str(&source).expect("parse config");
        config["workspace"]["excludes"] =
            serde_yaml::Value::Sequence(vec![serde_yaml::Value::String("api/unowned.rs".into())]);
        config["validation"]["rules"]["MITASE-TEST-001"] = serde_yaml::Value::String("info".into());
        config["validation"]["changed"]["require_owned_changes"] = serde_yaml::Value::Bool(false);
        config["inventory"]["profiles"][0]["providers"]["openapi"]["roots"] =
            serde_yaml::Value::Sequence(vec![]);
        fs::write(
            &config_path,
            serde_yaml::to_string(&config).expect("serialize config"),
        )
        .expect("write config");
        let head_workspace = SpecWorkspace::load(head_dir.path()).expect("head workspace");
        let head_index = head_workspace.index().expect("head index");
        let report = crate::pr_context::build_pr_context_report(
            Some(crate::pr_context::PrContextSide {
                revision: "base",
                workspace: &base_workspace,
                index: &base_index,
            }),
            "base",
            crate::pr_context::PrContextSide {
                revision: "head",
                workspace: &head_workspace,
                index: &head_index,
            },
            &[],
            &[],
            None,
        );
        assert!(report.scope_changes.iter().any(|change| {
            change.kind == "exclude-added"
                && change.subject == "api/unowned.rs"
                && change.impact == pr_context::ScopeChangeImpact::Reduced
        }));
        assert!(report.scope_changes.iter().any(|change| {
            change.kind == "validation-rule-severity"
                && change.subject == "MITASE-TEST-001"
                && change.before.as_deref() == Some("warning")
                && change.after.as_deref() == Some("info")
                && change.impact == pr_context::ScopeChangeImpact::Reduced
        }));
        assert!(report.scope_changes.iter().any(|change| {
            change.kind == "validation-change-ownership"
                && change.subject == "validation.changed.require_owned_changes"
                && change.before.as_deref() == Some("true")
                && change.after.as_deref() == Some("false")
                && change.impact == pr_context::ScopeChangeImpact::Reduced
        }));
        assert!(report.scope_changes.iter().any(|change| {
            change.kind == "inventory-provider-roots"
                && change.profile.as_deref() == Some("default")
                && change.subject == "openapi"
                && change.impact == pr_context::ScopeChangeImpact::Reduced
        }));
        let gate = crate::pr_context::assess_pr_gate(&report);
        assert_eq!(gate.outcome, crate::pr_context::PrGateOutcome::Fail);
        assert!(
            gate.regressions
                .iter()
                .any(|finding| { finding.subject == "validation-rule-severity:MITASE-TEST-001" })
        );
    }

    #[test]
    fn incomplete_inventory_has_one_primary_error_without_resolution_cascades() {
        let (tempdir, _, _) = load_fixture_workspace();
        fs::write(
            tempdir.path().join("web/unsupported.ts"),
            "export const broken: = 1;\n",
        )
        .expect("write malformed TypeScript source");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        assert!(index.inventory_error.is_some());

        let result = validate_loaded_workspace(&workspace, &index);
        let codes = result
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.rule_id.as_str())
            .collect::<BTreeSet<_>>();
        assert!(
            codes.contains("MITASE-INVENTORY-001"),
            "{:#?}",
            result.diagnostics
        );
        assert!(
            !codes.contains("MITASE-INVENTORY-002"),
            "a failed inventory must not also report scope completeness:\n{:#?}",
            result.diagnostics
        );
        assert!(
            !codes.contains("MITASE-TARGET-002"),
            "{:#?}",
            result.diagnostics
        );
        assert!(
            !codes.contains("MITASE-PROOF-001"),
            "{:#?}",
            result.diagnostics
        );
        assert!(
            !codes.contains("MITASE-PROOF-002"),
            "{:#?}",
            result.diagnostics
        );
    }

    #[test]
    fn every_incomplete_runner_scope_state_fails_strict_without_changing_assessment() {
        let (_tempdir, workspace, base_index) = load_fixture_workspace();
        assert!(base_index.inventory_error.is_none());
        let statuses = [
            InventoryScopeStatus::Complete,
            InventoryScopeStatus::SelectedOnly,
            InventoryScopeStatus::Partial,
            InventoryScopeStatus::Missing,
            InventoryScopeStatus::Unknown,
        ];
        for status in statuses {
            let mut index = base_index.clone();
            index.inventory_scopes = vec![InventoryScopeAssessment {
                provider: "vitest".into(),
                scope: RepoPath::new("web/vitest.config.ts").unwrap(),
                root: Some(RepoPath::new("web").unwrap()),
                status,
            }];
            let strict = validate_loaded_workspace(&workspace, &index);
            let mut standard_config = workspace.config.clone();
            standard_config.validation.preset = ValidationPreset::Standard;
            let standard = validate(&ValidationContext {
                config: &standard_config,
                workspace: &workspace,
                index: &index,
                changed_files: None,
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });
            assert_eq!(strict.profiles, standard.profiles);

            let strict_finding = strict
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-INVENTORY-002");
            let standard_finding = standard
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-INVENTORY-002");
            if status == InventoryScopeStatus::Complete {
                assert!(strict_finding.is_none());
                assert!(standard_finding.is_none());
            } else {
                assert_eq!(
                    strict_finding.map(|diagnostic| diagnostic.severity),
                    Some(Severity::Error),
                    "strict status {status:?}"
                );
                assert_eq!(
                    standard_finding.map(|diagnostic| diagnostic.severity),
                    Some(Severity::Warning),
                    "standard status {status:?}"
                );
            }
        }
    }

    #[test]
    fn authoring_line_limit_is_a_fixed_graph_error_in_both_presets() {
        let (_tempdir, mut workspace, _) = load_fixture_workspace();
        let index = workspace.index().expect("index");
        let Some((first, rest)) = workspace.documents.split_first_mut() else {
            panic!("fixture should contain authoring documents");
        };
        first.authoring_metrics = AuthoringMetrics { nonblank_lines: 2 };
        for loaded in rest {
            loaded.authoring_metrics = AuthoringMetrics { nonblank_lines: 1 };
        }
        workspace
            .config
            .validation
            .authoring
            .limits
            .max_nonblank_lines = 1;

        let mut observed_ids = Vec::new();
        for preset in [ValidationPreset::Standard, ValidationPreset::Strict] {
            let mut config = workspace.config.clone();
            config.validation.preset = preset;
            let result = validate(&ValidationContext {
                config: &config,
                workspace: &workspace,
                index: &index,
                changed_files: None,
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });
            let diagnostics = result
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.rule_id.starts_with("MITASE-AUTHORING-00"))
                .collect::<Vec<_>>();
            assert_eq!(
                diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.rule_id.as_str())
                    .collect::<Vec<_>>(),
                ["MITASE-AUTHORING-005"]
            );
            observed_ids.push(
                diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.rule_id.clone())
                    .collect::<Vec<_>>(),
            );
            for diagnostic in diagnostics {
                assert_eq!(diagnostic.phase, ValidationPhase::Graph);
                assert_eq!(
                    diagnostic
                        .evidence
                        .iter()
                        .map(|evidence| (evidence.kind.as_str(), evidence.value.as_str()))
                        .collect::<Vec<_>>(),
                    [("actual", "2"), ("configured-limit", "1")]
                );
                assert!(diagnostic.help.as_deref().unwrap().contains("mitase.yaml"));
            }
        }
        assert_eq!(observed_ids[0], observed_ids[1]);

        workspace
            .config
            .validation
            .authoring
            .limits
            .max_nonblank_lines = 2;
        let relaxed = validate_loaded_workspace(&workspace, &index);
        assert!(
            !relaxed
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.rule_id == "MITASE-AUTHORING-005" })
        );
    }

    #[test]
    fn unspecified_rule_level_does_not_require_enforcement_evidence() {
        let (tempdir, _, _) = load_fixture_workspace();
        let policy_path = tempdir.path().join("spec/specification.yaml");
        let policy = fs::read_to_string(&policy_path)
            .expect("policy fixture")
            .replace("level: must", "level: unspecified");
        fs::write(policy_path, policy).expect("updated policy fixture");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(
            result
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.rule_id != "MITASE-POLICY-003"),
            "unspecified rules must not be treated as must rules: {:?}",
            result.diagnostics
        );
    }

    fn verification_fixture(
        feature_status: &str,
        acceptance_verifications: &[&str],
        other_verifications: &[&str],
        proof_source: &str,
    ) -> (TempDir, SpecWorkspace, SpecIndex, WorkspaceValidationResult) {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("src")).expect("src dir");
        fs::create_dir_all(tempdir.path().join("tests")).expect("tests dir");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2
",
                "workspace:
",
                "  spec_roots: [spec]
",
                "  excludes: []
",
                "inventory:
",
                "  active_profile: default
",
                "  profiles:
",
                "    - id: default
",
                "      providers:
",
                "        rust: { mode: test, include_tests: true }
",
                "validation:
",
                "  preset: standard
",
                "  limits: { max_ownership_scope_units: 64 }
",
                "  changed: { require_owned_changes: false }
",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("Cargo.toml"),
            r#"[package]
name = "verification-fixture"
version = "0.1.0"
edition = "2021"
"#,
        )
        .expect("manifest");
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "pub fn implementation() {}\n",
        )
        .expect("implementation");
        fs::write(tempdir.path().join("tests/proof.rs"), proof_source).expect("native proof test");

        fn relation_lines(refs: &[&str]) -> String {
            if refs.is_empty() {
                return String::new();
            }
            let mut output = String::from("        verifies:\n");
            for reference in refs {
                output.push_str(&format!("          - {reference}\n"));
            }
            output
        }
        let status = if feature_status == "planned" {
            "    status: planned\n"
        } else {
            ""
        };
        let source = format!(
            r#"requirements:
  REQ-TEST-001:
    criteria:
      acceptance:
        statement: The implementation is correct.
        implements: spec:FEAT-TEST-001#target.implementation
{acceptance_verifications}      other:
        statement: A separate criterion is also satisfied.
        implements: spec:FEAT-TEST-001#target.implementation
{other_verifications}features:
  FEAT-TEST-001:
{status}    targets:
      implementation: src/lib.rs#symbol=implementation
"#,
            acceptance_verifications = relation_lines(acceptance_verifications),
            other_verifications = relation_lines(other_verifications),
            status = status,
        );
        fs::write(tempdir.path().join("spec/specification.yaml"), source)
            .expect("sparse verification specification");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        (tempdir, workspace, index, result)
    }

    fn rust_test_alias_fixture() -> (
        TempDir,
        SpecWorkspace,
        SpecIndex,
        ArtifactUnit,
        ArtifactUnit,
    ) {
        rust_test_alias_fixture_with_source("#[test]\nfn proof() { assert!(true); }\n")
    }

    fn rust_test_alias_fixture_with_source(
        proof_source: &str,
    ) -> (
        TempDir,
        SpecWorkspace,
        SpecIndex,
        ArtifactUnit,
        ArtifactUnit,
    ) {
        let (tempdir, workspace, index, _) =
            verification_fixture("current", &["tests/proof.rs#test=proof"], &[], proof_source);
        let exact = index
            .artifact_units
            .iter()
            .find(|unit| {
                unit.native_test
                    .as_ref()
                    .is_some_and(|identity| identity.name == "proof")
            })
            .expect("Rust inventory has an exact test identity")
            .clone();
        let source_symbol = index
            .artifact_units
            .iter()
            .find(|unit| {
                unit.exposure == ArtifactExposure::Test
                    && unit.native_test.is_none()
                    && unit.adapter == exact.adapter
                    && unit.path == exact.path
                    && unit.span == exact.span
            })
            .expect("Rust inventory has the source-level test symbol")
            .clone();
        (tempdir, workspace, index, exact, source_symbol)
    }

    fn split_verification_fixture(
        proof_entries: &str,
        proof_source: &str,
    ) -> (TempDir, SpecWorkspace, SpecIndex, WorkspaceValidationResult) {
        let (tempdir, _, _, _) = verification_fixture("current", &[], &[], proof_source);
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).expect("read sparse specification");
        let source = source.replace(
            "        implements: spec:FEAT-TEST-001#target.implementation\n",
            &format!(
                "        implements: spec:FEAT-TEST-001#target.implementation\n        proofs:\n{proof_entries}"
            ),
        );
        fs::write(&path, source).expect("write split proofs");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("split workspace");
        let index = workspace.index().expect("split index");
        let result = validate_loaded_workspace(&workspace, &index);
        (tempdir, workspace, index, result)
    }

    fn split_verification_fixture_with_second_target(
        proof_entries: &str,
        proof_source: &str,
        second_target: &str,
        second_path: &str,
        second_symbol: &str,
    ) -> (TempDir, SpecWorkspace, SpecIndex, WorkspaceValidationResult) {
        let (tempdir, _, _, _) = verification_fixture("current", &[], &[], proof_source);
        if second_path != "src/lib.rs" {
            fs::create_dir_all(
                tempdir
                    .path()
                    .join(second_path)
                    .parent()
                    .expect("second target parent"),
            )
            .expect("create second target parent");
            fs::write(
                tempdir.path().join(second_path),
                format!("pub fn {second_symbol}() {{}}\n"),
            )
            .expect("second implementation source");
        } else if second_symbol != "implementation" {
            let source_path = tempdir.path().join("src/lib.rs");
            let mut source = fs::read_to_string(&source_path).expect("read implementation source");
            source.push_str(&format!("pub fn {second_symbol}() {{}}\n"));
            fs::write(source_path, source).expect("append second implementation");
        }
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).expect("read sparse specification");
        let source = source.replacen(
            "        implements: spec:FEAT-TEST-001#target.implementation\n",
            &format!(
                "        implements:\n          - spec:FEAT-TEST-001#target.implementation\n          - spec:FEAT-TEST-001#target.{second_target}\n        proofs:\n{proof_entries}"
            ),
            1,
        );
        let source = source.replace(
            "      implementation: src/lib.rs#symbol=implementation\n",
            &format!(
                "      implementation: src/lib.rs#symbol=implementation\n      {second_target}: {second_path}#symbol={second_symbol}\n"
            ),
        );
        fs::write(&path, source).expect("write split target proofs");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        (tempdir, workspace, index, result)
    }

    fn verification_diagnostics(result: &WorkspaceValidationResult) -> Vec<&Diagnostic> {
        result
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.rule_id.starts_with("MITASE-VERIFICATION-"))
            .collect()
    }

    #[test]
    fn discovered_native_test_statuses_use_the_canonical_proof_owners() {
        let source = concat!(
            "#[test]\nfn proof() { assert!(true); }\n",
            "#[test]\nfn unclaimed() { assert!(true); }\n",
            "#[test]\nfn conditional() { assert!(true); }\n",
            "#[test]\nfn inactive() { assert!(true); }\n",
            "#[test]\nfn missing_identity() { assert!(true); }\n",
            "#[test]\nfn conflicting() { assert!(true); }\n",
        );
        let (_tempdir, workspace, mut index, _) =
            verification_fixture("current", &["tests/proof.rs#test=proof"], &[], source);
        let mut missing_identity = None;
        for unit in &mut index.artifact_units {
            let Some(name) = unit
                .native_test
                .as_ref()
                .map(|identity| identity.name.as_str())
            else {
                continue;
            };
            match name {
                "conditional" => {
                    unit.reachability = ArtifactReachability::Conditional {
                        profile: "optional-feature".into(),
                    };
                }
                "inactive" => unit.reachability = ArtifactReachability::Inactive,
                "missing_identity" => {
                    missing_identity = Some(unit.identity.clone());
                    unit.native_test = None;
                }
                _ => {}
            }
        }
        let missing_identity = missing_identity.expect("fixture test inventory has the test");
        let mut conflicting = index
            .artifact_units
            .iter()
            .find(|unit| {
                unit.exposure == ArtifactExposure::Test
                    && unit
                        .native_test
                        .as_ref()
                        .is_some_and(|identity| identity.name == "conflicting")
            })
            .expect("conflicting inventory test")
            .clone();
        conflicting.span.line_start += 1;
        conflicting.span.line_end += 1;
        index.artifact_units.push(conflicting);

        let standard = ProofAssessment::evaluate(&index);
        let strict = ProofAssessment::evaluate(&index);
        assert_eq!(standard.native_tests, strict.native_tests);
        let status_for = |name: &str| {
            standard
                .native_tests
                .iter()
                .find(|test| {
                    test.native_test
                        .as_ref()
                        .is_some_and(|identity| identity.name == name)
                })
                .map(|test| (test.status, test.reason))
                .expect("native test has an assessment")
        };
        assert_eq!(
            status_for("proof"),
            (NativeTestOwnershipStatus::Owned, None)
        );
        assert_eq!(
            status_for("unclaimed"),
            (NativeTestOwnershipStatus::Unclaimed, None)
        );
        assert_eq!(
            status_for("conditional"),
            (
                NativeTestOwnershipStatus::Unknown,
                Some(NativeTestOwnershipReason::ConditionalReachability)
            )
        );
        let applicability_for = |name: &str| {
            standard
                .native_tests
                .iter()
                .find(|test| {
                    test.native_test
                        .as_ref()
                        .is_some_and(|identity| identity.name == name)
                })
                .map(|test| test.applicability)
                .expect("native test has an applicability assessment")
        };
        assert_eq!(
            applicability_for("proof"),
            InventoryTestApplicability::Active
        );
        assert_eq!(
            applicability_for("conditional"),
            InventoryTestApplicability::Unknown
        );
        assert_eq!(
            applicability_for("inactive"),
            InventoryTestApplicability::Inactive
        );
        assert_eq!(
            status_for("inactive"),
            (NativeTestOwnershipStatus::Inactive, None)
        );
        assert_eq!(
            status_for("conflicting"),
            (
                NativeTestOwnershipStatus::Unknown,
                Some(NativeTestOwnershipReason::ConflictingInventoryRecords)
            )
        );
        assert_eq!(
            standard
                .native_tests
                .iter()
                .find(|test| {
                    test.native_test
                        .as_ref()
                        .is_some_and(|identity| identity.name == "conflicting")
                })
                .unwrap()
                .sources
                .len(),
            2
        );
        let missing = standard
            .native_tests
            .iter()
            .find(|test| test.identity == missing_identity)
            .expect("missing native identity remains reportable");
        assert_eq!(missing.status, NativeTestOwnershipStatus::Unknown);
        assert_eq!(
            missing.reason,
            Some(NativeTestOwnershipReason::MissingNativeIdentity)
        );

        for preset in [ValidationPreset::Standard, ValidationPreset::Strict] {
            let mut config = workspace.config.clone();
            config.validation.preset = preset;
            let result = validate(&ValidationContext {
                config: &config,
                workspace: &workspace,
                index: &index,
                changed_files: None,
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });
            let diagnostics = result
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.rule_id == "MITASE-TEST-001")
                .collect::<Vec<_>>();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(
                diagnostics[0].severity,
                match preset {
                    ValidationPreset::Standard => Severity::Info,
                    ValidationPreset::Strict => Severity::Warning,
                }
            );
            assert_eq!(diagnostics[0].phase, ValidationPhase::Targets);
            assert_eq!(diagnostics[0].primary.path, "tests/proof.rs");
            assert_eq!(diagnostics[0].primary.line, Some(3));
            assert!(diagnostics[0].message.contains("unclaimed"));
            let applicability_diagnostics = result
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.rule_id == "MITASE-TEST-002")
                .collect::<Vec<_>>();
            assert_eq!(applicability_diagnostics.len(), 1);
            assert_eq!(
                applicability_diagnostics[0].severity,
                match preset {
                    ValidationPreset::Standard => Severity::Warning,
                    ValidationPreset::Strict => Severity::Error,
                }
            );
            assert_eq!(applicability_diagnostics[0].primary.path, "tests/proof.rs");
            assert_eq!(applicability_diagnostics[0].primary.line, Some(5));
        }

        let mut config = workspace.config.clone();
        config.validation.preset = ValidationPreset::Strict;
        config
            .validation
            .rules
            .insert("MITASE-TEST-002".into(), ValidationSeverity::Warning);
        let result = validate(&ValidationContext {
            config: &config,
            workspace: &workspace,
            index: &index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        });
        assert_eq!(
            result
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-TEST-002")
                .expect("configurable applicability finding")
                .severity,
            Severity::Warning
        );

        let mut config = workspace.config.clone();
        config
            .validation
            .rules
            .insert("MITASE-TEST-001".into(), ValidationSeverity::Warning);
        let result = validate(&ValidationContext {
            config: &config,
            workspace: &workspace,
            index: &index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        });
        assert_eq!(
            result
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-TEST-001")
                .expect("configurable unclaimed-test finding")
                .severity,
            Severity::Warning
        );

        config
            .validation
            .rules
            .insert("MITASE-TEST-001".into(), ValidationSeverity::Error);
        let result = validate(&ValidationContext {
            config: &config,
            workspace: &workspace,
            index: &index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        });
        assert_eq!(
            result
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-TEST-001")
                .expect("explicit error escalation")
                .severity,
            Severity::Error
        );
    }

    #[test]
    fn exact_native_test_audit_keeps_additional_evidence_out_of_proof_ownership() {
        let source = concat!(
            "#[test]\nfn primary() { assert!(true); }\n",
            "#[test]\nfn supplemental() { assert!(true); }\n",
            "#[test]\nfn unregistered() { assert!(true); }\n",
        );
        let (tempdir, _, initial_index, _) =
            verification_fixture("current", &["tests/proof.rs#test=primary"], &[], source);
        let initial_obligation_count = ProofAssessment::evaluate(&initial_index).obligations.len();
        let supplemental = initial_index
            .artifact_units
            .iter()
            .find(|unit| {
                unit.native_test
                    .as_ref()
                    .is_some_and(|identity| identity.name == "supplemental")
            })
            .expect("supplemental native test")
            .identity
            .clone();
        let unregistered = initial_index
            .artifact_units
            .iter()
            .find(|unit| {
                unit.native_test
                    .as_ref()
                    .is_some_and(|identity| identity.name == "unregistered")
            })
            .expect("unregistered native test")
            .identity
            .clone();
        let encoded_identity = serde_yaml::to_string(&supplemental)
            .expect("identity YAML")
            .trim()
            .to_owned();
        let config_path = tempdir.path().join("mitase.yaml");
        let config = fs::read_to_string(&config_path)
            .expect("read fixture config")
            .replace(
                "  preset: standard\n",
                "  preset: strict\n  rules:\n    MITASE-TEST-001: error\n  native_test_audit: spec/test-audit.yaml\n",
            );
        fs::write(config_path, config).expect("enable strict test audit");
        fs::write(
            tempdir.path().join("spec/test-audit.yaml"),
            format!(
                "schema: mitase/native-test-audit/v1\ngroups:\n  - id: save-regressions\n    profile: default\n    role:\n      kind: supports-proof\n      proof: REQ-TEST-001#criterion.acceptance/proof.default\n    rationale: Covers retry behavior after a transient storage failure.\n    tests:\n      - {encoded_identity}\n"
            ),
        )
        .expect("write test audit");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let assessment = ProofAssessment::evaluate(&index);
        let test = assessment
            .native_tests
            .iter()
            .find(|test| test.identity == supplemental)
            .expect("supplemental test assessment");
        assert_eq!(test.status, NativeTestOwnershipStatus::Unclaimed);
        assert!(test.proofs.is_empty());
        assert_eq!(
            test.audit.as_ref().map(|audit| audit.role.as_str()),
            Some("supports-proof")
        );
        assert_eq!(assessment.obligations.len(), initial_obligation_count);
        let proof_report = build_proof_report_from_assessment(&workspace, &index, &assessment);
        let proof_json = serde_json::to_value(proof_report).expect("serialize proof report");
        let projected_test = proof_json["native_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["identity"] == supplemental)
            .expect("audited test appears in the public proof projection");
        assert_eq!(projected_test["status"], "unclaimed");
        assert_eq!(projected_test["proofs"], serde_json::json!([]));
        assert_eq!(projected_test["audit"]["role"], "supports-proof");
        assert_eq!(
            projected_test["audit"]["proof"],
            "REQ-TEST-001#criterion.acceptance/proof.default"
        );
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(!result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-TEST-001"
                && diagnostic.severity == Severity::Error
                && diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == supplemental)
        }));
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-TEST-001"
                && diagnostic.severity == Severity::Error
                && diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value.contains("unregistered"))
        }));
        assert!(
            !result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule_id == "MITASE-TEST-003")
        );

        let mut partial_index = index.clone();
        partial_index
            .inventory_scopes
            .push(InventoryScopeAssessment {
                provider: "vitest".into(),
                scope: RepoPath::new("package.json").expect("repository path"),
                root: None,
                status: InventoryScopeStatus::Partial,
            });
        partial_index
            .native_test_audit
            .as_mut()
            .expect("configured audit manifest")
            .groups[0]
            .tests
            .push("rust:tests/missing.rs::test::not_collected".into());
        let partial_assessment = ProofAssessment::evaluate(&partial_index);
        assert!(
            partial_assessment.native_test_audit_issues.is_empty(),
            "an incomplete inventory cannot prove that an exact audit identity is stale"
        );
        assert!(
            partial_assessment
                .native_tests
                .iter()
                .find(|test| test.identity == supplemental)
                .expect("known active test remains visible")
                .audit
                .is_some()
        );

        let mut duplicate_index = index.clone();
        let manifest = duplicate_index
            .native_test_audit
            .as_mut()
            .expect("configured audit manifest");
        let mut duplicate_group = manifest.groups[0].clone();
        duplicate_group.role = NativeTestAuditRole::Regression;
        duplicate_group.rationale = "Protects another regression boundary.".into();
        duplicate_group.tests = vec![unregistered.clone()];
        manifest.groups.push(duplicate_group);
        let duplicate_assessment = ProofAssessment::evaluate(&duplicate_index);
        assert_eq!(
            duplicate_assessment
                .native_test_audit_issues
                .iter()
                .filter(|issue| issue.message.contains("group IDs"))
                .count(),
            2,
            "every group sharing a duplicate ID is invalid"
        );
        assert!(
            duplicate_assessment
                .native_tests
                .iter()
                .all(|test| test.audit.is_none())
        );
        duplicate_index
            .native_test_audit
            .as_mut()
            .unwrap()
            .groups
            .reverse();
        let reversed_assessment = ProofAssessment::evaluate(&duplicate_index);
        let audit_assignments = |assessment: &ProofAssessment| {
            assessment
                .native_tests
                .iter()
                .map(|test| (test.identity.clone(), test.audit.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(
            audit_assignments(&duplicate_assessment),
            audit_assignments(&reversed_assessment),
            "invalid group IDs cannot make audit exemptions order-dependent"
        );
    }

    #[test]
    fn changed_test_identity_does_not_inherit_audit_by_shared_source_span() {
        let (_tempdir, _workspace, index, _) = verification_fixture(
            "current",
            &[],
            &[],
            "#[test]\nfn shared() { assert!(true); }\n",
        );
        let exact_unit = index
            .artifact_units
            .iter()
            .find(|unit| unit.native_test.is_some())
            .expect("exact native test unit")
            .clone();
        let exact_identity = exact_unit.identity.clone();
        let mut assessment = ProofAssessment::evaluate(&index);
        let audited_test = assessment
            .native_tests
            .iter_mut()
            .find(|test| test.identity == exact_identity)
            .expect("exact test assessment");
        audited_test.audit = Some(NativeTestAuditAssignment {
            group: "shared-regressions".into(),
            role: "regression".into(),
            proof: None,
            rationale: "Protects the shared harness behavior.".into(),
        });
        let mut second_test = audited_test.clone();
        let second_identity = format!("{exact_identity}:other-harness");
        second_test.identity = second_identity.clone();
        second_test
            .native_test
            .as_mut()
            .expect("exact native test")
            .harness = Some("Cargo.toml::other-harness".into());
        second_test.audit = None;
        assessment.native_tests.push(second_test);

        let mut second_unit = exact_unit.clone();
        second_unit.identity = second_identity;
        second_unit
            .native_test
            .as_mut()
            .expect("exact native test unit")
            .harness = Some("Cargo.toml::other-harness".into());
        assert!(!is_audited_native_test(&assessment, &second_unit));

        let mut source_only_alias = exact_unit.clone();
        source_only_alias.identity = "rust-source:test::shared".into();
        source_only_alias.native_test = None;
        assert!(
            !is_audited_native_test(&assessment, &source_only_alias),
            "a source-only alias is not unique when two exact test IDs share its span"
        );

        assessment.native_tests.pop();
        assert!(is_audited_native_test(&assessment, &source_only_alias));
    }

    #[test]
    fn planned_proof_links_do_not_exempt_unknown_native_tests() {
        let source = "#[test]\nfn unclaimed() { assert!(true); }\n";
        let (tempdir, _, _, _) = verification_fixture("current", &[], &[], source);
        let spec_path = tempdir.path().join("spec/specification.yaml");
        let spec = fs::read_to_string(&spec_path).expect("read fixture spec");
        let spec = spec.replace(
            "features:\n",
            concat!(
                "      planned:\n",
                "        status: planned\n",
                "        statement: A future test relationship.\n",
                "        verifies: tests/proof.rs#test=unclaimed\n",
                "features:\n",
            ),
        );
        fs::write(&spec_path, spec).expect("write planned proof relation");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let mut index = workspace.index().expect("index");
        let native_identity = index
            .artifact_units
            .iter_mut()
            .find(|unit| {
                unit.native_test
                    .as_ref()
                    .is_some_and(|identity| identity.name == "unclaimed")
            })
            .expect("exact native test inventory record");
        let identity = native_identity.identity.clone();
        native_identity.reachability = ArtifactReachability::Conditional {
            profile: "runner-applicability".into(),
        };
        native_identity.native_test_applicability = Some(InventoryTestApplicability::Unknown);
        let planned_criterion: SpecAnchor = "REQ-TEST-001#criterion.planned"
            .parse()
            .expect("planned criterion anchor");
        assert!(!index.criterion_is_current(&planned_criterion));
        let (planned_proof, planned_target) = index
            .all_proofs_to_verification_targets
            .iter()
            .find_map(|(proof, targets)| {
                (proof.criterion == planned_criterion)
                    .then(|| {
                        targets
                            .first()
                            .map(|target| (proof.clone(), target.clone()))
                    })
                    .flatten()
            })
            .expect("planned Criterion retains its authored verification link");
        assert!(
            ProofAssessment::evaluate(&index)
                .obligations
                .values()
                .flat_map(|obligation| obligation.proofs.iter())
                .all(|proof| proof.proof != planned_proof)
        );
        assert_eq!(
            index.target_to_artifact.get(&planned_target),
            Some(&identity),
            "the planned Criterion's target still resolves to the exact native test"
        );
        index.target_to_artifact.remove(&planned_target);
        index
            .conditional_target_to_artifact
            .insert(planned_target, identity.clone());

        let mut config = workspace.config.clone();
        config.validation.preset = ValidationPreset::Strict;
        let result = validate(&ValidationContext {
            config: &config,
            workspace: &workspace,
            index: &index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        });
        let diagnostic = result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-TEST-002")
            .expect("catalog-only planned links do not establish current ownership");
        assert_eq!(diagnostic.severity, Severity::Error);
    }

    #[test]
    fn aliases_to_one_native_test_are_reported_once_and_share_the_owner() {
        let (_tempdir, _workspace, index, _) = verification_fixture(
            "current",
            &["tests/proof.rs#test=proof", "tests/proof.rs#test=proof"],
            &[],
            "#[test]\nfn proof() { assert!(true); }\n",
        );
        let assessment = ProofAssessment::evaluate(&index);
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let owner = &assessment.obligation(&criterion).unwrap().proofs[0].owners[0];
        assert_eq!(owner.targets.len(), 2);
        assert_eq!(
            assessment
                .native_tests
                .iter()
                .filter(|test| test.identity == owner.identity)
                .count(),
            1
        );
        let test = assessment
            .native_tests
            .iter()
            .find(|test| test.identity == owner.identity)
            .expect("one canonical native identity");
        assert_eq!(test.status, NativeTestOwnershipStatus::Owned);
        assert_eq!(test.sources.len(), 1);
        assert_eq!(test.sources[0].path.to_string_lossy(), "tests/proof.rs");
        assert_eq!(test.proofs.len(), 1);
    }

    #[test]
    fn source_test_symbol_uses_its_unique_exact_native_identity() {
        let (_tempdir, _workspace, index, exact, source_symbol) = rust_test_alias_fixture();
        let source_identity = source_symbol.identity.clone();

        let assessment = ProofAssessment::evaluate(&index);

        assert_eq!(assessment.native_tests.len(), 1);
        let test = &assessment.native_tests[0];
        assert_eq!(test.identity, exact.identity);
        assert_eq!(test.native_test, exact.native_test);
        assert_eq!(test.status, NativeTestOwnershipStatus::Owned);
        assert_eq!(test.applicability, InventoryTestApplicability::Active);
        assert_ne!(test.identity, source_identity);
        assert_eq!(test.sources.len(), 1);
        assert_eq!(test.sources[0].path, exact.path);
        assert_eq!(test.sources[0].span, exact.span);
        assert_eq!(test.proofs.len(), 1);
    }

    #[test]
    fn source_test_symbol_stays_unknown_when_native_identity_is_ambiguous() {
        let (_tempdir, _workspace, mut index, exact, source_symbol) = rust_test_alias_fixture();
        let source_identity = source_symbol.identity;
        let mut second_identity = exact.clone();
        second_identity.native_test.as_mut().unwrap().harness = Some("second".into());
        second_identity.identity.push_str("::second-harness");
        index.artifact_units.push(second_identity);

        let assessment = ProofAssessment::evaluate(&index);

        let source_test = assessment
            .native_tests
            .iter()
            .find(|test| test.identity == source_identity)
            .expect("ambiguous source symbol remains visible");
        assert_eq!(source_test.native_test, None);
        assert_eq!(source_test.status, NativeTestOwnershipStatus::Unknown);
        assert_eq!(
            source_test.applicability,
            InventoryTestApplicability::Unknown
        );
        assert_eq!(
            source_test.reason,
            Some(NativeTestOwnershipReason::MissingNativeIdentity)
        );
        assert_eq!(assessment.native_tests.len(), 3);
    }

    #[test]
    fn source_test_symbol_is_not_aliased_by_path_alone() {
        let (_tempdir, _workspace, index, exact, _source_symbol) =
            rust_test_alias_fixture_with_source(
                "fn helper() {}\n#[test]\nfn proof() { assert!(true); }\n",
            );
        let helper = index
            .artifact_units
            .iter()
            .find(|unit| {
                unit.exposure == ArtifactExposure::Test
                    && unit.native_test.is_none()
                    && unit.path == exact.path
                    && unit.identity.ends_with("::helper")
            })
            .expect("Rust test-file helper is a source-level unit");
        assert_ne!(helper.span, exact.span);

        let assessment = ProofAssessment::evaluate(&index);

        let unrelated_test = assessment
            .native_tests
            .iter()
            .find(|test| test.identity == helper.identity)
            .expect("same-file helper is still inventoried");
        assert_eq!(unrelated_test.native_test, None);
        assert_eq!(unrelated_test.status, NativeTestOwnershipStatus::Unknown);
        assert_eq!(
            unrelated_test.applicability,
            InventoryTestApplicability::Unknown
        );
        assert_eq!(
            unrelated_test.reason,
            Some(NativeTestOwnershipReason::MissingNativeIdentity)
        );
        assert_eq!(assessment.native_tests.len(), 2);
    }

    #[test]
    fn one_exact_native_test_owns_the_implicit_proof() {
        let (_tempdir, _workspace, index, result) = verification_fixture(
            "current",
            &["tests/proof.rs#test=proof"],
            &[],
            r#"#[test]
fn proof() { assert!(true); }
"#,
        );
        assert!(verification_diagnostics(&result).is_empty());
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("implicit current obligation");
        assert!(obligation.has_one_owner());
        assert_eq!(obligation.proofs[0].owners[0].targets.len(), 1);
    }

    #[test]
    fn exact_external_checker_can_own_an_implicit_proof_without_becoming_a_runner() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec")).unwrap();
        fs::create_dir_all(tempdir.path().join("tools")).unwrap();
        fs::write(
            tempdir.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace: { spec_roots: [spec], excludes: [] }\n",
                "inventory:\n  active_profile: default\n  profiles:\n",
                "    - id: default\n      providers:\n",
                "        typescript: { roots: [tools] }\n",
                "validation: { preset: standard }\n",
            ),
        )
        .unwrap();
        let manifest = "[tasks.\"check:wasm:parity\"]\nrun = \"deno task parity\"\n";
        let source = "export function verify_wasm_parity() { return true; }\n";
        fs::write(tempdir.path().join("mise.toml"), manifest).unwrap();
        fs::write(tempdir.path().join("tools/parity.ts"), source).unwrap();
        fs::write(
            tempdir.path().join("spec/check.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-CHECK-001:\n",
                "    statement: The shipped WebAssembly artifact preserves parity.\n",
                "    implements: tools/parity.ts#symbol=verify_wasm_parity\n",
                "    verifies: mise.toml#check=check:wasm:parity\n",
            ),
        )
        .unwrap();
        let manifest_path = mitase_spec_model::RepoPath::new("mise.toml").unwrap();
        let source_path = mitase_spec_model::RepoPath::new("tools/parity.ts").unwrap();
        let inputs = vec![
            mitase_inventory::inventory_file_digest(manifest_path.clone(), manifest.as_bytes()),
            mitase_inventory::inventory_file_digest(source_path.clone(), source.as_bytes()),
        ];
        let revision = "0123456789012345678901234567890123456789";
        let inventory = mitase_inventory::ExternalTestInventory {
            schema: mitase_inventory::INVENTORY_SNAPSHOT_SCHEMA.into(),
            snapshots: vec![mitase_inventory::InventorySnapshot {
                revision: revision.into(),
                profile: "default".into(),
                fingerprint: mitase_inventory::inventory_snapshot_fingerprint(&inputs).unwrap(),
                collections: vec![],
                checkers: vec![mitase_inventory::ExternalCheckerCollection {
                    provider: "mise".into(),
                    provider_version: "2026.11".into(),
                    inputs,
                    checkers: vec![mitase_inventory::ExternalCheckerRecord {
                        manifest: manifest_path,
                        name: "check:wasm:parity".into(),
                        entrypoint: mitase_inventory::ExternalCheckerEntrypoint {
                            adapter: "typescript".into(),
                            path: source_path,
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
            }],
        };
        let workspace = SpecWorkspace::load_with_test_inventory(
            tempdir.path(),
            Some(inventory),
            Some(revision.into()),
        )
        .expect("workspace with exact checker inventory");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(
            verification_diagnostics(&result).is_empty(),
            "{:#?}",
            result.diagnostics
        );
        let criterion: SpecAnchor = "REQ-CHECK-001#criterion.default".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("implicit checker-owned obligation");
        assert!(obligation.has_one_owner());
        assert!(
            assessment.native_tests.is_empty(),
            "checker artifacts are not native tests"
        );
        assert!(
            obligation.proofs[0].owners[0]
                .identity
                .contains("::check::check:wasm:parity")
        );
    }

    #[test]
    fn distinct_exact_boundaries_can_share_one_test_owner() {
        let (_tempdir, _workspace, index, result) = split_verification_fixture_with_second_target(
            "          local:\n            scope: spec:FEAT-TEST-001#target.implementation\n            verifies: tests/proof.rs#test=proof\n          remote:\n            scope: spec:FEAT-TEST-001#target.remote\n            verifies: tests/proof.rs#test=proof\n",
            "#[test]\nfn proof() { assert!(true); }\n",
            "remote",
            "src/lib.rs",
            "remote_implementation",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment.obligation(&criterion).unwrap();
        assert_eq!(obligation.proofs.len(), 2);
        assert!(obligation.has_one_owner(), "{obligation:#?}");
        assert_ne!(obligation.proofs[0].boundary, obligation.proofs[1].boundary);
        assert_eq!(
            obligation.proofs[0].owners[0].identity,
            obligation.proofs[1].owners[0].identity
        );
        assert!(!result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-004"
                && diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == criterion.to_string())
        }));
    }

    #[test]
    fn contract_boundary_equality_uses_artifacts_not_contract_anchors() {
        let identity = ContractBoundaryIdentity {
            source_identity: "rust:src/save.rs::lib::save".into(),
            participant_identities: vec![
                "rust:src/store.rs::lib::Store".into(),
                "typescript:web/save.ts::module::save".into(),
            ],
        };
        let first = ProofBoundary::Contract {
            contract: "FEAT-SAVE-001#contract.local".parse().unwrap(),
            identity: identity.clone(),
            contracts: vec!["FEAT-SAVE-001#contract.local".parse().unwrap()],
        };
        let second = ProofBoundary::Contract {
            contract: "FEAT-SAVE-001#contract.released".parse().unwrap(),
            identity: identity.clone(),
            contracts: [
                "FEAT-SAVE-001#contract.released".parse().unwrap(),
                "FEAT-SAVE-001#contract.alias".parse().unwrap(),
            ]
            .into_iter()
            .collect(),
        };

        assert_ne!(first, second, "provenance remains part of the projection");
        assert_eq!(first.key(), second.key());
        assert_eq!(BTreeSet::from([first.key(), second.key()]).len(), 1);

        let participant_extension = ContractBoundaryIdentity {
            source_identity: identity.source_identity.clone(),
            participant_identities: vec![
                "rust:src/store.rs::lib::Store".into(),
                "typescript:web/save.ts::module::save".into(),
                "typescript:web/save.test.ts::module::audit".into(),
            ],
        };
        assert!(identity != participant_extension);
        assert!(
            !identity.is_independent_from(&participant_extension),
            "adding one participant only extends the shared boundary"
        );

        let distinct_participants = ContractBoundaryIdentity {
            source_identity: identity.source_identity.clone(),
            participant_identities: vec![
                "rust:src/store.rs::lib::Store".into(),
                "typescript:web/save.test.ts::module::audit".into(),
            ],
        };
        assert!(identity.is_independent_from(&distinct_participants));

        let directional = ContractBoundaryIdentity {
            source_identity: "rust:src/store.rs::lib::Store".into(),
            participant_identities: vec![
                "rust:src/save.rs::lib::save".into(),
                "typescript:web/save.ts::module::save".into(),
            ],
        };
        assert_ne!(identity, directional, "the source role remains directional");
    }

    #[test]
    fn different_observation_text_cannot_create_independent_boundaries() {
        let (_tempdir, _workspace, index, result) = split_verification_fixture(
            "          local:\n            observation: A local process reopens the stored value.\n            verifies: tests/proof.rs#test=proof\n          released:\n            observation: The shipped command reopens the stored value.\n            verifies: tests/proof.rs#test=proof\n",
            "#[test]\nfn proof() { assert!(true); }\n",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let obligation = ProofAssessment::evaluate(&index)
            .obligation(&criterion)
            .unwrap()
            .clone();
        assert_eq!(obligation.proofs.len(), 2);
        assert!(!obligation.has_one_owner());
        assert_eq!(
            obligation.proofs[0].duplicate_with,
            [obligation.proofs[1].proof.clone()]
        );
        assert_eq!(
            result
                .diagnostics
                .iter()
                .filter(|diagnostic| {
                    diagnostic.rule_id == "MITASE-PROOF-004"
                        && diagnostic
                            .subject
                            .as_ref()
                            .is_some_and(|subject| subject.value == criterion.to_string())
                })
                .count(),
            1
        );
    }

    #[test]
    fn artifact_aliases_resolve_to_one_proof_boundary() {
        let (_tempdir, _workspace, index, result) = split_verification_fixture_with_second_target(
            "          first:\n            scope: spec:FEAT-TEST-001#target.implementation\n            verifies: tests/proof.rs#test=proof\n          alias:\n            scope: spec:FEAT-TEST-001#target.alias\n            verifies: tests/proof.rs#test=proof\n",
            "#[test]\nfn proof() { assert!(true); }\n",
            "alias",
            "src/lib.rs",
            "implementation",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let obligation = ProofAssessment::evaluate(&index)
            .obligation(&criterion)
            .unwrap()
            .clone();
        assert_eq!(obligation.proofs.len(), 2);
        assert_eq!(
            obligation.proofs[0].boundary, obligation.proofs[1].boundary,
            "two target aliases of one artifact share a boundary"
        );
        assert!(!obligation.has_one_owner());
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-004"
                && diagnostic
                    .message
                    .contains("do not resolve to independent canonical boundaries")
        }));
    }

    #[test]
    fn nested_implementation_scope_cannot_create_an_independent_proof() {
        let (tempdir, _, _, _) = verification_fixture(
            "current",
            &[],
            &[],
            "#[test]\nfn proof() { assert!(true); }\n",
        );
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "pub mod implementation { pub fn helper() {} }\n",
        )
        .expect("write nested implementation");
        let spec_path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&spec_path).expect("read specification");
        let source = source.replace(
            "        implements: spec:FEAT-TEST-001#target.implementation\n",
            concat!(
                "        implements:\n",
                "          - spec:FEAT-TEST-001#target.implementation\n",
                "          - spec:FEAT-TEST-001#target.nested\n",
                "        proofs:\n",
                "          whole:\n",
                "            scope: spec:FEAT-TEST-001#target.implementation\n",
                "            verifies: tests/proof.rs#test=proof\n",
                "          child:\n",
                "            scope: spec:FEAT-TEST-001#target.nested\n",
                "            verifies: tests/proof.rs#test=proof\n",
            ),
        );
        let source = source.replace(
            "      implementation: src/lib.rs#symbol=implementation\n",
            concat!(
                "      implementation: src/lib.rs#symbol=implementation\n",
                "      nested: src/lib.rs#symbol=implementation%3A%3Ahelper\n",
            ),
        );
        fs::write(&spec_path, source).expect("write nested proof scopes");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("current obligation");
        assert_eq!(obligation.proofs.len(), 2);
        assert!(
            obligation
                .proofs
                .iter()
                .all(|proof| !proof.duplicate_with.is_empty()),
            "nested scopes were treated as independent proof boundaries: {obligation:#?}"
        );
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-004"
                && diagnostic
                    .message
                    .contains("do not resolve to independent canonical boundaries")
        }));
    }

    #[test]
    fn sibling_implementation_scopes_remain_independent() {
        let (_tempdir, _workspace, index, result) = split_verification_fixture_with_second_target(
            "          first:\n            scope: spec:FEAT-TEST-001#target.implementation\n            verifies: tests/proof.rs#test=proof\n          sibling:\n            scope: spec:FEAT-TEST-001#target.sibling\n            verifies: tests/proof.rs#test=proof\n",
            "#[test]\nfn proof() { assert!(true); }\n",
            "sibling",
            "src/lib.rs",
            "sibling",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("current obligation");
        assert_eq!(obligation.proofs.len(), 2);
        assert!(
            obligation
                .proofs
                .iter()
                .all(|proof| proof.duplicate_with.is_empty())
        );
        assert!(obligation.has_one_owner(), "{obligation:#?}");
        assert!(!result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-004"
                && diagnostic
                    .message
                    .contains("do not resolve to independent canonical boundaries")
        }));
    }

    #[test]
    fn scopes_into_one_guaranteed_contract_share_one_boundary() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/acceptance/facet-oriented-v3");
        let tempdir = tempdir().expect("tempdir");
        copy_dir(&fixture, tempdir.path());
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).expect("read facet fixture");
        let source = source.replace(
            "          - spec:FEAT-FACET-001#target.batch-tool\n",
            "          - spec:FEAT-FACET-001#target.batch-tool\n          - spec:FEAT-FACET-001#target.create-entry-alias\n",
        );
        let source = source.replace(
            "    core: [create-entry, delete-entry]\n",
            "    core: [create-entry, delete-entry, create-entry-alias]\n",
        );
        let source = source.replace(
            "      batch-tool: crates/facet-batch/src/lib.rs#symbol=batch_tool\n",
            "      batch-tool: crates/facet-batch/src/lib.rs#symbol=batch_tool\n      create-entry-alias: crates/facet-core/src/lib.rs#symbol=create_entry_core\n",
        );
        let source = source.replace(
            "        verifies: crates/facet-tests/tests/test_facet.rs#test=test_all_facets_creation\n        contract: spec:FEAT-FACET-001#contract.facet-coherence\n",
            concat!(
                "        proofs:\n",
                "          core-boundary:\n",
                "            scope: spec:FEAT-FACET-001#target.create-entry\n",
                "            verifies: crates/facet-tests/tests/test_facet.rs#test=test_all_facets_creation\n",
                "          frontend-boundary:\n",
                "            scope: spec:FEAT-FACET-001#target.create-entry-alias\n",
                "            verifies: crates/facet-tests/tests/test_facet.rs#test=test_all_facets_creation\n",
                "        contract: spec:FEAT-FACET-001#contract.facet-coherence\n",
            ),
        );
        fs::write(path, source).expect("write split contract proofs");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        let criterion: SpecAnchor = "REQ-FACET-001#criterion.creation".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("current proof obligation");
        assert_eq!(obligation.proofs.len(), 2);
        assert!(
            obligation
                .proofs
                .iter()
                .all(|proof| matches!(proof.boundary, Some(ProofBoundary::Contract { .. })))
        );
        assert_eq!(
            obligation.proofs[0].boundary, obligation.proofs[1].boundary,
            "different Contract participant refs remain one Contract boundary"
        );
        assert!(!obligation.has_one_owner());
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-004"
                && diagnostic
                    .message
                    .contains("do not resolve to independent canonical boundaries")
        }));
    }

    #[test]
    fn planned_contract_does_not_define_a_current_proof_boundary() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/acceptance/facet-oriented-v3");
        let tempdir = tempdir().expect("tempdir");
        copy_dir(&fixture, tempdir.path());
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).expect("read facet fixture");
        let source = source.replace(
            "  FEAT-FACET-001:\n    description:",
            "  FEAT-FACET-001:\n    status: planned\n    description:",
        );
        assert_ne!(
            source,
            fs::read_to_string(&path).expect("read original facet fixture")
        );
        fs::write(path, source).expect("write planned feature fixture");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let criterion: SpecAnchor = "REQ-FACET-001#criterion.creation".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("current criterion obligation");
        assert_eq!(obligation.proofs.len(), 1);
        assert!(matches!(
            obligation.proofs[0].boundary,
            Some(ProofBoundary::Criterion { .. })
        ));
    }

    #[test]
    fn explicit_proof_without_owner_is_not_hidden_by_another_proof_owner() {
        let (_tempdir, _workspace, index, result) = split_verification_fixture_with_second_target(
            "          local:\n            scope: spec:FEAT-TEST-001#target.implementation\n            verifies: tests/proof.rs#test=proof\n          released-cli:\n            scope: spec:FEAT-TEST-001#target.remote\n",
            "#[test]\nfn proof() { assert!(true); }\n",
            "remote",
            "src/remote.rs",
            "remote_implementation",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let obligation = ProofAssessment::evaluate(&index)
            .obligation(&criterion)
            .unwrap()
            .clone();
        assert!(!obligation.has_one_owner());
        assert!(obligation.proofs[0].owners.len() == 1);
        assert!(obligation.proofs[1].owners.is_empty());
        assert!(obligation.proofs[0].duplicate_with.is_empty());
        assert!(obligation.proofs[1].duplicate_with.is_empty());
        let missing_released = result
            .diagnostics
            .iter()
            .filter(|diagnostic| {
                diagnostic.rule_id == "MITASE-PROOF-002"
                    && diagnostic.message.contains("released-cli")
                    && diagnostic
                        .subject
                        .as_ref()
                        .is_some_and(|subject| subject.value == criterion.to_string())
            })
            .collect::<Vec<_>>();
        assert_eq!(missing_released.len(), 1, "{missing_released:?}");
    }

    #[test]
    fn proof_owner_aliases_deduplicate_and_distinct_tests_conflict() {
        let (_tempdir, _workspace, index, result) = verification_fixture(
            "current",
            &[
                "tests/proof.rs#test=proof",
                "tests/proof.rs#test=proof",
                "tests/proof.rs#test=second_proof",
            ],
            &[],
            r#"#[test]
fn proof() { assert!(true); }
#[test]
fn second_proof() { assert!(true); }
"#,
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("implicit current obligation");
        assert_eq!(obligation.proofs[0].owners.len(), 2);
        assert!(
            obligation.proofs[0]
                .owners
                .iter()
                .any(|owner| owner.targets.len() == 2)
        );
        assert_eq!(
            result
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.rule_id == "MITASE-PROOF-003")
                .count(),
            1
        );
        for owner in &obligation.proofs[0].owners {
            let test = assessment
                .native_tests
                .iter()
                .find(|test| test.identity == owner.identity)
                .expect("conflicting candidate is in the reverse test view");
            assert_eq!(test.status, NativeTestOwnershipStatus::Unknown);
            assert_eq!(
                test.reason,
                Some(NativeTestOwnershipReason::ConflictingProofOwners)
            );
        }
    }

    #[test]
    fn one_native_test_can_own_separate_current_criteria() {
        let (_tempdir, _workspace, index, _) = verification_fixture(
            "current",
            &["tests/proof.rs#test=proof"],
            &["tests/proof.rs#test=proof"],
            r#"#[test]
fn proof() { assert!(true); }
"#,
        );
        let assessment = ProofAssessment::evaluate(&index);
        let first: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let second: SpecAnchor = "REQ-TEST-001#criterion.other".parse().unwrap();
        let first_owner = &assessment.obligation(&first).unwrap().proofs[0].owners[0];
        let second_owner = &assessment.obligation(&second).unwrap().proofs[0].owners[0];
        assert_eq!(first_owner.identity, second_owner.identity);
    }

    #[test]
    fn proof_completeness_changes_severity_without_changing_assessment() {
        let (_tempdir, mut workspace, index, _) =
            verification_fixture("current", &[], &[], "#[test] fn proof() {}\n");
        let assessment = ProofAssessment::evaluate(&index);
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        assert!(
            assessment.obligation(&criterion).unwrap().proofs[0]
                .owners
                .is_empty()
        );

        let standard = validate_loaded_workspace(&workspace, &index);
        let standard_missing = standard
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-PROOF-002")
            .expect("standard missing-owner finding");
        assert_eq!(
            standard_missing.severity,
            mitase_diagnostics::Severity::Warning
        );

        workspace.config.validation.preset = ValidationPreset::Strict;
        let strict = validate_loaded_workspace(&workspace, &index);
        let strict_missing = strict
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-PROOF-002")
            .expect("strict missing-owner finding");
        assert_eq!(strict_missing.severity, mitase_diagnostics::Severity::Error);
        assert_eq!(ProofAssessment::evaluate(&index), assessment);
    }

    #[test]
    fn non_test_artifact_cannot_own_a_proof() {
        let (_tempdir, _workspace, index, result) = verification_fixture(
            "current",
            &["tests/proof.rs#symbol=proof"],
            &[],
            r#"#[test]
fn proof() { assert!(true); }
"#,
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("implicit current obligation");
        assert!(obligation.proofs[0].owners.is_empty());
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-VERIFICATION-002"
                && diagnostic.severity == mitase_diagnostics::Severity::Error
        }));
    }

    #[test]
    fn planned_implementation_is_catalog_only() {
        let (_tempdir, _workspace, index, _) = verification_fixture(
            "planned",
            &["tests/proof.rs#test=proof"],
            &[],
            r#"#[test]
fn proof() { assert!(true); }
"#,
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        assert!(
            index
                .criteria_to_implementation_targets
                .get(&criterion)
                .is_none_or(Vec::is_empty)
        );
        assert!(
            index
                .all_criteria_to_implementation_targets
                .get(&criterion)
                .is_some_and(|targets| !targets.is_empty())
        );
    }

    #[test]
    fn resolver_outcomes_enter_the_normal_target_diagnostic_model() {
        let tempdir = tempdir().expect("tempdir");
        fs::create_dir_all(tempdir.path().join("spec")).expect("spec dir");
        fs::create_dir_all(tempdir.path().join("docs")).expect("docs dir");
        fs::write(
            tempdir.path().join("docs/guide.md"),
            "# Shared\nfirst\n## Shared\nsecond\n",
        )
        .expect("guide");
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
                "      providers:\n",
                "        markdown: { roots: [docs] }\n",
                "        rust: { roots: [docs] }\n",
                "validation:\n",
                "  preset: standard\n",
                "  limits: { max_ownership_scope_units: 64 }\n",
                "  changed:\n",
                "    require_owned_changes: false\n",
            ),
        )
        .expect("config");
        fs::write(
            tempdir.path().join("spec/feature.yaml"),
            concat!(
                "features:\n",
                "  FEAT-TEST-001:\n",
                "    targets:\n",
                "      ambiguous-heading: docs/guide.md#heading=Shared\n",
                "      second-heading: docs/guide.md#heading=Shared\n",
            ),
        )
        .expect("feature");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-TARGET-002"
                && diagnostic.message.contains("heading Shared is ambiguous")
                && !diagnostic.candidates.is_empty()
                && diagnostic.help.is_some()
        }));
    }

    fn write_generated_binding_workspace(root: &Path) {
        fs::create_dir_all(root.join("spec")).expect("spec dir");
        fs::create_dir_all(root.join("src")).expect("src dir");
        fs::write(
            root.join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace:\n",
                "  spec_roots: [spec]\n",
                "  excludes: []\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers: { html: {} }\n",
                "validation:\n",
                "  preset: standard\n",
                "  limits: { max_ownership_scope_units: 64 }\n",
                "  changed:\n",
                "    require_owned_changes: false\n",
            ),
        )
        .expect("config");
        fs::write(
            root.join("src/generated.html"),
            r#"<main data-generated="yes"></main>"#,
        )
        .expect("artifact");
        fs::write(
            root.join("spec/feature.yaml"),
            "features:\n  FEAT-TEST-001:\n    targets:\n      generated-file:\n        ref: src/generated.html#marker=data-generated%3D%22yes%22\n        generated_from: []\n",
        )
        .expect("feature spec");
    }

    fn init_git_repo(root: &Path) -> String {
        let run = |args: &[&str]| {
            let status = Command::new("git")
                .args(args)
                .current_dir(root)
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?} failed");
        };
        run(&["init"]);
        run(&["config", "user.name", "Codex"]);
        run(&["config", "user.email", "codex@example.com"]);
        run(&["add", "."]);
        run(&["commit", "-m", "baseline"]);
        let output = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(root)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    #[test]
    fn changed_anchors_include_deleted_baseline_anchor_by_repo_path() {
        let baseline_dir = tempdir().expect("baseline dir");
        copy_dir(&fixture_root(), baseline_dir.path());
        let current_dir = tempdir().expect("current dir");
        copy_dir(&fixture_root(), current_dir.path());
        fs::write(
            current_dir.path().join("spec/specification.yaml"),
            r#"requirements:
  REQ-AUTH-001:
    statement: Keep the replacement behavior while removing the old criterion.
"#,
        )
        .unwrap();
        let current_workspace = SpecWorkspace::load(current_dir.path()).unwrap();
        let current_index = current_workspace.index().unwrap();
        let baseline_workspace = SpecWorkspace::load(baseline_dir.path()).unwrap();
        let baseline_index = baseline_workspace.index().unwrap();
        let changed = BTreeSet::from([RepoPath::new("spec/specification.yaml").unwrap()]);
        let anchors = changed_anchors_for_documents(
            &changed,
            &current_workspace,
            &current_index,
            Some(&baseline_workspace),
            Some(&baseline_index),
            LocalAnchorKind::Criterion,
        );
        assert!(anchors.contains(&"REQ-AUTH-001#criterion.default".parse().unwrap()));
    }

    #[test]
    fn planned_feature_ownership_is_rejected() {
        let (tempdir, _, _) = load_fixture_workspace();
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).unwrap().replace(
            "  FEAT-AUTH-001:\n",
            "  FEAT-AUTH-001:\n    status: planned\n    owns: [web/login.ts]\n",
        );
        fs::write(path, source).unwrap();
        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-FEATURE-003"
                && diagnostic.message.contains("planned feature")
        }));
    }

    #[test]
    fn implemented_feature_target_requires_acceptance() {
        let (tempdir, _, _) = load_fixture_workspace();
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path)
            .unwrap()
            .replace("          - spec:FEAT-AUTH-001#target.submit\n", "");
        fs::write(path, source).unwrap();
        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-FEATURE-002"
                && diagnostic
                    .message
                    .contains("has no direct or exposed acceptance criterion")
        }));
    }

    #[test]
    fn implemented_feature_target_cannot_self_verify() {
        let (tempdir, _, _) = load_fixture_workspace();
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).unwrap().replace(
            "verifies: tests/login.rs#test=invalid_credentials",
            "verifies: web/login.ts#symbol=submitLogin",
        );
        fs::write(path, source).unwrap();
        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.rule_id == "MITASE-VERIFICATION-002" })
        );
        let criterion: SpecAnchor = "REQ-AUTH-001#criterion.default".parse().expect("criterion");
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment
            .obligation(&criterion)
            .expect("current proof obligation");
        assert!(obligation.proofs[0].owners.is_empty());
    }

    #[test]
    fn duplicate_exact_owner_does_not_create_a_second_canonical_feature() {
        let (tempdir, _, _) = load_fixture_workspace();
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).unwrap().replace(
            "      operation: openapi.yaml#operation=POST%20/sessions\n",
            "      operation: openapi.yaml#operation=POST%20/sessions\n      duplicate-submit: web/login.ts#symbol=submitLogin\n",
        );
        fs::write(path, source).unwrap();
        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        let owners = index
            .artifact_owners
            .get("typescript:web/login.ts::submitLogin")
            .expect("implementation artifact has owner refs");
        assert_eq!(
            owners
                .iter()
                .map(|owner| owner.binding.item.clone())
                .collect::<BTreeSet<_>>()
                .len(),
            1,
            "multiple target refs in one feature do not invent multiple canonical owners"
        );
    }

    #[test]
    fn ownership_scope_limit_is_not_reduced_by_a_bounded_criterion_probe() {
        let (tempdir, _, _) = load_fixture_workspace();
        let path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&path).unwrap().replace(
            "  FEAT-AUTH-001:\n",
            "  FEAT-AUTH-001:\n    owns: [api/login.rs#module=*]\n",
        );
        fs::write(path, source).unwrap();
        let mut workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        workspace.config.validation.limits.max_ownership_scope_units = 1;
        let index = workspace.index().unwrap();
        assert_eq!(index.ownership_scope_limits.len(), 1);
        assert!(index.assessment_is_partial());
        let result = validate_loaded_workspace(&workspace, &index);
        let scope_diagnostic = result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-SCOPE-002")
            .expect("partial ownership scope is reported");
        assert!(
            scope_diagnostic
                .message
                .contains("exceed the configured limit 1")
        );
        assert_eq!(scope_diagnostic.severity, Severity::Error);

        workspace.config.validation.preset = ValidationPreset::Standard;
        let standard = validate_loaded_workspace(&workspace, &index);
        assert_eq!(
            standard
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-SCOPE-002")
                .expect("standard reports partial scope")
                .severity,
            Severity::Warning
        );
    }

    #[test]
    fn active_production_code_without_current_criteria_is_reported_but_empty_planned_repo_is_valid()
    {
        let code_only = tempdir().expect("code-only workspace");
        fs::create_dir_all(code_only.path().join("docs/mitase")).expect("spec root");
        fs::create_dir_all(code_only.path().join("src")).expect("source root");
        fs::write(
            code_only.path().join("mitase.yaml"),
            "schema: mitase/config/v2\nvalidation:\n  preset: standard\n",
        )
        .expect("config");
        fs::write(code_only.path().join("src/lib.rs"), "pub fn api() {}\n").expect("source");
        let mut workspace = SpecWorkspace::load(code_only.path()).expect("code-only workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        let no_scope = result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-SCOPE-001")
            .expect("active code without obligations is visible");
        assert_eq!(no_scope.severity, Severity::Warning);
        workspace.config.validation.preset = ValidationPreset::Strict;
        assert_eq!(
            validate_loaded_workspace(&workspace, &index)
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-SCOPE-001")
                .expect("strict reports missing scope")
                .severity,
            Severity::Error
        );

        let planned = tempdir().expect("planned workspace");
        fs::create_dir_all(planned.path().join("docs/mitase")).expect("spec root");
        fs::write(
            planned.path().join("mitase.yaml"),
            "schema: mitase/config/v2\nvalidation:\n  preset: strict\n",
        )
        .expect("config");
        fs::write(
            planned.path().join("docs/mitase/planned.yaml"),
            "requirements:\n  REQ-PLANNED-001:\n    status: planned\n    statement: Future API behavior.\n",
        )
        .expect("planned intent");
        let workspace = SpecWorkspace::load(planned.path()).expect("planned-only workspace");
        let index = workspace.index().expect("planned index");
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(
            !result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule_id == "MITASE-SCOPE-001")
        );
    }

    #[test]
    fn cross_feature_ownership_conflicts_are_fixed_graph_errors() {
        let tempdir = tempdir().expect("workspace");
        fs::create_dir_all(tempdir.path().join("docs/mitase")).expect("spec root");
        fs::create_dir_all(tempdir.path().join("src")).expect("source root");
        fs::write(
            tempdir.path().join("mitase.yaml"),
            "schema: mitase/config/v2\n",
        )
        .expect("config");
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "pub fn api() {}\npub fn helper() {}\n",
        )
        .expect("source");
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
        assert_eq!(index.ownership_conflicts.len(), 1);
        let result = validate_loaded_workspace(&workspace, &index);
        let diagnostic = result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-FEATURE-004")
            .expect("canonical Feature ownership conflict is rejected");
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.evidence.len(), 2);
    }

    #[test]
    fn conditional_native_test_is_unknown_evidence_not_an_invalid_reference() {
        let (_tempdir, mut workspace, mut index, _) = verification_fixture(
            "current",
            &["tests/proof.rs#test=proof"],
            &[],
            "#[test]\nfn proof() { assert!(true); }\n",
        );
        let criterion: SpecAnchor = "REQ-TEST-001#criterion.acceptance".parse().unwrap();
        let proof = mitase_spec_model::ProofRef {
            criterion: criterion.clone(),
            id: mitase_spec_model::LocalId("default".into()),
        };
        let target = index.all_proofs_to_verification_targets[&proof][0].clone();
        let identity = index.target_to_artifact.remove(&target).unwrap();
        index
            .conditional_target_to_artifact
            .insert(target.clone(), identity.clone());
        for unit in &mut index.artifact_units {
            if unit.identity == identity {
                unit.reachability = ArtifactReachability::Conditional {
                    profile: "optional-harness".into(),
                };
            }
        }

        let assessment = ProofAssessment::evaluate(&index);
        let claim = assessment.verification_claim(&proof, &target).unwrap();
        assert_eq!(claim.status, VerificationAssessmentStatus::Unknown);
        assert_eq!(
            claim.reason,
            Some(VerificationAssessmentReason::ConditionalTarget)
        );
        let obligation = assessment.obligation(&criterion).unwrap();
        assert!(obligation.proofs[0].owners.is_empty());
        assert_eq!(obligation.proofs[0].unknown_claims, [target]);

        let result = validate_loaded_workspace(&workspace, &index);
        let unknown = result
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-PROOF-005")
            .expect("unknown evidence has its diagnostic");
        assert!(unknown.message.contains("applicability is unknown"));
        assert_eq!(unknown.severity, Severity::Warning);
        assert!(!result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-TARGET-002"
                && diagnostic.primary.path.contains("tests/proof.rs")
        }));
        assert!(!result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-PROOF-002"
                && diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == criterion.to_string())
        }));
        workspace.config.validation.preset = ValidationPreset::Strict;
        assert_eq!(
            validate_loaded_workspace(&workspace, &index)
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-PROOF-005")
                .expect("strict retains unknown evidence diagnostic")
                .severity,
            Severity::Error
        );
    }

    #[test]
    fn cross_facet_implementations_do_not_imply_a_contract() {
        let (tempdir, _, _) = load_fixture_workspace();
        let feature_path = tempdir.path().join("spec/specification.yaml");
        let source = fs::read_to_string(&feature_path).expect("feature source");
        let (feature_source, _) = source
            .split_once("    contracts:\n")
            .expect("fixture contract section");
        let feature_source =
            feature_source.replace("    contract: spec:FEAT-AUTH-001#contract.login-http\n", "");
        fs::write(&feature_path, feature_source).expect("remove explicit fixture contract");

        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let criterion: SpecAnchor = "REQ-AUTH-001#criterion.default"
            .parse()
            .expect("criterion anchor");
        let implementations = index
            .criteria_to_implementations
            .get(&criterion)
            .expect("cross-facet implementation relation");
        let facets = implementations
            .iter()
            .filter_map(|anchor| index.bindings.get(anchor))
            .map(|binding| binding.facet.as_str())
            .collect::<BTreeSet<_>>();
        assert!(facets.len() > 1, "fixture must retain multiple facets");
        assert!(index.contracts.is_empty(), "fixture must have no contracts");

        let result = validate_loaded_workspace(&workspace, &index);
        assert!(
            !result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule_id == "MITASE-CONTRACT-006"),
            "facet count must not create a contract obligation"
        );

        let malformed_contract = source.replace(
            "provider: spec:FEAT-AUTH-001#target.handler",
            "provider: spec:FEAT-AUTH-001#target.missing",
        );
        assert_ne!(
            malformed_contract, source,
            "fixture participant should match"
        );
        fs::write(&feature_path, malformed_contract).expect("malform explicit contract");
        let error = SpecWorkspace::load(tempdir.path())
            .err()
            .expect("unknown participant");
        assert!(error.to_string().contains("unknown feature target"));
    }

    #[test]
    fn language_public_visibility_does_not_create_a_specification_obligation() {
        let tempdir = tempdir().unwrap();
        copy_dir(&fixture_root(), tempdir.path());
        let source_path = tempdir.path().join("api/login.rs");
        let mut source = fs::read_to_string(&source_path).unwrap();
        source.push_str("\npub fn ungoverned() {}\n");
        fs::write(&source_path, source).unwrap();
        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        assert!(index.artifact_units.iter().any(|unit| {
            unit.identity.ends_with("::ungoverned")
                && unit.exposure == mitase_inventory::ArtifactExposure::Public
        }));
        assert!(
            !index
                .anchors
                .keys()
                .any(|anchor| anchor.item.to_string() == "ungoverned")
        );
    }

    #[test]
    fn validate_reports_deleted_criterion_without_artifact_update() {
        let (tempdir, _, _) = load_fixture_workspace();
        let baseline = init_git_repo(tempdir.path());
        fs::write(
            tempdir.path().join("spec/specification.yaml"),
            r#"requirements:
  REQ-AUTH-002:
    statement: Replace the removed requirement with an independent promise.
"#,
        )
        .unwrap();
        let workspace = SpecWorkspace::load(tempdir.path()).unwrap();
        let index = workspace.index().unwrap();
        let changed_files = vec![ChangedFile {
            status: ChangeStatus::Modified,
            old_path: Some(RepoPath::new("spec/specification.yaml").unwrap()),
            new_path: Some(RepoPath::new("spec/specification.yaml").unwrap()),
            hunks: vec![],
        }];
        let result = validate(&ValidationContext {
            config: &workspace.config,
            workspace: &workspace,
            index: &index,
            changed_files: Some(&changed_files),
            reported_changed_files: None,
            revision: None,
            change_base_revision: Some(&baseline),
            baseline: None,
        });
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule_id == "MITASE-CHANGE-003"),
            "diagnostics: {:#?}",
            result.diagnostics
        );
    }

    #[test]
    fn deleted_declared_artifact_uses_baseline_ownership_when_inventory_is_unavailable() {
        let repository = tempdir().expect("temporary repository");
        fs::create_dir_all(repository.path().join("spec")).expect("spec directory");
        fs::write(
            repository.path().join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace:\n",
                "  spec_roots: [spec]\n",
                "  excludes: []\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers:\n",
                "        declared: { roots: [obsolete.txt] }\n",
                "        rust: {}\n",
                "validation:\n",
                "  preset: standard\n",
                "  limits: { max_ownership_scope_units: 64 }\n",
                "  changed:\n",
                "    require_owned_changes: true\n",
            ),
        )
        .expect("config");
        fs::write(repository.path().join("obsolete.txt"), "legacy\n").expect("artifact");
        fs::write(
            repository.path().join("spec/feature.yaml"),
            "features:\n  FEAT-TEST-001:\n    targets: { legacy-artifact: obsolete.txt }\n    owns: [obsolete.txt]\n",
        )
        .expect("feature spec");
        let baseline = init_git_repo(repository.path());
        fs::remove_file(repository.path().join("obsolete.txt")).expect("delete artifact");

        let workspace = SpecWorkspace::load(repository.path()).expect("current workspace");
        let index = workspace.index().expect("current index");
        let changed_files = vec![ChangedFile {
            status: ChangeStatus::Deleted,
            old_path: Some(RepoPath::new("obsolete.txt").unwrap()),
            new_path: None,
            hunks: vec![ChangedRange {
                old_start: 1,
                old_end: 1,
                new_start: 0,
                new_end: 0,
            }],
        }];
        let result = validate(&ValidationContext {
            config: &workspace.config,
            workspace: &workspace,
            index: &index,
            changed_files: Some(&changed_files),
            reported_changed_files: None,
            revision: None,
            change_base_revision: Some(&baseline),
            baseline: None,
        });
        assert!(
            !result.diagnostics.iter().any(|diagnostic| {
                diagnostic.rule_id == "MITASE-CHANGE-001"
                    && diagnostic.message.contains("no ownership binding")
            }),
            "deleted baseline-owned artifact was rejected: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn minimal_config_requires_ownership_for_new_semantic_changes() {
        let repository = tempdir().expect("temporary repository");
        copy_dir(&fixture_root(), repository.path());
        let config_path = repository.path().join("mitase.yaml");
        let config = fs::read_to_string(&config_path)
            .expect("fixture config")
            .replace("    require_owned_changes: true\n", "");
        fs::write(&config_path, config).expect("minimal config");
        fs::write(
            repository.path().join("web/orphan.ts"),
            "export const orphan = () => true;\n",
        )
        .expect("unowned implementation");

        let workspace = SpecWorkspace::load(repository.path()).expect("workspace");
        assert!(workspace.config.validation.changed.require_owned_changes);
        let index = workspace.index().expect("index");
        let changed_files = vec![ChangedFile {
            status: ChangeStatus::Added,
            old_path: None,
            new_path: Some(RepoPath::new("web/orphan.ts").unwrap()),
            hunks: vec![ChangedRange {
                old_start: 0,
                old_end: 0,
                new_start: 1,
                new_end: 1,
            }],
        }];
        let result = validate(&ValidationContext {
            config: &workspace.config,
            workspace: &workspace,
            index: &index,
            changed_files: Some(&changed_files),
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        });

        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-CHANGE-001"
                && diagnostic.message.contains("no ownership binding")
                && diagnostic.primary.path == "web/orphan.ts"
        }));
    }

    #[test]
    fn support_and_inactive_semantic_changes_do_not_require_ownership() {
        for make_support_only in [true, false] {
            let repository = tempdir().expect("temporary repository");
            copy_dir(&fixture_root(), repository.path());
            let config_path = repository.path().join("mitase.yaml");
            let config = fs::read_to_string(&config_path)
                .expect("fixture config")
                .replace("    require_owned_changes: true\n", "");
            fs::write(&config_path, config).expect("minimal config");
            fs::write(
                repository.path().join("web/orphan.ts"),
                "export const orphan = () => true;\n",
            )
            .expect("unowned implementation");

            let workspace = SpecWorkspace::load(repository.path()).expect("workspace");
            assert!(workspace.config.validation.changed.require_owned_changes);
            let mut index = workspace.index().expect("index");
            let changed_units = index
                .artifact_units
                .iter_mut()
                .filter(|unit| unit.path.to_string_lossy() == "web/orphan.ts")
                .collect::<Vec<_>>();
            assert!(
                changed_units
                    .iter()
                    .any(|unit| { !matches!(unit.kind, ArtifactUnitKind::File) })
            );
            for unit in changed_units {
                if make_support_only {
                    unit.exposure = ArtifactExposure::Support;
                } else {
                    unit.reachability = ArtifactReachability::Inactive;
                }
            }
            let changed_files = vec![ChangedFile {
                status: ChangeStatus::Added,
                old_path: None,
                new_path: Some(RepoPath::new("web/orphan.ts").unwrap()),
                hunks: vec![ChangedRange {
                    old_start: 0,
                    old_end: 0,
                    new_start: 1,
                    new_end: 1,
                }],
            }];
            let result = validate(&ValidationContext {
                config: &workspace.config,
                workspace: &workspace,
                index: &index,
                changed_files: Some(&changed_files),
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });

            assert!(
                !result
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.rule_id == "MITASE-CHANGE-001"),
                "support/inactive artifact was rejected: {:?}",
                result.diagnostics
            );
        }
    }

    #[test]
    fn deleted_unowned_semantic_artifact_does_not_require_new_ownership() {
        let repository = tempdir().expect("temporary repository");
        copy_dir(&fixture_root(), repository.path());
        fs::write(
            repository.path().join("api/orphan.rs"),
            "pub fn transitional_orphan() {}\n",
        )
        .expect("orphan artifact");
        let baseline = init_git_repo(repository.path());
        fs::remove_file(repository.path().join("api/orphan.rs")).expect("delete artifact");

        let workspace = SpecWorkspace::load(repository.path()).expect("current workspace");
        let index = workspace.index().expect("current index");
        let changed_files = vec![ChangedFile {
            status: ChangeStatus::Deleted,
            old_path: Some(RepoPath::new("api/orphan.rs").unwrap()),
            new_path: None,
            hunks: vec![ChangedRange {
                old_start: 1,
                old_end: 1,
                new_start: 0,
                new_end: 0,
            }],
        }];
        let result = validate(&ValidationContext {
            config: &workspace.config,
            workspace: &workspace,
            index: &index,
            changed_files: Some(&changed_files),
            reported_changed_files: None,
            revision: None,
            change_base_revision: Some(&baseline),
            baseline: None,
        });
        assert!(
            !result.diagnostics.iter().any(|diagnostic| {
                diagnostic.rule_id == "MITASE-CHANGE-001"
                    && diagnostic.message.contains("no ownership binding")
            }),
            "deleted unowned semantic artifact was rejected: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn generated_binding_without_source_is_rejected() {
        let tempdir = tempdir().expect("tempdir");
        write_generated_binding_workspace(tempdir.path());
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate(&ValidationContext {
            config: &workspace.config,
            workspace: &workspace,
            index: &index,
            changed_files: None,
            reported_changed_files: None,
            revision: None,
            change_base_revision: None,
            baseline: None,
        });
        assert!(
            result
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule_id == "MITASE-GENERATED-001")
        );
    }

    #[test]
    fn every_generated_target_requires_its_own_exact_source_relation() {
        let tempdir = tempdir().expect("tempdir");
        write_generated_binding_workspace(tempdir.path());
        fs::write(
            tempdir.path().join("src/generated.rs"),
            "pub fn source() {}\npub fn generated_a() {}\npub fn generated_b() {}\n",
        )
        .expect("artifacts");
        fs::write(
            tempdir.path().join("spec/feature.yaml"),
            concat!(
                "features:\n",
                "  FEAT-TEST-001:\n",
                "    targets:\n",
                "      source: src/generated.rs#symbol=source\n",
                "      generated-a:\n",
                "        ref: src/generated.rs#symbol=generated_a\n",
                "        generated_from: [spec:FEAT-TEST-001#target.source]\n",
                "      generated-b:\n",
                "        ref: src/generated.rs#symbol=generated_b\n",
                "        generated_from: []\n",
            ),
        )
        .expect("feature spec");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-GENERATED-001"
                && diagnostic.message.contains("generated-b")
        }));
        assert!(!result.diagnostics.iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-GENERATED-001"
                && diagnostic.message.contains("generated-a")
        }));
    }

    #[test]
    fn non_file_targets_ignore_same_file_sibling_changes() {
        let resolved = ResolvedTarget {
            identity: "typescript:web/login.ts::submitLogin".to_string(),
            path: PathBuf::from("web/login.ts"),
            description: "symbols submitLogin".to_string(),
            symbols: vec!["submitLogin".to_string()],
            content_hash: "sha256:1".to_string(),
            bytes: 64,
            byte_start: 0,
            byte_end: 64,
            line_start: 1,
            line_end: 1,
            excerpt: "export function submitLogin() {}\n".to_string(),
            excerpt_hash: "sha256:1".to_string(),
        };
        let unrelated_change = ChangedFile {
            status: ChangeStatus::Modified,
            old_path: Some(RepoPath::new("web/login.ts").unwrap()),
            new_path: Some(RepoPath::new("web/login.ts").unwrap()),
            hunks: vec![ChangedRange {
                old_start: 4,
                old_end: 4,
                new_start: 4,
                new_end: 4,
            }],
        };
        assert!(!changed_file_impacts_target(
            TargetRangeSide::Old,
            "web/login.ts",
            Some(&resolved),
            &unrelated_change,
        ));
    }

    #[test]
    fn file_targets_remain_path_based() {
        let changed = ChangedFile {
            status: ChangeStatus::Modified,
            old_path: Some(RepoPath::new("web/login.ts").unwrap()),
            new_path: Some(RepoPath::new("web/login.ts").unwrap()),
            hunks: vec![],
        };
        assert!(changed_file_impacts_target(
            TargetRangeSide::Old,
            "web/login.ts",
            None,
            &changed,
        ));
    }

    #[test]
    fn target_relation_preserves_canonical_claim_identity() {
        let target: BoundTargetRef = "FEAT-TEST-001#binding.implementation/target.source"
            .parse()
            .unwrap();
        let criterion: SpecAnchor = "FEAT-TEST-001#criterion.contract".parse().unwrap();
        let relation = target_relation(
            &target,
            &TargetClaim::Satisfies {
                criterion: criterion.clone(),
            },
        )
        .expect("satisfies claim has a relation");

        assert_eq!(relation.relation, "satisfies");
        assert_eq!(relation.source.kind, "bound-target");
        assert_eq!(relation.source.value, target.to_string());
        assert_eq!(relation.targets[0].kind, "spec-anchor");
        assert_eq!(relation.targets[0].value, criterion.to_string());
    }

    #[test]
    fn generated_relation_preserves_all_source_targets() {
        let target: BoundTargetRef = "FEAT-TEST-001#binding.generated/target.output"
            .parse()
            .unwrap();
        let source_a: BoundTargetRef = "FEAT-TEST-001#binding.implementation/target.source-a"
            .parse()
            .unwrap();
        let source_b: BoundTargetRef = "FEAT-TEST-001#binding.implementation/target.source-b"
            .parse()
            .unwrap();
        let relation = target_relation(
            &target,
            &TargetClaim::GeneratedFrom {
                targets: vec![source_a.clone(), source_b.clone()],
            },
        )
        .expect("generated-from claim has source targets");

        assert_eq!(relation.relation, "generated-from");
        assert_eq!(
            relation
                .targets
                .iter()
                .map(|subject| subject.value.as_str())
                .collect::<Vec<_>>(),
            vec![source_a.to_string(), source_b.to_string()]
        );
    }

    fn write_quality_workspace_base(root: &Path, implementation: &str) {
        fs::create_dir_all(root.join("spec")).expect("spec dir");
        fs::create_dir_all(root.join("src")).expect("src dir");
        fs::create_dir_all(root.join("docs")).expect("docs dir");
        fs::write(
            root.join("mitase.yaml"),
            concat!(
                "schema: mitase/config/v2\n",
                "workspace:\n",
                "  spec_roots: [spec]\n",
                "  excludes: []\n",
                "inventory:\n",
                "  active_profile: default\n",
                "  profiles:\n",
                "    - id: default\n",
                "      providers:\n",
                "        rust: { mode: test, include_tests: true }\n",
                "        markdown: { roots: [docs] }\n",
                "validation:\n",
                "  preset: standard\n",
                "  limits: { max_ownership_scope_units: 64 }\n",
                "  changed: { require_owned_changes: false }\n",
            ),
        )
        .expect("config");
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"quality-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .expect("manifest");
        fs::write(root.join("src/lib.rs"), implementation).expect("implementation");
        fs::write(root.join("docs/guide.md"), "# Guide\n").expect("verification artifact");
    }

    fn quality_fixture() -> (TempDir, SpecWorkspace, SpecIndex) {
        let tempdir = tempdir().expect("tempdir");
        write_quality_workspace_base(tempdir.path(), "pub fn implementation() {}\n");
        fs::write(
            tempdir.path().join("spec/philosophy.yaml"),
            "philosophies:\n  PHIL-QUALITY-001:\n    statement: Each layer preserves meaning its neighbors do not express.\n    applies_to: [product]\n",
        )
        .expect("philosophy fixture");
        fs::write(
            tempdir.path().join("spec/policy.yaml"),
            "policies:\n  POL-QUALITY-001:\n    description: Dashboard failures expose one generic response to every caller in every region.\n    rules:\n      generic-response:\n        statement: Dashboard failures expose one generic response to every caller in every region.\n        governed_by: [PHIL-QUALITY-001#principle.default]\n        applies_to: [implementation]\n      japanese-response:\n        statement: ダッシュボードの失敗はすべての呼び出し元に対して汎用的な応答を返すものとする\n        governed_by: [PHIL-QUALITY-001#principle.default]\n        applies_to: [implementation]\n      short-rule:\n        statement: Must be secure.\n        governed_by: [PHIL-QUALITY-001#principle.default]\n        applies_to: [implementation]\n  POL-QUALITY-002:\n    description: Contributors rotate credentials on a documented schedule.\n    statement: Credentials must rotate before the documented expiry window closes.\n    governed_by: [PHIL-QUALITY-001#principle.default]\n    applies_to: [implementation]\n  POL-QUALITY-003:\n    statement: Every release records its provenance in the release manifest for audit purposes.\n    governed_by: [PHIL-QUALITY-001#principle.default]\n    applies_to: [implementation]\n",
        )
        .expect("policy fixture");
        fs::write(
            tempdir.path().join("spec/requirement.yaml"),
            "requirements:\n  REQ-QUALITY-001:\n    description: Dashboard failures share the generic shape.\n    criteria:\n      echo:\n        statement: dashboard failures expose one generic response to every caller in every region.\n        governed_by: [POL-QUALITY-001#rule.generic-response]\n      japanese-echo:\n        statement: 「ダッシュボードの失敗は、すべての呼び出し元に対して汎用的な応答を返すものとする。」\n        governed_by: [POL-QUALITY-001#rule.japanese-response]\n      ungoverned-echo:\n        statement: Dashboard failures expose one generic response to every caller in every region.\n      negated-echo:\n        statement: Dashboard failures must never expose one generic response to any caller in any region.\n        governed_by: [POL-QUALITY-001#rule.generic-response]\n      short-echo:\n        statement: Must be secure.\n        governed_by: [POL-QUALITY-001#rule.short-rule]\n",
        )
        .expect("requirement fixture");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        (tempdir, workspace, index)
    }

    fn quality_diagnostics(result: &WorkspaceValidationResult) -> Vec<&Diagnostic> {
        result
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.rule_id.starts_with("MITASE-QUALITY-"))
            .collect()
    }

    fn quality_graph_fixture() -> (TempDir, SpecWorkspace, SpecIndex) {
        let tempdir = tempdir().expect("tempdir");
        write_quality_workspace_base(
            tempdir.path(),
            concat!(
                "pub fn frag_a() {}\n",
                "pub fn frag_b() {}\n",
                "pub fn frag_c() {}\n",
                "pub fn frag_d() {}\n",
                "pub fn frag_e() {}\n",
                "pub fn frag_f() {}\n",
                "pub fn cohesive() {}\n",
                "pub fn duplicate() {}\n",
                "pub fn duplicate_other() {}\n",
                "pub fn contract_a_source() {}\n",
                "pub fn contract_a_participant() {}\n",
                "pub fn contract_a_second_participant() {}\n",
                "pub fn contract_b_source() {}\n",
                "pub fn contract_b_participant() {}\n",
                "pub fn contract_b_second_participant() {}\n",
                "pub fn twin_a() {}\n",
                "pub fn twin_b() {}\n",
                "pub fn q2_solo() {}\n",
                "pub fn q2_guarded() {}\n",
                "pub fn q2_coin() {}\n",
                "pub fn q2_multi() {}\n",
            ),
        );
        fs::write(
            tempdir.path().join("spec/philosophy.yaml"),
            "philosophies:\n  PHIL-Q-001:\n    statement: Implementation groups reveal requirement cohesion.\n",
        )
        .expect("philosophy fixture");
        fs::write(
            tempdir.path().join("spec/policy.yaml"),
            concat!(
                "policies:\n",
                "  POL-Q-001:\n",
                "    rules:\n",
                "      common:\n",
                "        statement: Shared widget decisions must pass through the documented widget review before release.\n",
                "        governed_by: [PHIL-Q-001#principle.default]\n",
                "      other:\n",
                "        statement: Widget telemetry must use the documented channel with sampling enabled.\n",
                "        governed_by: [PHIL-Q-001#principle.default]\n",
            ),
        )
        .expect("policy fixture");
        fs::write(
            tempdir.path().join("spec/one-off-policy.yaml"),
            concat!(
                "policies:\n",
                "  POL-Q2-001:\n",
                "    rules:\n",
                "      solo:\n",
                "        statement: Widget digests must bundle at most 4 entries per signed envelope for offline review.\n",
                "        enforced_by: [src/lib.rs#symbol=q2_solo]\n",
                "      guarded:\n",
                "        statement: Secrets must never leave the encrypted vault boundary under any circumstance.\n",
                "        enforced_by: [src/lib.rs#symbol=q2_guarded]\n",
                "      coincidental:\n",
                "        statement: Widget badges must refresh at most 4 times per session cycle.\n",
                "        enforced_by: [src/lib.rs#symbol=q2_coin]\n",
                "      multi:\n",
                "        statement: Widget labels must follow glossary v2 for every release.\n",
                "        enforced_by: [src/lib.rs#symbol=q2_multi]\n",
            ),
        )
        .expect("one-off policy fixture");

        let requirements_path = tempdir.path().join("spec/requirement.yaml");
        let mut requirements = String::from("requirements:\n");
        let mut append = |id: &str, status: &str, rows: Vec<(String, String, Option<String>)>| {
            requirements.push_str(&format!("  {id}:\n"));
            if status == "planned" {
                requirements.push_str("    status: planned\n");
            }
            if rows.len() == 1 {
                let (_, statement, relation) = rows.into_iter().next().expect("one row");
                requirements.push_str(&format!("    statement: {statement}\n"));
                if let Some(relation) = relation {
                    for field in relation.lines() {
                        requirements.push_str(&format!("    {}\n", field.trim()));
                    }
                }
            } else {
                requirements.push_str("    criteria:\n");
                for (criterion, statement, relation) in rows {
                    requirements.push_str(&format!(
                        "      {criterion}:\n        statement: {statement}\n"
                    ));
                    if let Some(relation) = relation {
                        requirements.push_str(&format!("        {relation}\n"));
                    }
                }
            }
        };
        let fragmented_statements = [
            "Widget archives must open with the most recent entry visible without scrolling.",
            "Widget archives must preserve the visible entry across a manual refresh cycle.",
            "Widget exports must carry the originating form label for every retained entry.",
            "Widget exports must record the export moment alongside the entry payload.",
            "Widget restores must keep the archive readable while a restore is in progress.",
            "Widget restores must leave an audit note whenever a draft is replaced.",
        ];
        let targets = ["a1", "a2", "b1", "b2", "c1", "c2"];
        append(
            "REQ-Q-001",
            "current",
            fragmented_statements
                .iter()
                .enumerate()
                .map(|(i, statement)| {
                    let target = targets[i];
                    let feature = match i / 2 { 0 => "FEAT-Q-A", 1 => "FEAT-Q-B", _ => "FEAT-Q-C" };
                    (
                        format!("frag-{}", i + 1),
                        format!("'{statement}'"),
                        Some(format!("governed_by: [POL-Q-001#rule.common]\n        implements: spec:{feature}#target.{target}")),
                    )
                })
                .collect(),
        );
        let cohesive = (1..=6).map(|i| (
            format!("coh-{i}"),
            format!("'Widget search must support behavior {i} with the cohesive search implementation.'"),
            Some("governed_by: [POL-Q-001#rule.common]\n        implements: spec:FEAT-Q-COH#target.search".into()),
        )).collect();
        append("REQ-Q-002", "current", cohesive);
        let planned = (1..=6).map(|i| (
            format!("plan-{i}"),
            format!("'Planned widget synchronization behavior {i} remains outside the current release.'"),
            Some("governed_by: [POL-Q-001#rule.common]".into()),
        )).collect();
        append("REQ-Q-003", "planned", planned);
        let unresolved = (1..=6)
            .map(|i| {
                (
                    format!("abs-{i}"),
                    format!(
                        "'Retired widget badge behavior {i} has no current implementation target.'"
                    ),
                    Some("governed_by: [POL-Q-001#rule.common]".into()),
                )
            })
            .collect();
        append("REQ-Q-004", "current", unresolved);
        let sparse = (1..=6).map(|i| (
            format!("sparse-{i}"),
            format!("'Sparse widget filter behavior {i} remains grouped under one implementation.'"),
            Some("governed_by: [POL-Q-001#rule.common]\n        implements: spec:FEAT-Q-SPARSE#target.filters".into()),
        )).collect();
        append("REQ-Q-005", "current", sparse);
        append(
            "REQ-Q-016",
            "current",
            vec![(
                "harness-ready".into(),
                "'The graph fixture harness must expose one entry point for every proof run.'"
                    .into(),
                Some("governed_by: [POL-Q-001#rule.common]".into()),
            )],
        );
        fs::write(requirements_path, requirements).expect("requirement fixture");

        let duplicate_path = tempdir.path().join("spec/duplicates.yaml");
        fs::write(
            duplicate_path,
            concat!(
                "requirements:\n",
                "  REQ-Q-010:\n",
                "    statement: Widget archives must retain every entry exactly as submitted with no silent mutation.\n",
                "    governed_by: [POL-Q-001#rule.common]\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-011:\n",
                "    statement: Widget archives must retain every entry exactly as submitted with no silent mutation.\n",
                "    governed_by: [POL-Q-001#rule.common]\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-012:\n",
                "    statement: Widget archives must retain every entry exactly as submitted with no silent mutation.\n",
                "    governed_by: [POL-Q-001#rule.other]\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-013:\n",
                "    statement: Widget exports must include the originating form label for every retained entry.\n",
                "    governed_by: [POL-Q-001#rule.common]\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-014:\n",
                "    statement: Widget exports must include a distinct color for every retained entry.\n",
                "    governed_by: [POL-Q-001#rule.common]\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-015:\n",
                "    statement: Widget archives must retain every entry exactly as submitted with no silent mutation.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-018:\n",
                "    statement: Widget archives must retain every entry exactly as submitted with no silent mutation.\n",
                "    implements: spec:FEAT-Q-DUP#target.other-archive\n",
                "  REQ-Q-019:\n",
                "    criteria:\n",
                "      first:\n",
                "        statement: One current implementation preserves this duplicated criterion exactly.\n",
                "        implements: spec:FEAT-Q-DUP#target.archive\n",
                "      second:\n",
                "        statement: One current implementation preserves this duplicated criterion exactly.\n",
                "        implements: spec:FEAT-Q-DUP#target.archive\n",
                "  REQ-Q-020:\n",
                "    statement: Independent protocol boundaries preserve the same exact guarantee at the shared implementation.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-a\n",
                "  REQ-Q-021:\n",
                "    statement: Independent protocol boundaries preserve the same exact guarantee at the shared implementation.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-b\n",
                "  REQ-Q-022:\n",
                "    statement: One shared contract must retain a single identical current obligation across its exact implementation.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-a\n",
                "  REQ-Q-023:\n",
                "    statement: One shared contract must retain a single identical current obligation across its exact implementation.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-a\n",
                "  REQ-Q-024:\n",
                "    statement: New identifiers cannot turn a copied contract into a distinct guarantee boundary.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-c\n",
                "  REQ-Q-025:\n",
                "    statement: New identifiers cannot turn a copied contract into a distinct guarantee boundary.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-d\n",
                "  REQ-Q-026:\n",
                "    statement: Two proof labels cannot create independent contracts for one guarantee.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-c\n",
                "    proofs:\n",
                "      primary:\n",
                "        scope: spec:FEAT-Q-DUP#target.contract-a-participant\n",
                "      alias:\n",
                "        scope: spec:FEAT-Q-DUP#target.contract-a-participant-alias\n",
                "  REQ-Q-027:\n",
                "    statement: New identifiers cannot turn a copied contract into a distinct guarantee boundary.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-e\n",
                "  REQ-Q-028:\n",
                "    statement: New identifiers cannot turn a copied contract into a distinct guarantee boundary.\n",
                "    implements: spec:FEAT-Q-DUP#target.archive\n",
                "    contract: spec:FEAT-Q-DUP#contract.boundary-f\n",
                "  REQ-Q2-001:\n",
                "    statement: Widget digests must bundle at most 4 entries per signed envelope for offline review.\n",
                "    governed_by: [POL-Q2-001#rule.solo]\n",
                "    implements: spec:FEAT-Q2#target.solo\n",
                "  REQ-Q2-002:\n",
                "    statement: A secure vault boundary must protect the repository token at all times.\n",
                "    governed_by: [POL-Q2-001#rule.guarded]\n",
                "    implements: spec:FEAT-Q2#target.guarded\n",
                "  REQ-Q2-003:\n",
                "    statement: A secure and careful handling process must protect all user data everywhere.\n",
                "    governed_by: [POL-Q2-001#rule.coincidental]\n",
                "    implements: spec:FEAT-Q2#target.coin\n",
                "  REQ-Q2-004:\n",
                "    statement: Widget labels must support the glossary in every published release.\n",
                "    governed_by: [POL-Q2-001#rule.multi]\n",
                "    implements: spec:FEAT-Q2#target.multi\n",
                "  REQ-Q2-005:\n",
                "    statement: Widget labels must match the glossary for all shipped releases.\n",
                "    governed_by: [POL-Q2-001#rule.multi]\n",
                "    implements: spec:FEAT-Q2#target.multi\n",
            ),
        )
        .expect("duplicate requirements fixture");

        let features = concat!(
            "features:\n",
            "  FEAT-Q-A:\n    targets: { a1: src/lib.rs#symbol=frag_a, a2: src/lib.rs#symbol=frag_b }\n",
            "  FEAT-Q-B:\n    targets: { b1: src/lib.rs#symbol=frag_c, b2: src/lib.rs#symbol=frag_d }\n",
            "  FEAT-Q-C:\n    targets: { c1: src/lib.rs#symbol=frag_e, c2: src/lib.rs#symbol=frag_f }\n",
            "  FEAT-Q-COH:\n    targets: { search: src/lib.rs#symbol=cohesive }\n",
            "  FEAT-Q-SPARSE:\n    targets: { filters: src/lib.rs#symbol=cohesive }\n",
            "  FEAT-Q-DUP:\n",
            "    targets:\n",
            "      archive: src/lib.rs#symbol=duplicate\n",
            "      other-archive: src/lib.rs#symbol=duplicate_other\n",
            "      contract-a-source: src/lib.rs#symbol=contract_a_source\n",
            "      contract-a-participant: src/lib.rs#symbol=contract_a_participant\n",
            "      contract-a-participant-alias: src/lib.rs#symbol=contract_a_participant\n",
            "      contract-a-second-participant: src/lib.rs#symbol=contract_a_second_participant\n",
            "      contract-a-third-participant: src/lib.rs#symbol=contract_b_participant\n",
            "      contract-b-source: src/lib.rs#symbol=contract_b_source\n",
            "      contract-b-participant: src/lib.rs#symbol=contract_b_participant\n",
            "      contract-b-second-participant: src/lib.rs#symbol=contract_b_second_participant\n",
            "    contracts:\n",
            "      boundary-a:\n",
            "        source: spec:FEAT-Q-DUP#target.contract-a-source\n",
            "        participants: { service: spec:FEAT-Q-DUP#target.contract-a-participant, repository: spec:FEAT-Q-DUP#target.contract-a-second-participant }\n",
            "      boundary-b:\n",
            "        source: spec:FEAT-Q-DUP#target.contract-b-source\n",
            "        participants: { service: spec:FEAT-Q-DUP#target.contract-b-participant, repository: spec:FEAT-Q-DUP#target.contract-b-second-participant }\n",
            "      boundary-c:\n",
            "        source: spec:FEAT-Q-DUP#target.contract-a-source\n",
            "        participants: { service: spec:FEAT-Q-DUP#target.contract-a-participant, repository: spec:FEAT-Q-DUP#target.contract-a-second-participant }\n",
            "      boundary-d:\n",
            "        kind: http\n",
            "        source: spec:FEAT-Q-DUP#target.contract-a-source\n",
            "        participants: { client: spec:FEAT-Q-DUP#target.contract-a-participant-alias, repository: spec:FEAT-Q-DUP#target.contract-a-second-participant, observer: spec:FEAT-Q-DUP#target.contract-a-participant }\n",
            "      boundary-e:\n",
            "        source: spec:FEAT-Q-DUP#target.contract-a-source\n",
            "        participants: { service: spec:FEAT-Q-DUP#target.contract-a-participant, repository: spec:FEAT-Q-DUP#target.contract-a-second-participant, extension: spec:FEAT-Q-DUP#target.contract-a-third-participant }\n",
            "      boundary-f:\n",
            "        source: spec:FEAT-Q-DUP#target.contract-a-source\n",
            "        participants: { service: spec:FEAT-Q-DUP#target.contract-a-second-participant, extension: spec:FEAT-Q-DUP#target.contract-a-third-participant }\n",
            "  FEAT-Q2:\n    targets:\n      solo: src/lib.rs#symbol=q2_solo\n      guarded: src/lib.rs#symbol=q2_guarded\n      coin: src/lib.rs#symbol=q2_coin\n      multi: src/lib.rs#symbol=q2_multi\n",
        );
        fs::write(tempdir.path().join("spec/features.yaml"), features).expect("feature fixture");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        (tempdir, workspace, index)
    }

    fn quality_codes(result: &WorkspaceValidationResult, code: &str) -> Vec<String> {
        quality_diagnostics(result)
            .into_iter()
            .filter(|diagnostic| diagnostic.rule_id == code)
            .filter_map(|diagnostic| {
                diagnostic
                    .subject
                    .as_ref()
                    .map(|subject| subject.value.clone())
            })
            .collect()
    }

    #[test]
    fn quality_fragmented_requirement_reports_components() {
        let (_tempdir, workspace, index) = quality_graph_fixture();
        for preset in [ValidationPreset::Standard, ValidationPreset::Strict] {
            let result = validate(&ValidationContext {
                config: &workspace.config,
                workspace: &workspace,
                index: &index,
                changed_files: None,
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });
            let fragmented: Vec<&Diagnostic> = quality_diagnostics(&result)
                .into_iter()
                .filter(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-003")
                .collect();
            assert_eq!(
                fragmented
                    .iter()
                    .filter_map(|diagnostic| diagnostic
                        .subject
                        .as_ref()
                        .map(|subject| subject.value.as_str()))
                    .collect::<Vec<_>>(),
                ["REQ-Q-001"],
                "only the fragmented requirement fires in {preset:?}"
            );
            let finding = fragmented[0];
            assert_eq!(finding.phase, ValidationPhase::Graph);
            assert_eq!(finding.severity, mitase_diagnostics::Severity::Warning);
            assert!(finding.primary.path.ends_with("spec/requirement.yaml"));
            assert_eq!(
                finding
                    .evidence
                    .iter()
                    .map(|evidence| (evidence.kind.as_str(), evidence.value.as_str()))
                    .collect::<Vec<_>>(),
                [
                    ("criteria_count", "6"),
                    ("component_count", "3"),
                    ("largest_component", "2/6"),
                    ("implementation_owners", "FEAT-Q-A,FEAT-Q-B,FEAT-Q-C"),
                ]
            );
            assert!(
                finding
                    .help
                    .as_deref()
                    .unwrap_or("")
                    .contains("splitting this Requirement")
            );
            assert!(
                quality_diagnostics(&result).iter().all(|diagnostic| {
                    diagnostic.severity != mitase_diagnostics::Severity::Error
                }),
                "quality findings must not become errors in {preset:?}"
            );
        }
    }

    #[test]
    fn quality_duplicate_obligation_uses_exact_text_and_current_target_without_policy() {
        let (_tempdir, workspace, index) = quality_graph_fixture();
        let result = validate_loaded_workspace(&workspace, &index);
        let duplicates: Vec<&Diagnostic> = quality_diagnostics(&result)
            .into_iter()
            .filter(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-004")
            .collect();
        assert_eq!(
            duplicates.len(),
            12,
            "all pairs with exact text and the same current implementation fire: {:?}",
            duplicates
                .iter()
                .map(|diagnostic| (
                    diagnostic
                        .subject
                        .as_ref()
                        .map(|subject| subject.value.as_str()),
                    diagnostic
                        .reference
                        .as_ref()
                        .map(|reference| reference.value.as_str())
                ))
                .collect::<Vec<_>>()
        );
        let has_duplicate_pair = |first: &str, second: &str| {
            duplicates.iter().any(|diagnostic| {
                let subject = diagnostic
                    .subject
                    .as_ref()
                    .map(|subject| subject.value.as_str());
                let reference = diagnostic
                    .reference
                    .as_ref()
                    .map(|reference| reference.value.as_str());
                (subject == Some(first) && reference == Some(second))
                    || (subject == Some(second) && reference == Some(first))
            })
        };
        let finding = duplicates
            .iter()
            .copied()
            .find(|diagnostic| {
                diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == "REQ-Q-010#criterion.default")
                    && diagnostic
                        .reference
                        .as_ref()
                        .is_some_and(|reference| reference.value == "REQ-Q-011#criterion.default")
            })
            .expect("shared-policy pair remains visible");
        assert_eq!(
            finding
                .subject
                .as_ref()
                .map(|subject| subject.value.as_str()),
            Some("REQ-Q-010#criterion.default")
        );
        assert_eq!(
            finding
                .reference
                .as_ref()
                .map(|reference| reference.value.as_str()),
            Some("REQ-Q-011#criterion.default")
        );
        assert_eq!(finding.phase, ValidationPhase::Graph);
        assert_eq!(finding.severity, mitase_diagnostics::Severity::Warning);
        assert_eq!(
            finding
                .relation
                .as_ref()
                .map(|relation| relation.relation.as_str()),
            Some("duplicates")
        );
        assert!(
            finding
                .related
                .iter()
                .any(|related| related.location.path.ends_with("spec/policy.yaml"))
        );
        let evidence = finding
            .evidence
            .iter()
            .map(|evidence| (evidence.kind.as_str(), evidence.value.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(evidence[0], ("normalized_statement_equal", "true"));
        assert_eq!(evidence[1].0, "shared_implementation_boundary");
        assert_eq!(evidence[2].0, "common_policy_rule");
        assert!(evidence[2].1.contains("POL-Q-001#rule.common"));
        assert!(
            finding
                .help
                .as_deref()
                .unwrap_or("")
                .contains("independently needed obligations")
        );
        assert!(duplicates.iter().any(|diagnostic| {
            diagnostic
                .subject
                .as_ref()
                .is_some_and(|subject| subject.value == "REQ-Q-019#criterion.first")
                && diagnostic
                    .reference
                    .as_ref()
                    .is_some_and(|reference| reference.value == "REQ-Q-019#criterion.second")
        }));

        let no_policy = duplicates
            .iter()
            .copied()
            .find(|diagnostic| {
                diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == "REQ-Q-010#criterion.default")
                    && diagnostic
                        .reference
                        .as_ref()
                        .is_some_and(|reference| reference.value == "REQ-Q-015#criterion.default")
            })
            .expect("Policy-free duplicate is detected");
        assert!(no_policy.related.is_empty());
        assert!(
            no_policy
                .evidence
                .iter()
                .any(|evidence| { evidence.kind == "shared_implementation_boundary" })
        );
        assert!(
            no_policy
                .evidence
                .iter()
                .all(|evidence| evidence.kind != "common_policy_rule")
        );
        assert!(
            !duplicates.iter().any(|diagnostic| {
                diagnostic
                    .reference
                    .as_ref()
                    .is_some_and(|reference| reference.value == "REQ-Q-018#criterion.default")
            }),
            "same text with a different current implementation stays silent"
        );

        let mut strict_workspace = workspace.clone();
        strict_workspace.config.validation.preset = ValidationPreset::Strict;
        let strict_result = validate_loaded_workspace(&strict_workspace, &index);
        let strict_duplicates: Vec<&Diagnostic> = quality_diagnostics(&strict_result)
            .into_iter()
            .filter(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-004")
            .collect();
        assert_eq!(strict_duplicates.len(), duplicates.len());
        assert!(
            strict_duplicates
                .iter()
                .all(|diagnostic| diagnostic.severity == mitase_diagnostics::Severity::Error)
        );
        assert_eq!(
            strict_duplicates
                .iter()
                .map(|diagnostic| (
                    diagnostic
                        .subject
                        .as_ref()
                        .map(|subject| subject.value.as_str()),
                    diagnostic
                        .reference
                        .as_ref()
                        .map(|reference| reference.value.as_str()),
                ))
                .collect::<Vec<_>>(),
            duplicates
                .iter()
                .map(|diagnostic| (
                    diagnostic
                        .subject
                        .as_ref()
                        .map(|subject| subject.value.as_str()),
                    diagnostic
                        .reference
                        .as_ref()
                        .map(|reference| reference.value.as_str()),
                ))
                .collect::<Vec<_>>(),
            "the preset changes severity without changing the duplicate graph"
        );
        assert!(
            duplicates.iter().any(|diagnostic| {
                diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == "REQ-Q-022#criterion.default")
                    && diagnostic
                        .reference
                        .as_ref()
                        .is_some_and(|reference| reference.value == "REQ-Q-023#criterion.default")
            }),
            "a shared Contract does not hide a duplicate obligation"
        );
        assert!(
            duplicates.iter().any(|diagnostic| {
                diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == "REQ-Q-024#criterion.default")
                    && diagnostic
                        .reference
                        .as_ref()
                        .is_some_and(|reference| reference.value == "REQ-Q-025#criterion.default")
            }),
            "renaming an otherwise identical Contract does not create a new boundary"
        );
        assert!(
            duplicates.iter().any(|diagnostic| {
                diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == "REQ-Q-024#criterion.default")
                    && diagnostic
                        .reference
                        .as_ref()
                        .is_some_and(|reference| reference.value == "REQ-Q-025#criterion.default")
            }),
            "kind, role, alias, order, and repeated participant labels cannot create an independent Contract boundary"
        );
        assert!(has_duplicate_pair(
            "REQ-Q-024#criterion.default",
            "REQ-Q-027#criterion.default"
        ));
        assert!(has_duplicate_pair(
            "REQ-Q-027#criterion.default",
            "REQ-Q-028#criterion.default"
        ));
        assert!(
            !has_duplicate_pair("REQ-Q-024#criterion.default", "REQ-Q-028#criterion.default"),
            "same-source Contract boundaries with unique participants on both sides are independent"
        );
        assert!(
            duplicates.iter().all(|diagnostic| {
                [diagnostic.subject.as_ref(), diagnostic.reference.as_ref()]
                    .into_iter()
                    .flatten()
                    .all(|anchor| {
                        !matches!(
                            anchor.value.as_str(),
                            "REQ-Q-020#criterion.default" | "REQ-Q-021#criterion.default"
                        )
                    })
            }),
            "separate Contract boundaries are not duplicate obligations"
        );
    }

    #[test]
    fn quality_duplicate_obligation_detects_parent_and_nested_symbol_scopes() {
        let (tempdir, _, _, _) = verification_fixture("current", &[], &[], "");
        fs::write(
            tempdir.path().join("src/lib.rs"),
            "pub mod store { pub fn save() {} }\n",
        )
        .expect("write nested implementation scopes");
        fs::write(
            tempdir.path().join("spec/specification.yaml"),
            concat!(
                "requirements:\n",
                "  REQ-Q-DUP-001:\n",
                "    criteria:\n",
                "      module:\n",
                "        statement: The accepted command preserves an append-only durable history across retries.\n",
                "        implements: spec:FEAT-Q-DUP-001#target.module\n",
                "      save:\n",
                "        statement: The accepted command preserves an append-only durable history across retries.\n",
                "        implements: spec:FEAT-Q-DUP-001#target.save\n",
                "features:\n",
                "  FEAT-Q-DUP-001:\n",
                "    targets:\n",
                "      module: src/lib.rs#symbol=store\n",
                "      save: src/lib.rs#symbol=store%3A%3Asave\n",
            ),
        )
        .expect("write duplicate obligations");
        let workspace = SpecWorkspace::load(tempdir.path()).expect("workspace");
        let index = workspace.index().expect("index");
        let result = validate_loaded_workspace(&workspace, &index);
        let duplicate = quality_diagnostics(&result)
            .into_iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-004")
            .expect("nested implementation scopes must not evade duplicate detection");
        assert_eq!(
            duplicate
                .subject
                .as_ref()
                .map(|subject| subject.value.as_str()),
            Some("REQ-Q-DUP-001#criterion.module")
        );
        assert!(duplicate.evidence.iter().any(|evidence| {
            evidence.kind == "shared_implementation_boundary"
                && evidence.value.contains("contains or is contained by")
        }));
    }

    #[test]
    fn unresolved_contract_cannot_suppress_duplicate_obligation() {
        let (_tempdir, workspace, mut index) = quality_graph_fixture();
        let alias = index
            .target_to_artifact
            .keys()
            .find(|target| {
                target
                    .to_string()
                    .ends_with("target.contract-a-participant-alias")
            })
            .cloned()
            .expect("contract participant alias");
        index.target_to_artifact.remove(&alias);

        let result = validate_loaded_workspace(&workspace, &index);
        assert!(quality_diagnostics(&result).iter().any(|diagnostic| {
            diagnostic.rule_id == "MITASE-QUALITY-004"
                && diagnostic
                    .subject
                    .as_ref()
                    .is_some_and(|subject| subject.value == "REQ-Q-024#criterion.default")
                && diagnostic
                    .reference
                    .as_ref()
                    .is_some_and(|reference| reference.value == "REQ-Q-025#criterion.default")
        }));
    }

    #[test]
    fn contract_alias_scopes_share_one_canonical_proof_boundary() {
        let (_tempdir, _workspace, index) = quality_graph_fixture();
        let criterion: SpecAnchor = "REQ-Q-026#criterion.default".parse().unwrap();
        let assessment = ProofAssessment::evaluate(&index);
        let obligation = assessment.obligation(&criterion).expect("criterion proof");
        assert_eq!(obligation.proofs.len(), 2);
        let [primary, alias] = obligation.proofs.as_slice() else {
            panic!("expected two explicitly split proofs");
        };
        assert_eq!(primary.boundary, alias.boundary);
        assert_eq!(
            primary.boundary.as_ref().unwrap().key(),
            alias.boundary.as_ref().unwrap().key()
        );
        assert!(matches!(
            primary.boundary,
            Some(ProofBoundary::Contract { .. })
        ));
        assert_eq!(primary.duplicate_with, [alias.proof.clone()]);
        assert_eq!(alias.duplicate_with, [primary.proof.clone()]);
        assert!(
            !obligation.has_one_owner(),
            "aliases and proof labels must not turn one Contract into separate obligations"
        );
    }

    #[test]
    fn quality_one_off_policy_requires_composite_evidence() {
        let (_tempdir, workspace, index) = quality_graph_fixture();
        for preset in [ValidationPreset::Standard, ValidationPreset::Strict] {
            let result = validate(&ValidationContext {
                config: &workspace.config,
                workspace: &workspace,
                index: &index,
                changed_files: None,
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });
            let one_off: Vec<&Diagnostic> = quality_diagnostics(&result)
                .into_iter()
                .filter(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-002")
                .collect();
            assert_eq!(
                one_off
                    .iter()
                    .filter_map(|diagnostic| diagnostic
                        .subject
                        .as_ref()
                        .map(|subject| subject.value.as_str()))
                    .collect::<Vec<_>>(),
                ["POL-Q2-001#rule.solo"],
                "only the composite one-off rule fires in {preset:?}"
            );
            let finding = one_off[0];
            assert_eq!(finding.phase, ValidationPhase::Graph);
            assert_eq!(finding.severity, mitase_diagnostics::Severity::Warning);
            assert_eq!(
                finding
                    .reference
                    .as_ref()
                    .map(|reference| reference.value.as_str()),
                Some("REQ-Q2-001#criterion.default")
            );
            assert_eq!(
                finding
                    .relation
                    .as_ref()
                    .map(|relation| relation.relation.as_str()),
                Some("governs")
            );
            let evidence = finding
                .evidence
                .iter()
                .map(|evidence| (evidence.kind.as_str(), evidence.value.as_str()))
                .collect::<Vec<_>>();
            assert!(evidence.contains(&("signs_met", "4/4")), "{evidence:?}");
            assert!(evidence.contains(&("met_signs", "a+b+c+d")), "{evidence:?}");
            assert!(
                evidence.contains(&("downstream_criteria", "1")),
                "{evidence:?}"
            );
            assert!(
                evidence.contains(&("shared_concrete_tokens", "4")),
                "{evidence:?}"
            );
            assert!(
                evidence
                    .iter()
                    .any(|(kind, value)| *kind == "statement_similarity"
                        && value.parse::<f64>().unwrap_or(0.0) >= SIMILARITY_THRESHOLD),
                "{evidence:?}"
            );
            assert!(
                evidence.contains(&("target_overlap", "1/1")),
                "{evidence:?}"
            );
            assert!(
                finding
                    .help
                    .as_deref()
                    .unwrap_or("")
                    .contains("must stand alone")
            );
            assert!(
                quality_diagnostics(&result).iter().all(|diagnostic| {
                    diagnostic.severity != mitase_diagnostics::Severity::Error
                }),
                "quality findings must not become errors in {preset:?}"
            );
        }
    }

    #[test]
    fn quality_one_off_negatives_record_their_missing_signs() {
        let (_tempdir, workspace, index) = quality_graph_fixture();
        let result = validate_loaded_workspace(&workspace, &index);
        for rule in [
            "POL-Q2-001#rule.guarded",
            "POL-Q2-001#rule.coincidental",
            "POL-Q2-001#rule.multi",
        ] {
            assert!(
                !quality_codes(&result, "MITASE-QUALITY-002")
                    .iter()
                    .any(|subject| subject == rule),
                "negative control stays silent: {rule}"
            );
        }
    }

    #[test]
    fn quality_graph_negative_controls_stay_silent() {
        let (_tempdir, workspace, index) = quality_graph_fixture();
        let result = validate_loaded_workspace(&workspace, &index);
        for code in ["MITASE-QUALITY-003", "MITASE-QUALITY-004"] {
            for subject in quality_codes(&result, code) {
                assert!(
                    !subject.starts_with("REQ-Q-002")
                        && !subject.starts_with("REQ-Q-003")
                        && !subject.starts_with("REQ-Q-004")
                        && !subject.starts_with("REQ-Q-005"),
                    "negative control must not fire for {code}: {subject}"
                );
            }
        }
        assert!(
            !quality_codes(&result, "MITASE-QUALITY-004")
                .iter()
                .any(|subject| subject.contains("text-twin")
                    || subject.contains("twin-a")
                    || subject.contains("twin-b")
                    || subject.contains("par-")),
            "partial-conjunction twins stay silent"
        );
    }

    #[test]
    fn quality_layer_echo_and_redundant_description_fire_with_evidence() {
        let (_tempdir, workspace, index) = quality_fixture();
        for preset in [ValidationPreset::Standard, ValidationPreset::Strict] {
            let result = validate(&ValidationContext {
                config: &workspace.config,
                workspace: &workspace,
                index: &index,
                changed_files: None,
                reported_changed_files: None,
                revision: None,
                change_base_revision: None,
                baseline: None,
            });
            let diagnostics = quality_diagnostics(&result);
            let codes = diagnostics
                .iter()
                .map(|diagnostic| {
                    (
                        diagnostic.rule_id.as_str(),
                        diagnostic
                            .subject
                            .as_ref()
                            .map(|subject| subject.value.as_str())
                            .unwrap_or(""),
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(
                codes,
                [
                    ("MITASE-QUALITY-001", "REQ-QUALITY-001#criterion.echo"),
                    (
                        "MITASE-QUALITY-001",
                        "REQ-QUALITY-001#criterion.japanese-echo"
                    ),
                    (
                        "MITASE-QUALITY-005",
                        "POL-QUALITY-001#rule.generic-response"
                    ),
                ],
                "only the echo criteria and the redundant description fire in {preset:?}"
            );
            for diagnostic in &diagnostics {
                assert_eq!(diagnostic.phase, ValidationPhase::Graph);
                assert!(diagnostic.help.as_deref().unwrap_or("").len() > 20);
            }
            let echo = diagnostics
                .iter()
                .find(|diagnostic| {
                    diagnostic
                        .subject
                        .as_ref()
                        .is_some_and(|subject| subject.value == "REQ-QUALITY-001#criterion.echo")
                })
                .expect("english echo fires");
            assert_eq!(
                echo.severity,
                mitase_diagnostics::Severity::Warning,
                "Q001 is a warning"
            );
            assert_eq!(
                echo.reference
                    .as_ref()
                    .map(|reference| reference.value.as_str()),
                Some("POL-QUALITY-001#rule.generic-response")
            );
            assert_eq!(echo.related.len(), 1);
            assert!(
                echo.related[0].location.path.ends_with("spec/policy.yaml"),
                "related span names the policy file: {}",
                echo.related[0].location.path
            );
            assert_eq!(
                echo.relation
                    .as_ref()
                    .map(|relation| relation.relation.as_str()),
                Some("governed-by")
            );
            assert_eq!(
                echo.evidence
                    .iter()
                    .map(|evidence| (evidence.kind.as_str(), evidence.value.as_str()))
                    .collect::<Vec<_>>(),
                [
                    ("normalized_statement_equal", "true"),
                    ("governed_by", "direct"),
                    ("normalized_length", "78"),
                ]
            );
            assert!(
                echo.help
                    .as_deref()
                    .unwrap_or("")
                    .contains("Keep the local acceptance condition")
            );
            let redundant = diagnostics
                .iter()
                .find(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-005")
                .expect("redundant description fires");
            assert_eq!(
                redundant.severity,
                mitase_diagnostics::Severity::Info,
                "Q005 is info"
            );
            assert_eq!(
                redundant
                    .evidence
                    .iter()
                    .map(|evidence| (evidence.kind.as_str(), evidence.value.as_str()))
                    .collect::<Vec<_>>(),
                [
                    ("description_statement_equal", "true"),
                    ("normalized_length", "78"),
                ]
            );
            assert!(
                diagnostics.iter().all(|diagnostic| {
                    diagnostic.severity != mitase_diagnostics::Severity::Error
                }),
                "quality findings must not become errors in {preset:?}"
            );
        }
    }

    #[test]
    fn quality_diagnostics_serialize_with_the_stable_contract_fields() {
        let (_tempdir, workspace, index) = quality_fixture();
        let result = validate_loaded_workspace(&workspace, &index);
        let diagnostic = quality_diagnostics(&result)
            .into_iter()
            .find(|diagnostic| diagnostic.rule_id == "MITASE-QUALITY-001")
            .expect("quality diagnostic exists")
            .clone();
        let value = serde_json::to_value(&diagnostic).expect("diagnostic serializes");
        assert_eq!(value["code"], "MITASE-QUALITY-001");
        assert_eq!(value["phase"], "graph");
        assert_eq!(value["severity"], "warning");
        assert!(
            value["reason"]
                .as_str()
                .unwrap_or("")
                .contains("same normative statement")
        );
        assert!(
            value["primary"]["path"]
                .as_str()
                .unwrap_or("")
                .ends_with("spec/requirement.yaml")
        );
        assert!(value["related_spans"].is_array());
        assert_eq!(value["subject"]["kind"], "spec-anchor");
        assert_eq!(value["reference"]["kind"], "spec-anchor");
        assert_eq!(value["relation"]["relation"], "governed-by");
        assert!(value["evidence"].is_array());
        assert!(value["suggested_action"].as_str().unwrap_or("").len() > 20);
        assert!(value.get("rule_id").is_none());
        assert!(value.get("message").is_none());
        let decoded: Diagnostic = serde_json::from_value(value).expect("diagnostic round-trips");
        assert_eq!(decoded, diagnostic);
    }

    #[test]
    fn quality_diagnostics_are_deterministic_for_the_same_input() {
        let (_tempdir, workspace, index) = quality_fixture();
        let first = validate_loaded_workspace(&workspace, &index);
        let second = validate_loaded_workspace(&workspace, &index);
        let signature = |result: &WorkspaceValidationResult| {
            quality_diagnostics(result)
                .into_iter()
                .map(|diagnostic| {
                    (
                        diagnostic.rule_id.clone(),
                        diagnostic.primary.path.clone(),
                        diagnostic.message.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(signature(&first), signature(&second));
    }

    #[test]
    fn quality_checks_stay_silent_on_the_valid_fixture() {
        let (_tempdir, workspace, index) = load_fixture_workspace();
        let result = validate_loaded_workspace(&workspace, &index);
        assert!(
            quality_diagnostics(&result).is_empty(),
            "valid fixture must not raise quality diagnostics: {:?}",
            quality_diagnostics(&result)
                .iter()
                .map(|diagnostic| (
                    diagnostic.rule_id.as_str(),
                    diagnostic
                        .subject
                        .as_ref()
                        .map(|subject| subject.value.as_str())
                ))
                .collect::<Vec<_>>()
        );
    }
}
