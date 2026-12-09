---
title: "Mitase 0.3.6 release notes"
description: "Exact native-test audit roles and fail-closed Rust inventory boundaries."
sidebar_position: 17
---

# Mitase 0.3.6 release notes

Mitase 0.3.6 makes active native tests auditable without turning each test into
a Requirement, while preserving one primary owner for each Proof. It also
reports when static Rust inventory cannot establish the tests selected by
custom Cargo harnesses or build-script cfg values.

## Changes

- A repository-owned `mitase/native-test-audit/v1` manifest can group exact
  active native-test identities as supporting evidence for a current Proof or
  as regression coverage. Audit roles do not become Proof owners or change
  Proof coverage. `MITASE-TEST-001` remains configurable; unregistered active
  tests still fail when a repository adopts its error severity.
- Graph and PR context reports include audit assignments. Removing an active
  assignment is a regression; adding or changing one requires review.
- Rust targets with custom or unavailable test harness metadata remain visible
  as incomplete inventory. Mitase emits exact native-test identities only for
  standard libtest targets; product symbols and source inventory remain
  available.
- Rust reachability resolves Cargo features and built-in target cfg values.
  When an unresolved cfg could affect module or test reachability, the
  affected inventory scope remains incomplete. Build scripts are never run
  or inspected for emitted cfg values.
- The installer selects `v0.3.6` by default. The release candidate smoke tests
  the exact A/B audit case and rejects an added unregistered C test on all four
  supported Unix targets.

## Compatibility and boundaries

Mitase remains pre-v1. The graph report is `mitase/graph-report/v3` and the PR
context report is `mitase/pr-context-report/v7`; older report contracts have
no compatibility adapters. This release adds no migration path. Rust
inventory reads repository sources and Cargo target metadata but does not run
tests, build scripts, or custom harnesses, and it does not claim that test
bodies passed.

Install the 0.3.6 Unix archive for your supported target, or use the installer;
the installer selects `v0.3.6` by default.

## Validation

The release candidate runs the root `mise run ci` gate, release acceptance,
the v0.3 cutover-debt audit, and native package smoke on all four target
runners. See the [release acceptance record](./release-acceptance.md) and the
[candidate identity contract](./release-candidate-contract.md) for the exact
source and artifact promotion process.
