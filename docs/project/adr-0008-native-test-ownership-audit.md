---
title: "ADR 0008: Native test ownership audit"
description: "Project discovered native test ownership from canonical proof and inventory facts."
sidebar_position: 9
---

# ADR 0008: Native test ownership audit

**Status:** Accepted
**Date:** 2026-11-30
**Amends:** ADR 0005 for v0.3.1 native test reporting.
**Diagnostic severity amended by:** ADR 0009 for v0.3.2; inventory completeness by ADR 0006 for v0.3.3.
**Applicability assessment amended by:** ADR 0011 for v0.3.4.

## Context

Exact Proof ownership detects competing owners on one obligation, but removing
an authored verification relation can leave a discovered test unconnected to
the specification. A reverse report can make that test visible for review
without requiring each discovered test to create a Requirement or Proof.
Inventory can also be partial, conditional, inactive, or ambiguous, so a
report must distinguish exact facts from an incomplete search.

## Decision

1. **ProofAssessment** derives one ownership status for each exact identity
   with **ArtifactExposure::Test**: **owned**, **unclaimed**, **unknown**, or
   **inactive**. The owner relationship comes from the same assessment that
   validates current Proofs. Identity aliases do not multiply inventory
   entries. Source paths and spans remain attached to each reported identity.
2. An exact active native test with a current eligible Proof owner is
   **owned**; an exact active native test without one is **unclaimed**.
   Conditional reachability, missing native identity, and conflicting
   inventory records are **unknown**. Known inactive identities are
   **inactive**. Checker artifacts remain outside the native test inventory.
3. The canonical **report graph** projection publishes these derived facts.
   Its existing inventory completeness, partial scopes, and error fields
   remain authoritative about discovery coverage. A partial report describes
   the identities found; it does not claim that undiscovered tests are absent.
   `MITASE-INVENTORY-002` separately reports every non-complete configured
   runner scope, as Warning in Standard and Error in Strict by default.
4. **MITASE-TEST-001** is an informational advisory for exact active
   unclaimed tests. Configuration may keep it informational or raise it to
   warning, but may not turn it into an error. Standard and strict derive
   identical test ownership facts. Unclaimed tests do not become validation
   failures or authored obligations merely because they were discovered.
5. The report describes static identities and relationships only. Mitase does
   not execute tests, inspect assertion meaning, record outcomes, require
   commands, or generate specification entries.

## Consequences

Repository tooling can use the graph projection to review discovered tests
that no current Proof claims. The result is an inventory audit rather than a
reverse authoring ledger. External dynamic-test evidence retains its exact
scope and completeness limits, and execution remains outside Mitase.
