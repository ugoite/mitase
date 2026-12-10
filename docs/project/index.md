---
title: "Project decisions"
description: "Read the durable architectural decisions that shape mitase before v1."
sidebar_position: 1
---

# Project decisions

This section records decisions that should stay visible to maintainers without
making architecture jargon the first thing a new user sees.

- [Mitase Re-Foundation freeze](./mitase-re-foundation-freeze.md) — the frozen
  product boundary, phased cutover, and pre-v1 acceptance gates.
- [The v1 canonical model](./v1-canonical-model.md) — the decision behind the
  original strict, single-version model; its execution-oriented boundary is
  superseded by ADR 0002.
- [ADR 0002: Remove Work execution](./adr-0002-remove-work-execution.md) — the
  decision to keep execution lifecycle concerns outside Mitase.
- [ADR 0005: Sparse authoring and proof ownership](./adr-0005-sparse-authoring-and-proof-ownership.md) — the accepted v0.3 source and evaluation boundary.
- [ADR 0006: External inventory evidence](./adr-0006-external-inventory-evidence.md) — exact runner-collected identities and trusted checker entrypoints without test execution in Mitase.
- [ADR 0007: Canonical Proof boundaries](./adr-0007-canonical-proof-boundaries.md) — derive Proof independence from exact semantic boundaries and project evidence once.
- [ADR 0008: Native test ownership audit](./adr-0008-native-test-ownership-audit.md) — report discovered native tests that do not have a current Proof owner without requiring a per-test specification ledger.
- [ADR 0009: Strict ownership audit defaults](./adr-0009-strict-ownership-audit.md) — make unclaimed tests visible in Strict and require changed-artifact ownership by default.
- [ADR 0010: Canonical Contract identity](./adr-0010-canonical-contract-identity.md) — share resolved Contract identity between Proof assessment and deterministic duplicate checks.
- [ADR 0012: Native test audit roles](./adr-0012-native-test-audit-roles.md) — record exact supporting and regression tests while preserving one primary owner per Proof.
- [ADR 0014: Static Rust cfg reachability](./adr-0014-static-rust-cfg-reachability.md) — keep Rust inventory static and partial when unknown cfg values can change reachability.
- [ADR 0015: Static Tokio test inventory](./adr-0015-static-tokio-test-inventory.md) — recognize exact Tokio test attributes on standard libtest targets without macro execution.
- [External test inventory](./external-test-inventory.md) — the snapshot contract for exact runner-collected tests and trusted checkers.
- [Mitase v0.3.0 implementation specification](./mitase-v0.3.0-final-specification.md) — the authoring, proof, cutover, and release contract.
- [ADR 0003: Bounded bootstrap initialization](./adr-0003-bounded-bootstrap-initialization.md) —
  the narrow exception that permits creating missing Mitase-owned bootstrap
  metadata without reopening workspace mutation.
- [Release candidate identity](./release-candidate-contract.md) — the
  reproducible source and artifact identity contract for release promotion.
- [Release train acceptance](./release-acceptance.md) — the v0.3.7 candidate gates and historical v0.3.0–v0.3.6 profiles.
- [0.3.7 release notes](./release-notes-0.3.7.md) — Tokio native-test
  inventory for standard Rust test targets.
- [0.3.6 release notes](./release-notes-0.3.6.md) — exact native-test audit
  roles and fail-closed Rust inventory boundaries.
- [0.3.4 release notes](./release-notes-0.3.4.md) — native test applicability,
  verification-scope regression gates, and release acceptance.
- [0.3.3 release notes](./release-notes-0.3.3.md) — complete inventory scopes,
  canonical Proof boundaries, all-profile reports, and native runner acceptance.
- [0.3.2 release notes](./release-notes-0.3.2.md) — strict ownership audits,
  deterministic duplicate checks, multi-profile completeness, and checker
  identity validation.
- [0.3.1 release notes](./release-notes-0.3.1.md) — multi-runner inventory evidence, canonical Proof boundaries, and native-test ownership audit.
- [0.3.0 release notes](./release-notes-0.3.0.md) — sparse authoring v3,
  derived proof ownership, and the v0.3 breaking release line.
- [0.2.0 release notes](./release-notes-0.2.0.md) — the stable v2-only source
  line, explicit migration path, and release boundary.
- [0.2.2 release notes](./release-notes-0.2.2.md) — the Facet Projection
  report on the stable v2-only line.
- [0.2.3 release notes](./release-notes-0.2.3.md) — the Authoring Authority /
  Semantic IR Re-Foundation on the stable v2-only line.
- [0.2.4 release notes](./release-notes-0.2.4.md) — default authoring document
  safety limits for bounded specification files.
- [0.2.5 release notes](./release-notes-0.2.5.md) — evidence-backed quality
  diagnostics for structurally unnatural specifications.
