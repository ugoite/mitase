# CLI machine contract

Mitase's only machine-readable CLI contract is `mitase/cli/v2`. Every JSON
operation emits the same top-level envelope:

```json
{
  "schema_version": "mitase/cli/v2",
  "operation": "report graph",
  "status": "complete",
  "data": {},
  "diagnostics": []
}
```

`operation` names the invoked command. `status` describes assessment
completeness (`complete`, `partial`, or `unavailable`); it is independent of
validation outcome and exit code. Validation failures remain in the shared
`diagnostics` array and use exit code 1. Operational failures use exit code 2.
Non-JSON text and YAML output keep their human-oriented forms.

## Operation data

| Operation | `data` |
| --- | --- |
| `check`, `validate workspace`, `validate change` | `data.profiles` reports inventory completeness and scopes per configured profile; diagnostics are at the envelope level and include profile evidence. All current obligations in every configured profile are evaluated. |
| `config effective` | Effective configuration and convention provenance. |
| `init` | Bounded initialization plan/result. |
| `normalize` | Derived schema-less semantic graph and authoring provenance. |
| `query`, `show`, `list` | Deterministic read models over the resolved graph. |
| `report graph` | The canonical all-profile exchange projection described below. |
| `report pr` | Git change paths, semantic impact, base/head evidence, every configured profile's inventory state, canonical implementation/Proof/owner transitions, effective scope changes, and optional gate assessment. |
| `report facets` | Facet projection contract `mitase/facet-projection-report/v5`; lists each Proof once at its canonical boundary. |

`report graph` is the one shared exchange projection for editors, docs, and
coverage tooling. `data.contract_version` is `mitase/graph-report/v3`.
`data.items` contains the shared specification, authored relations, and
canonical target declarations. `data.profiles` contains one record for every
configured inventory profile; `active_profile` only selects a local view and
never removes another profile from the report. Profile records carry their
own completeness, scopes, resolved target states, artifacts, checker evidence,
and Proof assessment. `null` means a profile could not be evaluated; an empty
array means it was evaluated and the result is empty. Consumers join target
declarations and assessments by canonical target identity and join Proof
owners to native runner identities within the same profile.

`proofs.native_tests` reports each discovered native test identity once in a
profile, its `owned`, `unclaimed`, `unknown`, or `inactive` status, exact source
locations, its independent `applicability` (`active`, `inactive`, or `unknown`),
current Proof references when owned, and an optional exact-ID `audit`
assignment. Audit roles identify supporting evidence for a current Proof or a
regression test and never change ownership. A profile is partial when either a
required collection scope is incomplete or an exact native test's applicability
is unknown. `MITASE-TEST-002` diagnoses unresolved applicability for tests not
already covered by a declared-owner diagnostic. `artifacts[].adapter` is
the resolved provider identity. Inventory scopes use `complete`,
`selected-only`, `partial`, `missing`, or `unknown`; absence of an external
inventory for a configured runner is `missing`, never complete. Inventory can
be complete while overall assessment is partial when an ownership scope
exceeds its expansion limit. Scope state describes what the collector covered
and does not claim that undiscovered tests are absent. Unknown test identities
include a reason such as conditional reachability, missing native identity, or
conflicting inventory records. Checkers remain separate artifacts and are not
included in `proofs.native_tests`.

Validation operations evaluate each configured inventory profile against the
same authored specification graph. `data.profiles` reports each profile's
`complete`, `partial`, or `unavailable` assessment and the contributing
inventory collection scopes. Profile assessment completeness includes
collection coverage, bounded ownership expansion, and exact native-test
applicability; scope entries describe
runner collection coverage specifically. The envelope `status` is `partial`
if any profile assessment is incomplete. Profile applicability affects which
Criterion obligations are current within that profile; selecting one
`active_profile` does not suppress the other configured profiles from `check`,
`validate`, or LSP diagnostics.

Proof assessment statuses distinguish eligible, invalid, catalog-only, and
unknown conditional evidence; reasons describe static resolution and never
mean a test ran or passed. Consumer tools join this projection with their own
execution or coverage data and do not parse authoring YAML. The single LCOV
coverage summary selects `active_profile`, includes its inventory completeness,
and never unions target status across profiles.

Contract Proof boundaries expose one canonical identity made from the exact
source artifact and sorted participant artifact identities. The representative
`contract` anchor and `contracts` anchors are provenance; Contract IDs, kind
labels, participant roles, aliases, repeated identities, and declaration
ordering do not change the boundary.
Two different participant sets on one source are independent guarantees only
when each set has an exact participant absent from the other; adding a
participant on one side alone describes an extension. Distinct identity data
is therefore not by itself proof of an independent obligation.

Proof ownership is part of `report graph`; there is no independent
`report proofs` output with a second evaluation. `report pr` identifies
`semantic_base.status: unavailable` and a reason when a known legacy base
cannot be loaded. It still reports the Git changes and head-side facts, and
does not claim semantic additions, removals, or ownership transfers from that
base. Unknown or malformed current schemas remain errors rather than being
reclassified as legacy.
The report compares base and head Proof state in every configured profile;
canonical boundary and owner identity changes remain visible even when the
Criterion stays owned. Effective inventory scope, profile, root, exclusion,
and validation severity reductions appear in `scope_changes`. An incomplete
collection remains unknown evidence, not proof of absence. For the PR report,
the JSON envelope `status` aggregates required base/head inventory completeness
across all configured profiles; a legacy base or an incomplete
required base/head profile makes it `partial`. With `--gate`, `data.gate`
contains `pass`, `fail`, or `incomplete`, with deterministic regressions,
review-required changes, and evidence gaps in separate arrays. The process
exits 1 for either `fail` or `incomplete`; without `--gate`, the report remains
informational and exits 0 when generation succeeds.

The read models use canonical specification identifiers and exact relation
references. Arrays are deterministic for the same snapshot and arguments.
