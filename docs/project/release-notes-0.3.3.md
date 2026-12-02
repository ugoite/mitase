---
title: "Mitase 0.3.3 release notes"
description: "Complete inventory assessment, canonical Proof boundaries, and all-profile reports for the pre-v1 0.3 line."
sidebar_position: 14
---

# Mitase 0.3.3 release notes

Mitase 0.3.3 strengthens the v0.3 specification compiler for repositories
whose obligations span several inventory profiles and native test runners.
It keeps sparse authoring v3 and does not add mandatory authoring fields.

## Changes

- Strict validation now reports missing, partial, selected-only, and unknown
  configured inventory scopes through the shared severity system. Incomplete
  evidence does not become a complete empty inventory; invalid or stale
  evidence remains a fixed error.
- Proof ownership and deterministic duplicate-obligation checks share a
  canonical resolved Contract boundary. Contract names, roles, aliases,
  ordering, and repeated participants cannot create a distinct obligation.
- The official graph and pull request reports expose the same evaluation for
  every configured profile, including profile-specific collection state,
  Proof owners, native-test ownership, checker evidence, and scope reductions.
- The release acceptance includes native runner collection from a pinned
  Ugoite revision for Vitest, Playwright, Nextest, and Deno. Mitase resolves
  that evidence but does not execute runners or infer assertion meaning.

## Compatibility and boundaries

Mitase remains pre-v1. The v0.3 line does not promise compatibility with
earlier authoring or machine-report contracts. This release adds no required
YAML fields, migration reader, runner command, or test ledger. Repository
tooling collects and executes tests and checkers; Mitase resolves exact
identities and evaluates declarative relationships. Test execution, assertion
quality, and pass/fail results remain external responsibilities.

The Ugoite acceptance is a bounded native collection probe, not a full
specification migration or a production CI speedup. Earlier tags and release
artifacts remain immutable.

Install the 0.3.3 Unix archive for your supported target, or use the installer;
the installer selects `v0.3.3` by default.

## Validation

The candidate runs the root `mise run ci`, the v0.3 release acceptance, the
cutover-debt audit, and native package smoke before packaging. The
[release acceptance record](./release-acceptance.md) describes the native
collection evidence and its limits. Artifact identity and same-byte promotion
follow the [candidate identity contract](./release-candidate-contract.md).
