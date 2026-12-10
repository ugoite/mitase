---
title: "Mitase 0.3.7 release notes"
description: "Restore exact static inventory for Tokio tests on standard Rust test targets."
sidebar_position: 18
---

# Mitase 0.3.7 release notes

Mitase 0.3.7 recognizes Tokio's `#[tokio::test]` declarations as exact native
tests when Cargo identifies the target as using the standard libtest harness.
This prevents complete Rust inventory from omitting tests that the standard
runner executes and lets sparse v3 verification references resolve them.

## Changes

- Rust inventory emits the existing exact native-test identity for
  `#[tokio::test]`, including when it appears through a statically resolved
  `cfg_attr`.
- Unknown cfg conditions that could add a Tokio test preserve partial-scope
  reporting. Arbitrary namespaced `::test` attributes remain unrecognized.
- Custom and unavailable Cargo harnesses remain partial and receive no guessed
  test identities. Mitase does not expand procedural macros, execute tests, or
  run build scripts.
- The installer selects `v0.3.7` by default. Release acceptance checks exact
  identity, complete scope, and Proof resolution on the packaged archives.

## Compatibility and boundaries

Mitase remains pre-v1. No compatibility reader or migration path is added.
The existing CLI and graph contracts are unchanged. This release only corrects
static Rust inventory for a known libtest-producing attribute; it does not
claim that test bodies passed.

Install the 0.3.7 Unix archive for your supported target, or use the installer;
the installer selects `v0.3.7` by default.

## Validation

The release candidate runs the root `mise run ci` gate, release acceptance,
the v0.3 cutover-debt audit, and native package smoke on all four supported
Unix targets. See the [release acceptance record](./release-acceptance.md) and
the [candidate identity contract](./release-candidate-contract.md) for the
exact source and artifact promotion process.
