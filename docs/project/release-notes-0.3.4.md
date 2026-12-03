---
title: "Mitase 0.3.4 release notes"
description: "Strict native-test applicability and an opt-in proof regression gate for the v0.3 specification compiler."
sidebar_position: 15
---

# Mitase 0.3.4 release notes

Mitase 0.3.4 strengthens evidence completeness and pull request review for the
v0.3 specification compiler. Sparse authoring v3 and the existing Proof model
remain unchanged.

## Changes

- Strict validation diagnoses an exact discovered native test with unresolved
  applicability as `MITASE-TEST-002`. The finding is independent of collection
  completeness, and an unowned test with unknown applicability is not
  misreported as a confirmed unclaimed test.
- `mitase report pr --gate` provides an opt-in blocking result for proven loss
  of current Proof ownership, strict removal of resolved implementation
  identities, or reduction of effective validation scope. Missing or partial
  comparison evidence returns `incomplete` and a failing exit code. Identity
  replacements remain review-required changes.
- Gate comparison reuses the report's existing base/head profile assessments
  and canonical Proof and scope facts. No new authoring metadata or second
  evaluator is introduced.
- Release acceptance runs the normal CLI against a Ugoite-shaped workspace
  containing a digest-pinned native Vitest Owner, and exercises unknown
  applicability plus complete and incomplete PR-gate comparisons.

## Compatibility and boundaries

Mitase remains pre-v1. The v0.3 line does not promise compatibility with
earlier authoring or machine-report contracts. This release does not add YAML
fields, a migration path, a test execution engine, or repository-specific
validation logic. Mitase assesses native identity, applicability, Proof
relationships, and comparison evidence. It does not run tests or determine
whether test assertions are meaningful.

The Ugoite collection evidence is pinned to a specific public repository
revision and declared runner scope. It is not a complete Ugoite specification
migration, a test execution result, or an end-to-end performance claim. A
repository must explicitly invoke `report pr --gate` in its CI for the gate to
block changes.

Install the 0.3.4 Unix archive for your supported target, or use the installer;
the installer selects `v0.3.4` by default.

## Validation

The candidate runs the root `mise run ci`, v0.3.4 release acceptance,
generated-document freshness, the v0.3 cutover-debt audit, and native package
smoke. See the [release acceptance record](./release-acceptance.md) and the
[candidate identity contract](./release-candidate-contract.md) for the
four-target candidate and same-byte promotion process.
