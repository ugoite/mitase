---
title: "Structured diagnostics"
description: "The shared diagnostic contract used by validation and CLI consumers."
sidebar_position: 3
---

# Structured diagnostics

`mitase-diagnostics` is the shared diagnostic API for validation consumers.
The CLI's JSON output and the LSP `textDocument/publishDiagnostics` output
consume the same structured value; they do not reinterpret rule messages
independently.

Run a validation command with `--format json` to inspect the contract:

```bash
mitase validate workspace . --format json
```

Each item in `diagnostics` contains these fields:

- `code`: stable validation rule code.
- `phase`: validation phase (`config`, `graph`, `targets`, or `scope`).
- `severity`: `error`, `warning`, or `info`.
- `reason`: the human-readable explanation.
- `primary`: the primary repository span. `path`, `line`, `column`,
  `end_line`, and `end_column` make the location usable by editor clients;
  values that are not known are `null`.
- `related_spans`: additional locations and their explanations.
- `subject` and `reference`: structured specification or repository subjects
  when a diagnostic relates two exact entities.
- `candidates`: deterministic resolution candidates when a declaration is
  unresolved, ambiguous, or unsupported.
- `evidence`: structured validation evidence.
- `suggested_action`: an optional next action.
- `fix`: an optional safe-fix description. Mitase reports this information;
  it does not apply repository changes.

Candidates are evidence for explaining a resolution failure, not permission
to choose on the user's behalf. Ambiguous resolution remains a validation
error until the author makes the declaration exact.

Authoring documents also have configurable per-file safety ceilings:

- `MITASE-AUTHORING-005` reports a document whose nonblank source line count
  exceeds `validation.authoring.limits.max_nonblank_lines` (default `1000`).
  Blank lines are ignored; comments count.
The line ceiling is a fixed error in Standard and Strict presets, runs in the
Graph phase, and includes `actual` and `configured-limit` evidence. Split a
large document or raise the positive limit in `mitase.yaml`.

`MITASE-INVENTORY-001` is a fixed error when an enabled source inventory
provider cannot complete discovery. Target and proof resolution diagnostics
are withheld for that snapshot because an incomplete inventory cannot establish
that a reference is absent; fix the reported source/provider failure and rerun
validation.

`MITASE-SCOPE-001` reports active production code with no applicable current
Criterion. Empty repositories, support-only workspaces, and planned-only
workspaces remain valid. `MITASE-SCOPE-002` reports an ownership scope whose
expansion exceeds its configured limit; the affected assessment is partial,
and the preset controls its severity. `MITASE-PROOF-005` reports proof
evidence whose applicability is unknown, such as a conditionally reachable
native test or externally collected checker. Unknown evidence is not counted
as an owner.

`MITASE-TEST-001` identifies one exact active native test identity that has
neither a current Proof owner nor a valid native-test audit assignment.
Standard reports it as informational; Strict raises it to a warning. Repositories may set
`validation.rules.MITASE-TEST-001` to `error` when the discovered inventory is
complete enough for that gate. An audit assignment records exact active tests
as supporting evidence for one current Proof or as a regression test, with a
rationale. It never creates an owner or requires a Requirement for each test.
Conditional, inactive, ambiguous, or otherwise non-decisive identities are not
reported as unclaimed. Incomplete inventory scopes remain visible in
`report graph`, so discovered test records do not imply that the full test set
was found.

`MITASE-TEST-002` identifies an exact native test whose applicability could
not be established. It is a warning in Standard and an error in Strict by
default. This is separate from collection completeness: an active test in a
partial runner collection uses `MITASE-INVENTORY-002`, while a complete
collection containing an applicability-unknown test uses `MITASE-TEST-002`.
A test already linked to a Proof is covered by its existing invalid or
unknown-owner diagnostic, so this finding does not duplicate that failure.
The graph reports ownership status and applicability separately.

`MITASE-TEST-003` is an error for an unreadable, malformed, or out-of-workspace
audit manifest, and for a group that names an unknown profile, Proof, test
identity, inactive test, or repeated membership. Invalid audit entries never
exempt tests from `MITASE-TEST-001`.

## Specification quality diagnostics

Quality diagnostics (`MITASE-QUALITY-*`) report structurally unnatural
specifications: repeated normative statements across layers and incoherent
responsibility bundles. They run in the Graph phase in both Standard and
Strict presets. Heuristic findings remain advisory; deterministic duplicate
obligations are warnings in Standard and errors in Strict. A workspace with
only advisory quality findings still passes `mitase check`; existing errors
are unchanged and never weakened.

Filter the quality-only subset by code prefix in text, JSON, and LSP output:

```bash
mitase check . --format json | jq '[.diagnostics[] | select(.code | startswith("MITASE-QUALITY-"))]'
```

Each finding carries stable string key/value `evidence` (matched statements,
signs, reference counts, shared tokens or targets, component sizes), the
subject and counterpart anchors, and a `suggested_action` describing the
authoring choice. Mitase offers no automatic fix: keep the local condition,
generalize the reusable decision, split by responsibility, consolidate the
obligation, or record why the shape is intentional.

For the rule table, comparison rules, negative controls, and what is
deliberately not decided mechanically, see [Spec quality
diagnostics](../../understand/quality/spec-quality-diagnostics.md).

The text format is a compact human-readable view of the same diagnostic. Use
JSON when an integration needs stable fields or exact locations.

For the complete 0.1.x JSON result, stream, and exit-code contract, see the
[CLI machine contract](./cli-machine-contract.md).
