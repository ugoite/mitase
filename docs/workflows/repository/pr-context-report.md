---
title: "PR Context Report"
description: "Trace two committed snapshots to their declared specification responsibilities and verification evidence."
---

# PR Context Report

`mitase report pr` builds a read-only review context from two commits already
available in one Git repository. It reads the exact base and head snapshots;
uncommitted changes are excluded and Mitase never fetches missing commits.

```bash
mitase report pr --base origin/main --head HEAD --format markdown
mitase report pr --base <base-sha> --head <head-sha> --format json
mitase report pr --base origin/main --head HEAD --format json --gate
```

JSON uses the `mitase/cli/v2` envelope and identifies its report payload with
`mitase/pr-context-report/v7`. Verification evidence includes exact declared
relations to current native test identities and their shared structural
assessments; it carries no runner command or result. The report compares every
configured inventory profile on base and head, includes each profile's
assessment completeness and collection scope states, and lists Criterion
implementation-identity and Proof-state transitions with canonical boundaries
and exact owner identities. Implementation aliases that resolve to the same
artifact identity are reported once.
Active native-test audit assignment additions and changes are review-required;
removing an assignment from a test that remains active is a regression.
It also exposes effective scope changes such as removed profiles, roots,
inventory scopes, added exclusions, and weaker validation severity. The JSON
envelope status is partial when a required base or head profile assessment is
incomplete or unavailable; a legacy base also keeps the report partial. An
incomplete inventory is unknown evidence, not proof of absence.
JSON and Markdown render the same typed report.
Items and their evidence are sorted deterministically.

`--gate` adds `data.gate` to the report and returns exit code 1 when the
comparison proves a current Proof or validation scope was reduced, or when a
required base/head inventory comparison is unavailable or incomplete. A
strict subset loss of resolved implementation identities is also a proven
regression; identity replacement is review-required, and unresolved identities
make the comparison incomplete. The
gate reuses the same base/head profile evaluations and canonical comparison
facts as the report. It classifies deterministic regressions, review-required
changes, and incomplete evidence separately; review-required changes alone do
not fail the command. CI should invoke it with an immutable base revision and
the tested head revision. A successful gate means the comparison evidence was
complete and no deterministic reduction was found; it does not mean tests ran
or passed.

The gate checks both sides of every comparable profile. A profile newly added
at head needs complete head evidence but has no base evidence by definition; a
removed profile needs complete base evidence and is reported as a regression.
Legacy bases, stale or unavailable inventories, partial/selected/unknown
scopes, and changed Proof states that cannot be resolved do not pass. Severity
or preset reductions are themselves deterministic scope reductions, so the
head cannot remove or weaken its own gate and still receive a successful
comparison. Existing `scope_changes` show the effective before/after settings.

The report lists changed files and resolvable symbols, direct Binding owners,
upstream Criterion/Policy/Philosophy relations, always-review items, declared
verification assessments on both snapshots, and evidence gaps. A removed
currently valid claim is marked as lost. Invalid declarations that were
already invalid at base are not described as lost evidence.

Optional always-review rules belong in `mitase.yaml`:

```yaml
schema: mitase/config/v2
review:
  always:
    - id: frontend-review
      paths: ["web/src/**"]
      items: [POL-006, PHIL-INTERACTION-001]
```

Each listed item must resolve in the current specification graph. A matching
rule contributes an `always` display reason with the rule ID and changed path;
it does not create a new graph relation or count as direct impact.

The report describes declarations and resolvable repository evidence. A valid
current native test proof-owner relation does not mean its test ran or passed.
The command does not execute verifiers, modify specifications, or decide
whether a Philosophy or Policy is substantively satisfied. Reviewers make
those judgments. The active profile does not suppress profile comparisons in
the report.
