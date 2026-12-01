---
title: "Mitase 0.3.2 release notes"
description: "Exact external inventory identity, stricter proof ownership, and multi-profile acceptance for the pre-v1 0.3 line."
sidebar_position: 13
---

# Mitase 0.3.2 release notes

Mitase 0.3.2 hardens the v0.3 sparse specification model for repositories
that use multiple test runners, checkers, profiles, and independently failing
implementation boundaries. It keeps authoring v3 and the execution-free
product boundary introduced by v0.3.0.

## Changes

- External inventory units retain their canonical identity when snapshots are
  merged. Multiple checkers registered in one `mise.toml` remain distinct, and
  a checker is eligible as a Proof owner only when its task and exact active
  source entrypoint resolve from repository evidence.
- Inventory completeness is reported per configured profile and collection
  scope. Missing evidence is not treated as an empty complete inventory;
  partial, unknown, inactive, and complete states remain distinct.
- Deterministic duplicate normative obligations are errors in Strict even
  when separate IDs or owners are used. Independently scoped guarantees remain
  separate, while different Proof labels or observation text cannot create a
  new guarantee by themselves.
- Strict validation uses discovered native-test ownership and changed-artifact
  ownership evidence. Reports expose unclaimed, unknown, and inactive tests
  without requiring a Requirement for every test or weakening incomplete
  inventory into a completeness claim.
- Canonical reports and PR evaluation show profile-specific obligations and
  proof regressions from the shared assessment. Facet views distinguish
  boundary-specific evidence from proof shared at a broader canonical scope.

## Compatibility and boundaries

Mitase remains pre-v1. The v0.3 line does not promise compatibility with
earlier authoring or machine-report contracts. No new mandatory authoring
fields are required for this release. External collectors and repository
tooling supply inventory evidence and execute tests or checkers; Mitase
resolves and evaluates the evidence but does not run those tools or infer test
assertion meaning or execution results.

The release acceptance covers a multi-profile Ugoite-shaped fixture with
Cargo/nextest, Deno tasks, configured Vitest and Playwright projects, and
multiple Mise checkers in one manifest. It is not a claim that Ugoite's full
specification has been migrated or that its production CI has become faster.

Install the 0.3.2 Unix archive for your supported target, or use the installer;
the installer selects `v0.3.2` by default. Earlier release tags and artifacts
remain immutable.

## Validation

The release gate checks the strict self-specification, multi-profile and
multi-checker acceptance, exact ownership and duplicate-obligation controls,
packaged-binary contracts, and the pre-v1 cutover-debt audit. The
[release acceptance record](./release-acceptance.md) documents the fixture and
its measured resource profile. Artifact identity and same-byte promotion follow
the [candidate identity contract](./release-candidate-contract.md).
