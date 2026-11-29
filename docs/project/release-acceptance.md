---
title: "Release train acceptance"
description: "Release gates for immutable Mitase candidates and the v0.3 authoring cutover."
sidebar_position: 5
---

# Release train acceptance

The v0.3 release candidate is the first release built from sparse authoring v3
and the single derived proof assessment. Earlier release tags remain immutable
historical artifacts; current source, package, and candidate gates describe
the v0.3 product contract.

The release candidate workflow runs
[`check-release-acceptance.sh`](../../scripts/ci/check-release-acceptance.sh)
after `mise run ci`. This is repository release tooling. It does not add
release, planning, execution, test-running, or mutation responsibilities to
the Mitase executable.

## v0.3 candidate gates

The release-grade acceptance gate checks:

- the repository's strict self-specification and representative Ugoite and
  facet-oriented workspaces;
- rejection of authoring v2 by both `check` and `validate`, with a source
  diagnostic and no migration path;
- the v3 normalization result and canonical graph, proof, and facet report
  contracts;
- the frozen architecture boundary and execution-free product contract.

The packaged binary smoke test repeats only the release-specific contracts on
the exact archive: version identity, the representative v3 workspace, v2
rejection, and machine-readable graph and proof projections. Focused semantic
matrices run in normal CI and are not duplicated in the release acceptance
script.

Candidate selection uses an exact merged source SHA. The candidate manifest
records that SHA and artifact digests. Promotion downloads the candidate by
run ID and candidate ID, verifies the same bytes, then publishes them without
rebuilding from `main` or a mutable tag. See the [release candidate identity
contract](./release-candidate-contract.md).
