---
title: "ADR 0015: Static Tokio test inventory"
description: "Recognize Tokio tests without executing procedural macros or custom harnesses."
sidebar_position: 16
---

# ADR 0015: Static Tokio test inventory

**Status:** Accepted
**Date:** 2026-12-10
**Amends:** ADR 0008 and ADR 0013 for Rust native-test identity and completeness.

## Context

Cargo's standard libtest harness executes functions marked with Tokio's
`#[tokio::test]` attribute, but source-only Rust inventory previously
recognized only the built-in `#[test]` attribute. A standard Cargo test target
could therefore appear complete while omitting an active test and leaving an
exact verification reference unresolved. Procedural-macro expansion remains
outside Mitase's static inventory boundary.

## Decision

1. In a Cargo target known to use standard libtest, recognize the built-in
   `#[test]` attribute and the exact `#[tokio::test]` path as native-test
   declarations. Their source identities retain the existing Rust manifest,
   target, harness, path, and module/function naming rules.
2. Do not infer test identity from arbitrary namespaced attributes ending in
   `::test`. Their expansion and runner identity are unknown to static
   inventory. Do not execute procedural macros, tests, build scripts, or
   custom harnesses.
3. Apply the same recognition inside statically resolved `cfg_attr` forms. If
   an unresolved `cfg_attr` condition could add a recognized native-test
   attribute, preserve the existing partial-scope behavior.
4. Keep custom or unavailable Cargo harnesses partial and do not emit guessed
   identities for their source functions, including functions marked with
   `#[tokio::test]`.

## Consequences

Exact references to Tokio tests resolve for standard libtest targets, and
reverse ownership audits include those identities. Static inventory remains
execution-free and fails closed when cfg reachability or harness identity is
unknown.
