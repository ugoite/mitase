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
    pub(crate) fn contains_artifact(&self, identity: &str) -> bool {
        self.source_identity == identity
            || self
                .participant_identities
                .binary_search_by(|participant| participant.as_str().cmp(identity))
                .is_ok()
    }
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
