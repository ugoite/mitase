---
title: "ADR 0005: Sparse authoring and proof ownership"
description: "Define the v0.3.0 cutover to sparse authoring, derived relations, and single-owner proof obligations."
sidebar_position: 6
---

# ADR 0005: Sparse authoring and proof ownership

**Status:** Accepted
**Date:** 2026-11-29  
**Amends:** ADR 0004 for the v0.3 authoring source line. Published v0.2.x
tags retain their historical v2 behavior; current source uses the accepted v3
contract.

## Context

The v0.2.5 implementation has both a long authoring form tied closely to the semantic model and a separate short form. Its self-spec repeats target kind, role, facet, responsibility, selectors, claims, coverage links, runner presets, readiness probes, and parts of the native inventory. Validation, readiness, facets, queries, PR reports, and the editor contain overlapping relationship or verification logic.

The current model still has useful information. Repository-owned intent, typed direct relations, exact artifact resolution, lifecycle, explicit independent boundaries, current versus catalog state, structured diagnostics, source provenance, inventory, and change impact remain product responsibilities. Removing repeated input must not remove these facts or infer them from names.

ADR 0004 establishes authoring as the only source authority and forbids the derived semantic representation from becoming another accepted input format. The v0.3 source line makes that boundary stricter: its one authoring grammar is a sparse typed frontend, and its IR, resolved graph, proof obligations, and projections remain derived.

## Decision

1. v0.3.0 selects authoring v3 with `mitase/config/v2`. Its typed collections replace the separate long and short source grammars. v0.2 source and config are rejected by the v0.3 compiler. No compatibility parser or source migration command is shipped.
2. Authors write independent normative statements and exact semantic relations once. The compiler derives default criteria, artifact bindings, aliases' reverse relations, current/catalog indices, and display state when these are uniquely determined. It rejects missing meaning and ambiguous identities rather than guessing.
3. Every current behavioral Criterion creates a default proof obligation without requiring a test declaration. A declared `verifies` field names one exact owner. Independent observations use explicit proofs only when distinct criterion statements would lose a meaningful shared boundary. Each explicit proof has one owner slot. Owner eligibility requires a resolved native test identity and evidence that the test belongs to a supported active harness. Test execution, assertions' semantic adequacy, and results remain outside Mitase.
4. Explicit Features, ownership scopes, facets, exposure, and contracts describe independent responsibility or contractual boundaries. Inventory-backed structure is projected without requiring a source catalog of every public symbol, helper, test, reverse edge, or package command. Ownership cannot be inferred from naming similarity, arbitrary dependencies, or broad globs.
5. Standard and strict presets evaluate the same snapshot into the same semantic graph, obligations, and facts. Only configurable diagnostic severity may differ. Fixed structural and security errors cannot be lowered. Readiness probes do not select or hide current obligations.
6. Workspace validation, change validation, CLI reports, LSP, editor integrations, generated documentation, and coverage summaries consume one resolved evaluation or its official projections. No consumer recomputes ownership or proof validity.
7. The product boundary and release train from the Re-Foundation freeze, ADRs 0002 and 0003, and the candidate identity contract remain. `init` retains its bounded bootstrap exception. Test execution, CI management, planning, agent lifecycle, patch application, and publishing stay in repository tooling.

## Consequences

The cutover changes source syntax, configuration schema, diagnostic contracts, and CLI JSON contracts. Public Rust APIs may change. v0.2.x tags and artifacts remain immutable historical releases. A breaking cutover may retire obsolete parsers, conversion crates, duplicate validators, compatibility outputs, and snapshots without aliases.

Change validation needs an explicit rule for a v0.2 base during the first v0.3 transition. It must not silently treat an unreadable base as empty or claim old-to-new semantic ownership coverage. After the cutover commit, normal v0.3 base/head comparisons use the same loader and snapshot model.

Native test support is bounded by the identities and harness membership the inventory providers can establish. Unknown dynamic or project-specific test generation remains visible as partial evidence until providers support it. Static ownership does not state whether a test passed or whether its assertions prove the human meaning.

## Implementation contract

The complete authoring, identity, lifecycle, proof, diagnostic, projection, cutover, acceptance, and release requirements are specified in [Mitase v0.3.0 implementation specification](./mitase-v0.3.0-final-specification.md). That document is the reviewable implementation contract for this ADR. A requirement that conflicts with the product boundary in the Re-Foundation freeze or ADRs 0002–0004 must be revised before its implementation PR is merged.
