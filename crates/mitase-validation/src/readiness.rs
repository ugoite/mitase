use crate::{CriterionProofAssessment, ProofAssessment};
use mitase_project_model::{ProjectConfig, ReadinessLevel};
use mitase_spec_model::{BoundTargetRef, ItemStatus, OwnershipSelector, SpecAnchor};
use mitase_workspace::{SpecIndex, SpecWorkspace};
use serde::Serialize;
use std::collections::BTreeSet;

/// Readiness counts typed subjects rather than subtracting blocker strings.
/// This keeps one subject with several blockers counted exactly once.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ReadinessSubject {
    pub id: String,
    pub scope_id: String,
    pub required_level: ReadinessLevel,
    pub ready: bool,
    pub blockers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ReadinessAxis {
    pub required: usize,
    pub ready: usize,
    pub blockers: Vec<String>,
    pub subjects: Vec<ReadinessSubject>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ReadinessReport {
    pub target: ReadinessLevel,
    pub inventory: ReadinessAxis,
    pub ownership: ReadinessAxis,
    pub seedability: ReadinessAxis,
    pub verification: ReadinessAxis,
}

impl ReadinessAxis {
    pub fn empty(message: impl Into<String>) -> Self {
        axis_from_subjects(vec![ReadinessSubject {
            id: "axis-empty".into(),
            scope_id: repository_scope(),
            required_level: ReadinessLevel::Traceable,
            ready: false,
            blockers: vec![message.into()],
        }])
    }

    pub fn is_ready(&self) -> bool {
        self.required > 0 && self.ready == self.required && self.blockers.is_empty()
    }
}

impl ReadinessReport {
    pub fn meets(&self, level: ReadinessLevel) -> bool {
        required_axes(level).iter().all(|axis| match axis {
            ReadinessAxisId::Inventory => self.inventory.is_ready(),
            ReadinessAxisId::Ownership => self.ownership.is_ready(),
            ReadinessAxisId::Seedability => self.seedability.is_ready(),
            ReadinessAxisId::Verification => self.verification.is_ready(),
        })
    }

    pub fn meets_configured(&self, config: &ProjectConfig) -> bool {
        self.meets(config.validation.readiness.target)
    }
}

fn repository_scope() -> String {
    "repository".into()
}

fn criterion_scope(criterion: &SpecAnchor) -> String {
    format!("criterion:{criterion}")
}

pub fn required_axes(level: ReadinessLevel) -> &'static [ReadinessAxisId] {
    use ReadinessAxisId::*;
    match level {
        ReadinessLevel::Off => &[],
        ReadinessLevel::Traceable => &[Inventory, Ownership],
        ReadinessLevel::Seedable => &[Inventory, Ownership, Seedability],
        ReadinessLevel::Verifiable => &[Inventory, Ownership, Seedability, Verification],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadinessAxisId {
    Inventory,
    Ownership,
    Seedability,
    Verification,
}

/// Inspect all current specification obligations and repository evidence.
/// This projection does not execute tests or inspect repository changes.
pub fn evaluate(workspace: &SpecWorkspace, index: &SpecIndex) -> ReadinessReport {
    let proof_assessment = ProofAssessment::evaluate(index);
    evaluate_with_assessment(workspace, index, &proof_assessment)
}

pub(crate) fn evaluate_with_assessment(
    workspace: &SpecWorkspace,
    index: &SpecIndex,
    proof_assessment: &ProofAssessment,
) -> ReadinessReport {
    let active = index
        .artifact_units
        .iter()
        .filter(|unit| {
            matches!(
                unit.reachability,
                mitase_inventory::ArtifactReachability::Active
            ) && unit.exposure != mitase_inventory::ArtifactExposure::Support
        })
        .collect::<Vec<_>>();

    let inventory = if let Some(error) = &index.inventory_error {
        axis_from_subjects(vec![ReadinessSubject {
            id: "inventory:error".into(),
            scope_id: repository_scope(),
            required_level: ReadinessLevel::Traceable,
            ready: false,
            blockers: vec![error.clone()],
        }])
    } else {
        axis_from_subjects(
            active
                .iter()
                .map(|unit| ReadinessSubject {
                    id: format!("inventory:{}", unit.identity),
                    scope_id: repository_scope(),
                    required_level: ReadinessLevel::Traceable,
                    ready: true,
                    blockers: vec![],
                })
                .collect(),
        )
    };

    let criteria = proof_assessment
        .obligations
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let ownership_required = criteria
        .iter()
        .flat_map(|criterion| {
            index
                .criteria_to_implementation_targets
                .get(criterion)
                .into_iter()
                .flatten()
                .chain(
                    index
                        .criteria_to_verification_targets
                        .get(criterion)
                        .into_iter()
                        .flatten(),
                )
        })
        .filter_map(|target| index.target_to_artifact.get(target))
        .cloned()
        .collect::<BTreeSet<_>>();

    let mut ownership_subjects = active
        .iter()
        .filter_map(|unit| {
            let owners = index
                .artifact_owners
                .get(&unit.identity)
                .cloned()
                .unwrap_or_default();
            let required_for_maturity = ownership_required.contains(&unit.identity);
            let blockers = if owners.len() > 1 || (required_for_maturity && owners.len() != 1) {
                vec![format!("{} has {} owners", unit.identity, owners.len())]
            } else {
                vec![]
            };
            (required_for_maturity || !blockers.is_empty()).then(|| ReadinessSubject {
                id: format!("ownership:{}", unit.identity),
                scope_id: repository_scope(),
                required_level: ReadinessLevel::Traceable,
                ready: blockers.is_empty(),
                blockers,
            })
        })
        .collect::<Vec<_>>();
    for (binding_anchor, binding) in &index.bindings {
        if matches!(
            index.item_status.get(&binding_anchor.item),
            Some(ItemStatus::Planned)
        ) {
            continue;
        }
        for scope in &binding.owns {
            let matched = active
                .iter()
                .filter(|unit| scope_matches(scope, unit))
                .count();
            let limit = workspace
                .config
                .validation
                .readiness
                .limits
                .max_ownership_scope_units;
            if matched > limit {
                ownership_subjects.push(ReadinessSubject {
                    id: format!("ownership-scope:{binding_anchor}/{}", scope.id),
                    scope_id: repository_scope(),
                    required_level: ReadinessLevel::Traceable,
                    ready: false,
                    blockers: vec![format!(
                        "scope covers {matched} active units; max_ownership_scope_units is {limit}"
                    )],
                });
            }
        }
    }
    let ownership = axis_from_subjects(ownership_subjects);

    let mut seed_subjects = Vec::new();
    let mut verification_subjects = Vec::new();
    for criterion in &criteria {
        let scope_id = criterion_scope(criterion);
        let implementations = implementation_obligations(index, criterion);
        let required_level = workspace.config.validation.readiness.target;

        if implementations.is_empty() {
            seed_subjects.push(subject(
                format!("criterion:{criterion}/implementation"),
                scope_id.clone(),
                required_level,
                false,
                "criterion has no exact implementation target",
            ));
        }

        for implementation in &implementations {
            let target_ready = target_is_present_or_declared_absent(index, implementation);
            let mut target_blockers = Vec::new();
            if !target_ready {
                target_blockers
                    .push("implementation target does not resolve to one exact artifact".into());
            }
            seed_subjects.push(ReadinessSubject {
                id: format!("criterion:{criterion}/target:{implementation}"),
                scope_id: scope_id.clone(),
                required_level,
                ready: target_blockers.is_empty(),
                blockers: target_blockers,
            });
        }
        if required_level >= ReadinessLevel::Verifiable {
            let assessment = proof_assessment.obligation(criterion);
            verification_subjects.push(verification_subject(
                proof_assessment,
                criterion,
                assessment,
                required_level,
            ));
        }
    }

    seed_subjects.extend(implemented_feature_subjects(workspace, index));

    ReadinessReport {
        target: workspace.config.validation.readiness.target,
        inventory,
        ownership,
        seedability: axis_from_subjects(seed_subjects),
        verification: axis_from_subjects(verification_subjects),
    }
}

fn subject(
    id: String,
    scope_id: impl Into<String>,
    required_level: ReadinessLevel,
    ready: bool,
    blocker: &str,
) -> ReadinessSubject {
    ReadinessSubject {
        id,
        scope_id: scope_id.into(),
        required_level,
        ready,
        blockers: if ready || blocker.is_empty() {
            vec![]
        } else {
            vec![blocker.into()]
        },
    }
}

fn axis_from_subjects(mut subjects: Vec<ReadinessSubject>) -> ReadinessAxis {
    subjects.sort_by(|a, b| a.id.cmp(&b.id));
    subjects.dedup_by(|a, b| {
        a.id == b.id && {
            b.blockers = a.blockers.clone();
            b.ready = a.ready;
            true
        }
    });
    let required = subjects.len();
    let ready = subjects
        .iter()
        .filter(|subject| subject.ready && subject.blockers.is_empty())
        .count();
    let blockers = subjects
        .iter()
        .flat_map(|subject| {
            subject
                .blockers
                .iter()
                .map(move |blocker| format!("{}: {blocker}", subject.id))
        })
        .collect();
    ReadinessAxis {
        required,
        ready,
        blockers,
        subjects,
    }
}

fn implementation_obligations(index: &SpecIndex, criterion: &SpecAnchor) -> Vec<BoundTargetRef> {
    index
        .criteria_to_implementation_targets
        .get(criterion)
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

fn target_is_present_or_declared_absent(index: &SpecIndex, target: &BoundTargetRef) -> bool {
    if index.target_to_artifact.contains_key(target) {
        return true;
    }
    index
        .bindings
        .get(&target.binding)
        .and_then(|binding| {
            binding
                .targets
                .iter()
                .find(|candidate| candidate.id == target.target_id)
        })
        .is_some_and(|target| {
            target.lifecycle == mitase_spec_model::ArtifactTargetLifecycle::Absent
        })
}

fn implemented_feature_subjects(
    workspace: &SpecWorkspace,
    index: &SpecIndex,
) -> Vec<ReadinessSubject> {
    workspace
        .documents
        .iter()
        .flat_map(|loaded| match &loaded.document {
            mitase_spec_model::SemanticDocument::Features { features, .. } => features.clone(),
            _ => Vec::new(),
        })
        .filter(|feature| feature.status == ItemStatus::Implemented)
        .map(|feature| {
            let bindings = index
                .bindings
                .iter()
                .filter(|(anchor, binding)| {
                    anchor.item == feature.id
                        && binding.role == mitase_spec_model::BindingRole::Implementation
                })
                .collect::<Vec<_>>();
            let mut blockers = Vec::new();
            if bindings.is_empty() {
                blockers.push("implemented feature has no implementation binding".into());
            }
            for (anchor, binding) in bindings {
                if binding.targets.is_empty() {
                    blockers.push(format!("{anchor} has no exact implementation target"));
                }
                for target in &binding.targets {
                    let reference = BoundTargetRef {
                        binding: anchor.clone(),
                        target_id: target.id.clone(),
                    };
                    if !target_is_present_or_declared_absent(index, &reference) {
                        blockers.push(format!("{reference} is not an exact implementation target"));
                    }
                    let owners = index
                        .target_to_artifact
                        .get(&reference)
                        .and_then(|identity| index.artifact_owners.get(identity))
                        .cloned()
                        .unwrap_or_default();
                    if !owners.iter().any(|owner| owner.binding == *anchor) {
                        blockers.push(format!("{reference} has no canonical owner"));
                    }
                }
            }
            ReadinessSubject {
                id: format!("feature:{}", feature.id),
                scope_id: repository_scope(),
                required_level: ReadinessLevel::Traceable,
                ready: blockers.is_empty(),
                blockers,
            }
        })
        .collect()
}

fn verification_subject(
    proof_assessment: &ProofAssessment,
    criterion: &SpecAnchor,
    assessment: Option<&CriterionProofAssessment>,
    required_level: ReadinessLevel,
) -> ReadinessSubject {
    let mut blockers = Vec::new();
    let Some(assessment) = assessment else {
        blockers.push("criterion has no current proof obligation assessment".into());
        return ReadinessSubject {
            id: format!("criterion:{criterion}/verification"),
            scope_id: criterion_scope(criterion),
            required_level,
            ready: false,
            blockers,
        };
    };
    if !assessment.has_implementation() {
        blockers.push("criterion has no exact implementation target".into());
    }
    for proof in &assessment.proofs {
        if proof.owners.is_empty() && proof.invalid_claims.is_empty() {
            blockers.push(format!(
                "proof {} has no eligible exact native test owner",
                proof.proof.id
            ));
        }
        if proof.owners.len() > 1 {
            blockers.push(format!(
                "proof {} has {} distinct exact owners",
                proof.proof.id,
                proof.owners.len()
            ));
        }
        for invalid in &proof.invalid_claims {
            let reason = proof_assessment
                .verification_claim(&proof.proof, invalid)
                .and_then(|claim| claim.reason)
                .map(|reason| format!(": {reason:?}"))
                .unwrap_or_default();
            blockers.push(format!("verification target {invalid} is invalid{reason}"));
        }
        for catalog in &proof.catalog_claims {
            blockers.push(format!(
                "verification target {catalog} is catalog-only and cannot own proof {}",
                proof.proof.id
            ));
        }
    }
    ReadinessSubject {
        id: format!("criterion:{criterion}/verification"),
        scope_id: criterion_scope(criterion),
        required_level,
        ready: blockers.is_empty(),
        blockers,
    }
}

fn scope_matches(
    scope: &mitase_spec_model::OwnershipScope,
    unit: &mitase_inventory::ArtifactUnit,
) -> bool {
    if scope.adapter != unit.adapter {
        return false;
    }
    match &scope.selector {
        OwnershipSelector::File => {
            scope.path == unit.path && unit.kind == mitase_inventory::ArtifactUnitKind::File
        }
        OwnershipSelector::Module { name } => {
            scope.path == unit.path
                && (name == "*"
                    || unit.identity.contains(&format!("::{name}::"))
                    || unit.identity.ends_with(&format!("::{name}")))
        }
        OwnershipSelector::PathPrefix { value } => unit.path.as_path().starts_with(value.as_path()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_axis_with_blocker_is_not_ready() {
        assert!(!ReadinessAxis::empty("no subjects").is_ready());
    }

    #[test]
    fn axis_counts_subjects_not_blockers() {
        let axis = axis_from_subjects(vec![ReadinessSubject {
            id: "one".into(),
            scope_id: repository_scope(),
            required_level: ReadinessLevel::Traceable,
            ready: false,
            blockers: vec!["a".into(), "b".into()],
        }]);
        assert_eq!(axis.required, 1);
        assert_eq!(axis.ready, 0);
        assert_eq!(axis.blockers.len(), 2);
    }

    #[test]
    fn readiness_levels_add_axes_monotonically() {
        assert_eq!(required_axes(ReadinessLevel::Traceable).len(), 2);
        assert_eq!(required_axes(ReadinessLevel::Seedable).len(), 3);
        assert_eq!(required_axes(ReadinessLevel::Verifiable).len(), 4);
    }

    #[test]
    fn readiness_reports_every_current_implemented_criterion() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf();
        let workspace = SpecWorkspace::load(root).expect("workspace");
        let index = workspace.index().expect("index");
        let current = index
            .criterion_status
            .iter()
            .filter(|(_, status)| **status == ItemStatus::Implemented)
            .map(|(anchor, _)| anchor.to_string())
            .collect::<BTreeSet<_>>();

        let report = evaluate(&workspace, &index);
        let projected = report
            .seedability
            .subjects
            .iter()
            .filter_map(|subject| subject.id.strip_prefix("criterion:"))
            .filter_map(|subject| subject.split('/').next())
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();

        assert_eq!(projected, current);
    }
}
