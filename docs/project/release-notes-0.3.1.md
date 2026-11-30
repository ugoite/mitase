---
title: "Mitase 0.3.1 release notes"
description: "Multi-runner inventory evidence and canonical Proof ownership for the pre-v1 0.3 line."
sidebar_position: 12
---

# Mitase 0.3.1 release notes

Mitase 0.3.1 strengthens the v0.3 specification model for repositories with
multiple test runners and independent implementation boundaries. It keeps the
sparse authoring model and product boundary established by v0.3.0.

## Changes

- Exact native-test identities can come from built-in static inventory or a
  revision-bound `mitase/test-inventory/v1` snapshot produced by repository
  tooling. Deno tasks and configured Vitest and Playwright projects can supply
  exact identities without copying runner commands or test lists into Mitase
  authoring. Incomplete or ambiguous collection remains visible as partial or
  unknown.
- A registered Mise checker can own a Proof only when inventory evidence
  resolves its exact task to one exact source entrypoint. Mitase does not run
  the checker, tests, or collector and does not infer assertion meaning or
  execution outcomes.
- Proof boundaries derive from the Criterion, its exact guaranteed Contract,
  or an explicitly scoped exact implementation identity. Different proof IDs,
  observation text, facets, test levels, or implementation counts cannot
  manufacture independent obligations. Facet reports associate artifact-
  scoped evidence with matching artifacts and show shared evidence once at its
  canonical boundary.
- The graph report exposes each discovered native test as owned, unclaimed,
  unknown, or inactive, with source provenance. Exact active unclaimed tests
  can produce an advisory; they do not require new Requirements or turn
  incomplete discovery into a claim that no other tests exist.
- Identical source-level aliases collapse only when the adapter, path, full
  source span, and resolved native identity agree. Ambiguous identities remain
  unknown.
- Deterministic duplicate-normative detection no longer requires a shared
  Policy when normalized normative text is equal and current implementation
  identities overlap.

## Compatibility and boundaries

Mitase is pre-v1. The 0.3 line does not promise compatibility with earlier
authoring or machine-report contracts. The facet projection contract is now
`mitase/facet-projection-report/v4`; consumers of that report should adopt the
current shape. There is no migration command or compatibility parser.

Proof ownership and inventory evidence describe static identities and
relationships. Repository tooling remains responsible for collecting any
external inventory snapshot, executing tests and checkers, and recording their
results. Mitase remains a specification compiler and does not acquire runner,
workflow, or delivery responsibilities.

Install the 0.3.1 Unix archive for your supported target, or use the installer;
the installer now selects `v0.3.1` by default. Earlier release tags and
artifacts remain immutable.

## Validation

The release gate checks the strict self-specification, the Ugoite-shaped
multi-runner acceptance fixture, partial-inventory behavior, Proof-boundary
deduplication, unclaimed-test reporting, packaged-binary contracts, and the
pre-v1 cutover-debt audit. The
[release acceptance record](./release-acceptance.md) preserves the 0.3.0
resource profile and records the 0.3.1 multi-runner profile. Artifact
verification and same-byte promotion follow the
[candidate identity contract](./release-candidate-contract.md).
