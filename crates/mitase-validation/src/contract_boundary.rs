use mitase_spec_model::{Contract, SpecAnchor};
use mitase_workspace::SpecIndex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Canonical identity of one resolved Contract boundary.
///
/// Contract IDs, kind labels, participant roles, declaration order, aliases,
/// and repeated participant identities are deliberately excluded. The
/// source remains directional; participants are an unordered exact-identity
/// set. An identity is available only when every referenced artifact resolves
/// to a current exact identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractBoundaryIdentity {
    pub source_identity: String,
    pub participant_identities: Vec<String>,
}

impl ContractBoundaryIdentity {
    pub(crate) fn contains_artifact_in(&self, identity: &str, index: &SpecIndex) -> bool {
        artifact_boundaries_overlap(index, &self.source_identity, identity)
            || self
                .participant_identities
                .iter()
                .any(|participant| artifact_boundaries_overlap(index, participant, identity))
    }

    /// Structural identity alone does not prove independent guarantees. A
    /// different source is an independent boundary; for a shared source, both
    /// sides need an exact participant that the other side does not contain.
    #[cfg(test)]
    pub(crate) fn is_independent_from(&self, other: &Self) -> bool {
        if self.source_identity != other.source_identity {
            return true;
        }

        let self_has_unique_participant = self
            .participant_identities
            .iter()
            .any(|identity| !other.participant_identities.contains(identity));
        let other_has_unique_participant = other
            .participant_identities
            .iter()
            .any(|identity| !self.participant_identities.contains(identity));
        self_has_unique_participant && other_has_unique_participant
    }

    /// Inventory-aware comparison treats an exact source range and a
    /// containing source range as one boundary. Distinct Contracts are
    /// independent only when their sources differ structurally, or when a
    /// shared source has participants unique on both sides.
    pub(crate) fn is_independent_from_in(&self, other: &Self, index: &SpecIndex) -> bool {
        if !artifact_boundaries_overlap(index, &self.source_identity, &other.source_identity) {
            return true;
        }

        let self_has_unique_participant = self.participant_identities.iter().any(|identity| {
            !other
                .participant_identities
                .iter()
                .any(|other_identity| artifact_boundaries_overlap(index, identity, other_identity))
        });
        let other_has_unique_participant = other.participant_identities.iter().any(|identity| {
            !self
                .participant_identities
                .iter()
                .any(|other_identity| artifact_boundaries_overlap(index, identity, other_identity))
        });
        self_has_unique_participant && other_has_unique_participant
    }
}

/// Whether exact inventory identities describe the same or nested source
/// range. This deliberately does not infer cross-file delegation.
pub(crate) fn artifact_boundaries_overlap(index: &SpecIndex, first: &str, second: &str) -> bool {
    if first == second {
        return true;
    }
    let first_unit = index
        .artifact_units
        .iter()
        .find(|unit| unit.identity == first);
    let second_unit = index
        .artifact_units
        .iter()
        .find(|unit| unit.identity == second);
    let (Some(first_unit), Some(second_unit)) = (first_unit, second_unit) else {
        return false;
    };
    if first_unit.path != second_unit.path {
        return false;
    }
    let first_contains_second = first_unit.span.byte_start <= second_unit.span.byte_start
        && first_unit.span.byte_end >= second_unit.span.byte_end;
    let second_contains_first = second_unit.span.byte_start <= first_unit.span.byte_start
        && second_unit.span.byte_end >= first_unit.span.byte_end;
    first_contains_second || second_contains_first
}

/// Current Contracts guaranteed by one Criterion, grouped by canonical
/// identity. Unresolved Contracts remain visible so neither Proof resolution
/// nor Q004 can mistake an incomplete boundary set for a unique one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CriterionContractBoundaries {
    pub(crate) resolved: BTreeMap<ContractBoundaryIdentity, Vec<SpecAnchor>>,
    pub(crate) unresolved: Vec<SpecAnchor>,
}

