---
title: "ADR 0007: Canonical Proof boundaries"
description: "Derive Proof independence from exact semantic boundaries and project evidence once."
sidebar_position: 8
---

# ADR 0007: Canonical Proof boundaries

**Status:** Accepted
**Date:** 2026-11-30, amended for v0.3.3
**Amends:** ADR 0005 for v0.3.1 Proof assessment and facet projection.
**Amended by:** ADR 0010 for canonical Contract identity and duplicate-obligation boundaries.

## Context

v0.3.0 correctly derives one default Proof for each current Criterion and
requires one eligible owner. Its explicit Proof split still allowed different
observation text to make multiple obligations look independent. Facet reports
also copied Criterion-wide owners onto every implementation row, implying
facet-specific evidence that the model had not established.

The graph already has exact Criterion, Contract guarantee, and resolved
implementation relations. Those relations can represent meaningful boundaries
without counting target rows, facets, Contract participants, test levels, or
display text as additional obligations.

## Decision

1. A current Criterion still creates one default Proof. Its boundary is the
   unique Contract that explicitly guarantees it when one exists; otherwise
   the boundary is the Criterion. Contract participant count never multiplies
   that obligation.
2. Explicit Proof scopes resolve to one canonical boundary: a guaranteed
   Contract when the scope is its source or participant, or the exact resolved
   implementation identity when the scope is a Criterion implementation.
   Target aliases for the same artifact and different references into the same
   Contract therefore resolve to the same boundary and cannot create extra
   obligations. During independence checks, exact implementation artifacts
   from the same source file whose source ranges are equal or nested are one
   structural boundary; sibling ranges remain distinct. Cross-file delegation
   is not inferred without an explicit inventory relation.
3. Observation text is explanatory only. Different text, proof IDs, owner
   identities, facets, or implementation counts cannot establish a distinct
   boundary. Two explicit Proofs resolving to one boundary are a fixed
   `MITASE-PROOF-004` error. An unknown scoped applicability remains unknown.
4. One exact owner may own multiple distinct boundaries. A Criterion without
   an existing structural boundary remains one shared Proof; Mitase does not
   infer per-target, per-facet, per-participant, or per-test-level Proofs.
5. Facet projection lists Proof evidence once under its canonical boundary.
   Only exact Artifact-scoped evidence is associated with matching facet rows;
   shared Criterion and Contract evidence is not copied across those rows.
   The facet report contract is `mitase/facet-projection-report/v5`, as amended
   by ADR 0010.
6. `MITASE-QUALITY-004` is deterministic when normalized normative text is
   equal and current implementation boundaries are the same or nested within
   one source range. A common Policy is optional diagnostic context, not a
   prerequisite. Contract independence is determined by the canonical resolved
   source and participant artifact identities, with same-file containment
   handled as one boundary; labels and declaration structure do not add
   boundaries. The same pairs are evaluated in Standard and Strict;
   Standard reports a warning and Strict an error. Heuristic quality findings
   remain advisory.
7. No authoring field, runner command, execution result, `covers` relation, or
   compatibility parser is added. Proof ownership remains a static relation;
   tests and checkers are still run by external repository tooling.

## Consequences

ProofAssessment is the sole evaluator of boundary identity, duplicate splits,
and owner completeness. Diagnostics, PR context, CLI, LSP, and facet reports
consume those facts. The change deliberately tightens the v0.3 authoring and
machine-report contract before v1; v0.3.0 tags and artifacts remain historical
and immutable.
