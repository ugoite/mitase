---
title: "Mitase Re-Foundation freeze"
description: "The pre-v1 product boundary, acceptance gates, and phased cutover for Mitase."
sidebar_position: 2
---

# Mitase Re-Foundation freeze

**Status:** frozen
**Date:** 2026-08-29
**Scope:** pre-v1 product boundary and implementation direction

This is a foundation freeze, not a claim that every re-foundation phase is
complete. It fixes the product that later code and documentation must preserve.

This freeze records the v0.2 source line. Its references to authoring v2, the
v1 CLI, and the read-only migration command describe that historical line;
[ADR 0005](./adr-0005-sparse-authoring-and-proof-ownership.md) explicitly
amends the authoring contract for v0.3, and [ADR
0007](./adr-0007-canonical-proof-boundaries.md) refines Proof independence
for v0.3.1, and [ADR 0008](./adr-0008-native-test-ownership-audit.md)
projects discovered test ownership without turning inventory into authored
obligations. [ADR 0009](./adr-0009-strict-ownership-audit.md) refines the
Strict and change-validation defaults for those derived ownership facts. The
applicability limits are refined by [ADR
0013](./adr-0013-static-cargo-test-harnesses.md) for custom Cargo test
harnesses. [ADR 0012](./adr-0012-native-test-audit-roles.md) adds review roles
without changing Proof ownership. [ADR 0014](./adr-0014-static-rust-cfg-reachability.md)
defines static reachability when Rust inventory depends on repository-defined
cfg values. The product boundary and the decisions in ADRs 0002 and 0003 remain
in force.

## One-sentence definition

Mitase is a compiler for executable software specifications. It connects intent
to implementation and proves that a repository still satisfies its own
specification.

The operational boundary is:

> Mitase tells you what must be true. It does not make it true.

Mitase describes, connects, inspects, and verifies a repository specification.
It does not modify, execute, schedule, retry, or deliver repository work.

## Foundation boundary

### Mitase owns

- Philosophy, Policy, Requirement, Criterion, and Feature definitions;
- exact Binding and Artifact target references;
- the forward specification graph and reverse relations derived by `SpecIndex`;
- schema, relation, target, and verification validation;
- repository inventory, code intelligence, artifact resolution, and drift
  detection;
- Verification Claims, coverage, queries, diagnostics, and reporting.

### Mitase does not own

| Concern | Destination |
| --- | --- |
| WorkRequest, WorkPlan, ExecutionSlice | External planning or delivery tool |
| Shell command or test execution | External runner |
| Patch application or workspace mutation | External implementation tool |
| Agent lifecycle, Codex/Claude session, retries | External agent runtime |
| Delivery state, execution persistence, task queue | External service |

The current checkout no longer includes the former execution-oriented runtime
surfaces. Their removal was a required cutover step; this freeze remains the
design constraint for the later core, consumer-migration, and browser phases.

The single narrow exception is bounded bootstrap initialization: Mitase may
create missing Mitase-owned bootstrap metadata (`mitase.yaml` and the
spec-root marker) when initializing a workspace. It must not author normative
specification meaning or create implementation and verification artifacts. See
[ADR 0003](./adr-0003-bounded-bootstrap-initialization.md).

## Canonical domain model

```text
Philosophy
    ↓
Policy
    ↓
Requirement
    ↓
Criterion
    ↓
Feature
    ↓
Binding
    ↓
Artifact

Criterion
    ↓
Verification Claim
    ↓
Verifier / Test / Artifact
```

The saved direction is upstream to downstream. Reverse relations are derived,
not separately authored. A Binding owns the exact Artifact target. Artifact
types are extended through adapters and resolvers rather than by turning every
repository technology into a new top-level specification kind.

The minimum domain rules are:

- every Requirement has at least one Criterion;
- every implemented Feature has a valid Binding;
- every Verification Claim resolves to an existing Criterion and target;
- an implemented or verified status is derived from resolvable repository
  evidence;
- a mismatch between a human declaration and derived evidence is a diagnostic.

## Validation contract

Validation is three layered:

1. **Structural:** YAML/schema shape, ID uniqueness, and references.
2. **Semantic:** domain rules, ownership, required Criteria, and claim
   consistency.
3. **Repository:** files, symbols, tests, structured selectors, and other
   Artifact targets resolve in the current checkout.

