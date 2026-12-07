---
title: "ADR 0014: Static Rust cfg reachability"
description: "Preserve Rust inventory completeness when repository-defined cfg values are unknown."
sidebar_position: 15
---

# ADR 0014: Static Rust cfg reachability

**Status:** Accepted
**Date:** 2026-12-07
**Amends:** ADR 0008 and ADR 0013 for Rust inventory reachability and completeness.

## Context

Cargo metadata describes declared targets, features, and target platform, but
does not report arbitrary `rustc-cfg` values emitted by a package's build
script. Such values can select modules, change `#[path]` resolution, and add or
remove native test identities. Executing a build script would cross Mitase's
static inventory boundary and could run arbitrary repository code.

## Decision

1. Resolve cfg predicates from the selected profile's known Cargo features and
   target configuration. Preserve known true and false conditions as exact
   reachability facts.
2. Do not execute build scripts or infer their emitted cfg values. A package
   having a build script does not by itself make inventory partial.
3. When an unresolved cfg can change an item's presence, module reachability,
   Rust `#[path]`, or native-test identity, mark the owning Rust inventory
   scope partial. Unknown cfg attributes with no inventory effect and unknown
   attributes inside a statically inactive branch do not make the scope
   partial.
4. Continue collecting source items and native tests where their identity can
   be represented without guessing. Conditional native-test reachability
   remains conditional. If an unknown module path, unresolved external module,
   or conditional include cannot be located exactly, omit that branch and
   preserve the partial scope instead of guessing a path or failing the whole
   inventory.
5. Surface the scope through existing inventory completeness contracts. Do
   not add a build-script protocol, generated-cfg cache, execution capability,
   or compatibility format.

## Consequences

Known platform and feature conditions remain complete and deterministic.
Repository-defined conditions that can affect Rust inventory are explicitly
incomplete until their effects can be established through an existing static
input. Builds remain outside Mitase, and downstream validation can distinguish
an incomplete inventory from an empty or complete one.