/// Resolve the one canonical identity used by both ProofAssessment and Q004.
pub(crate) fn resolve_contract_boundary_identity(
    index: &SpecIndex,
    contract: &Contract,
) -> Option<ContractBoundaryIdentity> {
    let source_identity = index.target_to_artifact.get(&contract.source)?.clone();
    let mut participant_identities = contract
        .participants
        .iter()
        .map(|participant| index.target_to_artifact.get(&participant.target).cloned())
        .collect::<Option<BTreeSet<_>>>()?;

    // A self-reference adds no second artifact boundary. Roles are descriptive
    // and cannot turn the source artifact into an independent participant.
    participant_identities.remove(&source_identity);

    Some(ContractBoundaryIdentity {
        source_identity,
        participant_identities: participant_identities.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mitase_inventory::{
        ArtifactExposure, ArtifactReachability, ArtifactUnit, ArtifactUnitKind, SourceSpan,
    };
    use mitase_spec_model::RepoPath;

    fn unit(identity: &str, path: &str, start: usize, end: usize) -> ArtifactUnit {
        ArtifactUnit {
            adapter: "rust".into(),
            path: RepoPath::new(path).expect("repo path"),
            identity: identity.into(),
            kind: ArtifactUnitKind::Symbol,
            exposure: ArtifactExposure::Private,
            reachability: ArtifactReachability::Active,
            span: SourceSpan {
                byte_start: start,
                byte_end: end,
                line_start: 1,
                line_end: 1,
            },
            digest: "digest".into(),
            structural_digest: "structural-digest".into(),
            native_test: None,
            native_test_applicability: None,
        }
    }

    #[test]
    fn nested_source_ranges_do_not_create_independent_contract_boundaries() {
        let parent = "rust:src/lib.rs::lib::store";
        let child = "rust:src/lib.rs::lib::store::save";
        let participant = "rust:src/db.rs::lib::Database";
        let index = SpecIndex {
            artifact_units: vec![
                unit(parent, "src/lib.rs", 0, 80),
                unit(child, "src/lib.rs", 20, 60),
                unit(participant, "src/db.rs", 0, 50),
            ],
            ..SpecIndex::default()
        };
        let parent_boundary = ContractBoundaryIdentity {
            source_identity: parent.into(),
            participant_identities: vec![participant.into()],
        };
        let child_boundary = ContractBoundaryIdentity {
            source_identity: child.into(),
            participant_identities: vec![participant.into()],
        };

        assert!(!parent_boundary.is_independent_from_in(&child_boundary, &index));
        assert!(!child_boundary.is_independent_from_in(&parent_boundary, &index));
    }

    #[test]
    fn independent_contract_boundaries_need_distinct_sources_or_mutual_participants() {
        let source = "rust:src/lib.rs::lib::save";
        let left = "rust:src/left.rs::lib::Store";
        let right = "rust:src/right.rs::lib::Browser";
        let index = SpecIndex {
            artifact_units: vec![
                unit(source, "src/lib.rs", 0, 30),
                unit(left, "src/left.rs", 0, 20),
                unit(right, "src/right.rs", 0, 20),
            ],
            ..SpecIndex::default()
        };
        let first = ContractBoundaryIdentity {
            source_identity: source.into(),
            participant_identities: vec![left.into()],
        };
        let extended = ContractBoundaryIdentity {
            source_identity: source.into(),
            participant_identities: vec![left.into(), right.into()],
        };
        let independent = ContractBoundaryIdentity {
            source_identity: source.into(),
            participant_identities: vec![right.into()],
        };

        assert!(!first.is_independent_from_in(&extended, &index));
        assert!(!extended.is_independent_from_in(&first, &index));
        assert!(first.is_independent_from_in(&independent, &index));
        assert!(independent.is_independent_from_in(&first, &index));
    }
}