The normal v1 CLI is correspondingly specification-only:

```text
mitase check
mitase validate
mitase normalize
mitase query
mitase show
mitase list
mitase report pr
mitase report facets
```

`mitase check` is the CI-facing whole-repository gate. `mitase normalize` is
a read-only frontend inspection surface for the derived semantic
representation and authoring provenance. `mitase show` exposes a
specification's forward relations and derived reverse relations. The CLI does
not run tests or apply changes, except for the bounded bootstrap
initialization of Mitase-owned metadata decided in
[ADR 0003](./adr-0003-bounded-bootstrap-initialization.md). The explicit read-only
`mitase migrate <source> --stdout` transition converts a legacy v1
document into v0.2 authoring syntax; it is not a compatibility alias and does
not write to the workspace.

## Dogfood acceptance

Ugoite is the first production consumer and acceptance suite. Its existing
machine-readable registry is normalized into:

```text
philosophy → Philosophy
policies   → Policy
requirements → Requirement + Criterion
features   → Feature + Binding
```

Source code, tests, OpenAPI, architecture documents, UI documents, security
documents, and CI configuration remain Artifacts. They are not added as new
top-level specification kinds.

The migration is accepted only when Ugoite's specification is parseable by
Mitase, all implemented bindings and required source/test references resolve,
existing semantics are preserved, and duplicated Ugoite-specific validation can
be removed. Mitase must validate both itself and Ugoite before the re-founded
release is considered complete.

## Phased cutover

| Phase | Outcome | Acceptance focus |
| --- | --- | --- |
| 0. Product boundary freeze | This document and ADR establish the product | README, architecture, glossary, and boundary agree |
| 1. Complete Mitase rename | One repository-controlled identity | no old product identity in active surfaces |
| 2. Remove Work runtime | Execution lifecycle leaves Mitase | no WorkRequest/WorkPlan/Agent runtime dependency |
| 3. Consolidate specification core | Thin specification libraries and CLI | index and validation work without execution crates |
| 4. Artifact resolution | Generic exact target resolution | file, directory, symbol, test, and structured selectors |
| 5. Verification model | Criteria are connected to proof claims | claims and targets resolve without running them |
| 6. Ugoite migration | First real consumer is dogfooded | no semantic loss and `mitase check` in Ugoite CI |
| 7. Coverage and query | Humans and agents can consume semantic context | reverse queries and unverified/broken reports |
| 8. Spec browser | Inspection-only visualization | UI consumes core model without mutation or execution |

The implementation should land as focused PRs. Rename precedes Work runtime
removal; Ugoite migration begins only after the specification core and
verification semantics are stable. Optional browser work follows the core, not
the other way around.

## Breaking-change policy

Mitase is pre-v1. Breaking changes are allowed and preferred when they remove a
wrong product boundary. The project will not add compatibility aliases,
deprecated internal formats, migration commands, or a compatibility parser for
the former Work schemas unless a future request explicitly requires one. The
v0.1-to-v0.2 authoring transition is an explicitly requested, read-only
canonical transformation and does not restore the former Work formats.

`mitase.yaml` and the `mitase/*` specification namespace are canonical. The
former Work schema identifiers are removed as part of the Work runtime cutover;
they are not a second source of truth.

## CI contract at re-foundation completion

Mitase's release gate will require the root repository gate:

```text
mise run ci
```

The root Mise task expands this gate across the maintained Rust, docs-site, and
VS Code surfaces, including the specification-only `mitase check .` command.
The same engine validates Mitase itself and, after migration, Ugoite. A green
result proves the declared specification agrees with the checked-out
repository; it does not grant Mitase authority to change that repository.

## Non-goals

The re-foundation does not add an AI implementation agent, task planner,
automatic source modification, patch generation, shell runner, test runner,
workflow orchestration, cloud service, collaboration server, Git hosting,
project management, or issue tracking to Mitase. The only workspace-writing
exception is bounded bootstrap initialization of Mitase-owned metadata under
[ADR 0003](./adr-0003-bounded-bootstrap-initialization.md).

For the complete vocabulary and the architectural consequences, see the
[domain glossary](../understand/model/domain-glossary.md), [architecture
guide](../understand/model/architecture.md), and [ADR
0002](./adr-0002-remove-work-execution.md).
