# CLI machine contract

This is the v0.3 machine-readable contract for the normal specification
commands. It fixes the current behavior for integrations and CI; it does not
add a compatibility parser or a second semantic implementation.

## JSON success shapes

Pass `--format json` to `check`, `validate workspace`, `validate change`,
`query`, `show`, `list`, or `readiness report`. `report graph` and
`report proofs` always emit JSON. A successful command writes exactly one JSON
value to stdout and does not write diagnostics to stderr.

Every JSON result includes `schema_version: "mitase/cli/v2"`. The version is
part of the top-level object; the command-specific fields below remain at that
same level so consumers can select the contract before reading a payload.

| Command | Top-level JSON shape |
| --- | --- |
| `check`, `validate ...` | `{ schema_version, diagnostics, readiness? }` |
| `query` | `{ schema_version, source, relations }` |
| `show` | `{ schema_version, id, kind, title, summary, description, status, source, anchors, criteria, authored_relations, derived_relations, bindings, verification_claims }` |
| `list` | `{ schema_version, items, unverified_criteria }` |
| `readiness report` | `{ schema_version, target, inventory, verification }` |
| `report graph` | `{ schema_version, items: [ShowResult] }` for every canonical graph item |
| `report proofs` | `{ schema_version, obligations, claims }` with current Criterion obligations and exact verification-claim assessments |
| `report facets` | `{ schema_version, contract_version, source, source_kind, feature_status, bindings, criteria, non_semantic_targets }` |

`mitase report pr --base <commit> --head <commit>` accepts two commits already
present in the same repository and defaults to JSON. Its JSON object includes
the normal `schema_version: "mitase/cli/v2"` envelope field and the independent
`contract_version: "mitase/pr-context-report/v3"`. The command reads archived
commit snapshots, does not fetch missing commits, and ignores uncommitted
working-tree changes. It reports declared verification state and exact target
references; it does not include test commands or execution results.

`report graph` is the shared machine projection used by editor and downstream
clients. Its item shape is the same `ShowResult` as `show`; it does not contain
a second, independently computed graph. `report proofs` exposes every current
Criterion, its derived proof obligations, implementation references, distinct
owner identities, aliases, and invalid or catalog-only claims. Its statuses
describe static relations, never test execution or success.

The read models use canonical specification identifiers and exact relation
references. Their arrays are deterministic for the same workspace and command
arguments.

## Facet projection report (v3 contract)

`mitase report facets <source> <workspace> --format json|markdown` is a
read-only projection over the unchanged graph.

Accepted sources are limited to a `Feature` ID (`FEAT-*`) or a `Requirement`
criterion anchor (`REQ-*#criterion.*`). Any other source is a top-level error
(exit `2`) with no JSON error envelope, matching the existing CLI policy.

JSON keeps the normal `schema_version: "mitase/cli/v2"` envelope and adds the
independent `contract_version: "mitase/facet-projection-report/v3"`. The
payload groups current `role: implementation` exact targets with direct
`satisfies` claims by criterion and opaque facet, and reports each criterion's
shared proof-owner assessment as `declared` or `unverified`. It lists every
other current target under `non_semantic_targets` without calling it a gap.
Facet names are passed through untouched. Missing facets are never validation
failures. `declared_verification` describes one exact native test identity and
never means a test ran or passed. `show`, `query`, `list`,
PR context, and facet reports use the `mitase/cli/v2` envelope and omit runner
commands.

## Compact output

Pass `--format compact` when a stable one-line-per-record stream is preferred
for CI logs or annotations. Validation records use the form
`path:line:column: severity[rule]: message` followed by relation and next-read
metadata when available. The first line is a one-line outcome summary. Compact
output never emits ANSI control sequences, regardless of terminal state.

## Diagnostic JSON

Every item in a `diagnostics` array is the shared `mitase-diagnostics` value:

```json
{
  "code": "MITASE-TARGET-002",
  "phase": "targets",
  "severity": "error",
  "reason": "target resolution is ambiguous",
  "primary": {
    "path": "spec/feature.yaml",
    "line": 12,
    "column": 5,
    "end_line": 12,
    "end_column": 19,
    "label": null
  },
  "related_spans": [],
  "subject": null,
  "reference": null,
  "candidates": [],
  "evidence": [],
  "suggested_action": null,
  "fix": null
}
```

`primary` and the other optional structured fields remain present in the
serialized contract with `null` or empty-array values where the model defines
defaults. `fix` is descriptive only; Mitase never applies it.

## Exit codes

| Code | Meaning | Machine-readable output |
| --- | --- | --- |
| `0` | The command completed and its result is valid or successfully inspected. | Result on stdout. |
| `1` | The workspace loaded, but validation/readiness failed, or loading produced a structured frontend diagnostic. | `ValidationResult` on stdout for JSON; text diagnostics follow the command's text rendering. |
| `2` | A top-level error occurred: invalid arguments, an unreadable workspace, an unknown query/show source, or another command failure. | No JSON error envelope; `error: ...` is written to stderr. |

Integrations must use the exit code rather than infer failure from diagnostic
severity alone. Informational and warning diagnostics can be present in a
successful `ValidationResult`.

## stdout and stderr

- JSON results and structured diagnostics belong to stdout.
- Human-readable validation output belongs to stdout when validation runs and
  produces a result.
- Top-level errors belong to stderr and leave stdout empty.
- The CLI does not execute tests or repository tools, modify files, or emit a machine-readable
  error envelope for exit code `2`.

This contract defines the current v0.3 machine-readable source, output, and
exit-code responsibilities.
