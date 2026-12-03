---
title: "ADR 0011: Native test applicability completeness"
description: "Keep native test applicability distinct from runner collection completeness and Proof ownership."
sidebar_position: 12
---

# ADR 0011: Native test applicability completeness

**Status:** Accepted
**Date:** 2026-12-03
**Amends:** ADR 0008 for v0.3.4 native test inventory assessment.

## Context

An external runner collection can be complete as to the scope it enumerated while an individual discovered test still has unknown applicability. Conversely, a test can be known active in a partial collection, where the collection itself is incomplete. Treating both facts as one reachability state let an unknown native test avoid the reverse ownership audit and could report a complete profile when the inventory was not actionable.

## Decision

1. Keep runner collection completeness, exact native-test applicability, and Proof ownership as separate facts. A runner-reported applicability is preserved through canonical inventory resolution; an active record from a partial collection remains active for applicability but cannot establish an eligible owner.
2. The shared `ProofAssessment` reports each exact native test's `applicability` as `active`, `inactive`, or `unknown`, alongside its ownership status. It does not infer applicability from test names or test source.
3. A profile assessment is partial if any required collection scope is incomplete, bounded ownership expansion is incomplete, or the applicability of a discovered exact native test is unknown. Unknown applicability does not count as evidence of absence or as a valid Proof owner.
4. `MITASE-TEST-002` reports unresolved applicability for exact native tests without a declared Proof link. It is a warning in Standard and an error in Strict by default. If an exact Proof link already exists but is invalid or conditional, the existing target/Proof diagnostic remains the actionable error; `MITASE-TEST-002` does not duplicate it.
5. Native-runner collection remains outside Mitase. Mitase consumes the runner's exact collection evidence and reports its limits; it neither runs tests nor interprets their assertions.

## Consequences

A complete runner listing is insufficient to make a profile complete when a native test's active/inactive state is unknown. A known-active test in a partial collection is covered by the collection-completeness diagnostic instead of a second applicability finding. Consumers can inspect the graph's ownership and applicability axes independently. No authoring field or per-test Requirement is added.
