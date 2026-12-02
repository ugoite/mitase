---
title: "Spec quality diagnostics"
description: "Stable Q001-Q005 contract for structurally unnatural specifications."
sidebar_position: 2
---

# Spec quality diagnostics

<!-- FEAT-DOCS-001 -->

Q001–Q005 report structurally unnatural specifications with evidence so
authors can decide whether each layer carries its own meaning. Heuristic
findings remain advisory. The deterministic duplicate-obligation finding is a
warning in Standard and an error in Strict because repeating the same current
guarantee on the same implementation boundary is a structural defect.

All five diagnostics use the shared diagnostic shape (`code`, `phase`,
`severity`, `primary`, `related_spans`, `subject`, `reference`, `evidence`,
`suggested_action`). `phase` is `graph`. Output order and content are
deterministic for the same input. Only code-prefix filtering
(`MITASE-QUALITY-*`) is needed to select the quality-only subset in text, JSON,
and LSP output. Mitase offers no automatic fix.

## Rule table

| Code | Name | Fires when | Severity |
| --- | --- | --- | --- |
| `MITASE-QUALITY-001` | Layer Echo | A Criterion's direct `governed_by` Policy rule `statement` and the Criterion `statement` are equal after conservative normalization, with sufficient length. | Warning |
| `MITASE-QUALITY-002` | One-off Policy | A Policy shows at least 3 of 4 signs, including mandatory single downstream Criterion: (a) exactly one downstream Criterion, (b) shared concrete number, API, or file token, (c) high statement similarity, (d) strongly overlapping evidence and implementation targets. | Warning |
| `MITASE-QUALITY-003` | Fragmented Requirement | A Requirement's Criterion–Feature bipartite graph has 5+ Criteria, 3+ connected components, the largest component holds 40% or fewer of the Criteria, and implementation relations are sufficiently resolved. | Warning |
| `MITASE-QUALITY-004` | Duplicate Obligation | Criteria have equal normalized normative text and share a current implementation boundary, including exact aliases and same-file nested scopes, including sibling Criteria in one Requirement. A common Policy is optional context. Distinct, uniquely guaranteed current Contracts with structurally different resolved boundaries are not reported as duplicates; IDs, roles, and aliases alone do not distinguish them. | Standard: Warning; Strict: Error |
| `MITASE-QUALITY-005` | Redundant Rule Description | A non-empty Policy `description` equals one of its `rule.statement` values after normalization. | Info |

## Comparison rules

- Normalization is limited to Unicode compatibility normalization, case,
  leading/trailing and repeated whitespace, and obvious presentational
  punctuation. It never removes must/should modality, negation, comparison
  operators, numbers, or target names. It is deterministic in Japanese and
  English.
- Only Q002 may use language-independent character n-gram-style similarity.
  Deterministic decisions (Q001/Q004/Q005) never fire on fuzzy similarity
  alone.
- Q003 uses only direct `satisfies` Criterion-to-Feature relations, joined
  within the same Feature. Facets never split one Feature or Criterion.
  `exposes` is never treated as `satisfies`. Planned, absent, or unresolved
  relations are never counted as independence; when relations are too sparse,
  the existing coverage diagnostics own the finding and Q003 stays silent.
- Q004 requires exact normalized text and a shared or nested current
  implementation boundary derived from exact inventory identities and source
  ranges. It does not infer cross-file delegation. It does not require a Policy layer that sparse authoring can
  legitimately omit. Separate, uniquely guaranteed current Contracts with
  different resolved kinds, sources, or participant identities establish
  independent guarantee boundaries. Contract IDs and target aliases alone
  do not distinguish boundaries. The same text with distinct
  implementation identities stays silent. Standard and Strict evaluate the
  same duplicate pairs; only severity changes.
- Q005 ignores Policies with an empty description.

## Evidence and messages

Each diagnostic carries stable string key/value evidence (for example
`normalized_statement_equal=true`, `governed_by=direct`, matched signs,
reference counts, shared tokens or implementation boundaries, component sizes and ratios,
scores and thresholds where applicable). The primary location is the
Criterion (Q001–Q004) or Policy (Q005) line and column; the related span is
the counterpart anchor. File plus anchor identity is always preserved when an
exact position is unavailable.

Q001 example shape:

```text
MITASE-QUALITY-001 [warning]
Policy POL-EXAMPLE-001#rule.governance and Criterion
REQ-EXAMPLE-001#criterion.bound express the same normative statement.
Evidence: normalized_statement_equal=true; governed_by=direct.
Suggested action: Keep the local acceptance condition in Criterion.
Either generalize the Policy into a reusable decision rule, or remove/merge
that Policy if it has no independent meaning.
```

## Negative controls

The following shapes are intentionally silent and are covered by regression
tests:

- short shared phrases below the minimum length, negated or numerically
  distinct statements, and indirect (non-`governed_by`) topic overlap;
- a single-Criterion Policy that states a genuine reusable invariant (for
  example a security boundary) without the remaining Q002 signs;
- one Feature shared across Facets (`core`/`backend`/`frontend`/MCP) without
  fragmentation;
- legitimately parallel Criteria on distinct surfaces whose current exact
  implementation identities do not overlap;
- distinct Policy descriptions that merely share vocabulary.

## What v0.2.5 does not decide mechanically

- Whether a `governed_by` derivation is causally correct.
- Whether a Criterion sentence is truly falsifiable as natural language.
- Whether a named test semantically proves the Criterion. An exact `verifies`
  claim existing and a test proving intent are different facts.

These remain authoring-guide and human-review concerns. Future diagnostics may
cover them only when a verifiable structural condition is found; guessing
never becomes a hard gate.

## Continue with these pages

- [Spec anti-patterns](./spec-antipatterns.md) for the authoring principles
  behind these signals
- [Diagnostics](../../workflows/repository/diagnostics.md) for consuming
  diagnostics in CLI and CI
