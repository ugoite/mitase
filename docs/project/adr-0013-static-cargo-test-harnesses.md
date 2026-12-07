---
title: "ADR 0013: Static Cargo test harness inventory"
description: "Keep custom Cargo harnesses explicit and fail closed in native-test inventory."
sidebar_position: 14
---

# ADR 0013: Static Cargo test harness inventory

**Status:** Accepted
**Date:** 2026-12-07
**Amends:** ADR 0008 for Rust native-test identity and completeness.

## Context

Cargo metadata identifies target names and source roots, but it does not define
the test IDs emitted by an arbitrary custom harness. Cargo manifests can set
`harness = false`, so treating every source `#[test]` function as a libtest
entry can claim exact identities that Cargo does not guarantee. Mitase remains
a static inventory tool and cannot execute harnesses to discover their
semantics.

## Decision

1. Use Cargo target metadata and the workspace snapshot's manifest to determine
   whether a test or bench target uses Cargo's standard libtest harness. Match
   the manifest declaration by Cargo target kind; a library crate type does not
   make an example a library target.
2. Emit exact native-test identities only for targets whose test harness is
   known to be standard libtest. Do not infer the IDs emitted by a custom
   harness or assign Proof ownership to source functions without those IDs.
3. For an active test or bench target with `harness = false`, preserve source
   and product-symbol inventory, omit guessed native-test IDs, and report the
   Cargo manifest scope as partial. Cargo bench targets remain eligible under
   their target-kind defaults even when metadata does not set `test = true`.
   A target disabled for both test and bench does not create a custom-harness
   scope.
4. When the manifest in a candidate snapshot differs from the manifest read by
   Cargo metadata, mark the Rust native-test scope partial and suppress
   potentially stale native-test IDs. This includes a virtual workspace
   manifest that controls Cargo's package membership. Continue to inspect
   source from the selected snapshot.
5. Surface incomplete Rust scopes through the existing inventory profile and
   graph contracts. Do not add runner execution, a custom test protocol, or a
   repository-tooling capability.

## Consequences

Standard Cargo test targets retain exact identities and Proof resolution.
Custom harnesses remain visible as incomplete scopes, and product source
symbols remain available for resolution. Repositories may provide a separate
static inventory through their existing external inventory mechanism when
they can establish exact identities without making Mitase execute the harness.
