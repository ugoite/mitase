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
| `check`, `validate workspace`, `validate change` | Diagnostics are at the envelope level; all current obligations are evaluated. |
| `config effective` | Effective configuration and convention provenance. |
| `init` | Bounded initialization plan/result. |
| `normalize` | Derived schema-less semantic graph and authoring provenance. |
| `query`, `show`, `list` | Deterministic read models over the resolved graph. |
| `report graph` | The canonical exchange projection described below. |
| `report pr` | Git change paths, semantic impact, and base/head evidence. |
| `report facets` | Facet projection contract `mitase/facet-projection-report/v4`; lists each Proof once at its canonical boundary. |

`report graph` is the one shared exchange projection for editors, docs, and
coverage tooling. Its data includes the snapshot ID, active inventory profile,
overall assessment status, configured external runner scopes and their
derived coverage status, canonical specification items and relations, exact
inventory identities with repository-relative paths and UTF-8 byte spans, and
the proof obligations, canonical boundary identities, and exact owner assessments.
`proofs.native_tests` reports each discovered native test identity once, its
`owned`, `unclaimed`, `unknown`, or `inactive` status, exact source locations,
and current Proof references when owned. `artifacts[].adapter` is the resolved
provider identity. Inventory scopes use `complete`, `selected-only`, `partial`,
`missing`, or `unknown`; absence of an external inventory for a configured
runner is `missing`, never complete. Inventory can be complete while overall
assessment is partial when an ownership scope exceeds its expansion limit.
Scope state describes what the collector covered and does not claim that
undiscovered tests are absent. Unknown test identities include a reason such
as conditional reachability, missing native identity, or conflicting inventory
records. Checkers remain separate artifacts and are not included in
`proofs.native_tests`.

Proof assessment statuses distinguish eligible, invalid, catalog-only, and
unknown conditional evidence; reasons describe static resolution and never
mean a test ran or passed. Consumer tools join this projection with their own
execution or coverage data and do not parse authoring YAML.

Proof ownership is part of `report graph`; there is no independent
`report proofs` output with a second evaluation. `report pr` identifies
`semantic_base.status: unavailable` and a reason when a known legacy base
cannot be loaded. It still reports the Git changes and head-side facts, and
does not claim semantic additions, removals, or ownership transfers from that
base. Unknown or malformed current schemas remain errors rather than being
reclassified as legacy.

The read models use canonical specification identifiers and exact relation
references. Arrays are deterministic for the same snapshot and arguments.
