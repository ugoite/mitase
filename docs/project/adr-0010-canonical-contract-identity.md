---
title: "ADR 0010: Canonical Contract identity"
description: "Use one resolved Contract boundary identity for Proof assessment and deterministic duplicate checks."
sidebar_position: 11
---

# ADR 0010: Canonical Contract identity

**Status:** Accepted
**Date:** 2026-12-02
**Amends:** ADR 0007 for v0.3.3 Contract boundary identity and Q004.

## Context

ADR 0007 correctly requires exact structural boundaries, but v0.3.2 used two
different keys. Proof assessment used a Contract anchor, while Q004 compared
Contract kind, source identity, and role-labeled participant identities. A new
Contract ID, kind label, role, alias, or repeated participant could therefore
make the same resolved artifacts appear to be distinct in one path or could
make Proof and duplicate-obligation assessment disagree.

## Decision

1. One `ContractBoundaryIdentity` is constructed from the exact resolved source
   artifact identity and the sorted set of exact resolved participant artifact
   identities. The source remains directional. Participant order is
   irrelevant, aliases deduplicate by artifact identity, and a repeated
   participant or a source self-reference does not add a boundary.
2. Contract IDs, participant roles, and kind labels are not identity. Contract
   kind currently has no structural evidence in the resolved boundary model;
   a label alone cannot create a second guarantee. An identity exists only
   when the source and every participant resolve to a current exact artifact.
   Unresolved contracts cannot justify an independent Proof or suppress Q004.
3. `ProofAssessment` builds the current guaranteed Contract boundary groups
   once for its snapshot. Proof scope resolution, duplicate Proof detection,
   and `MITASE-QUALITY-004` consume those same groups. Equivalent Contract
   anchors share one boundary; their authored anchors remain available in the
   graph projection as provenance. A larger participant set is not an
   independent Proof boundary when it only extends another set on the same
   source.
4. Q004 may suppress a deterministic duplicate only when each Criterion has
   exactly one fully resolved guaranteed Contract boundary and the two
   boundaries are independent: their exact sources differ, or they share a
   source and each has an exact participant absent from the other. A one-sided
   participant addition is an extension, not evidence of a distinct
   guarantee. Q004 still requires equal normalized normative text and
   overlapping current exact implementation identities. Similarity heuristics
   do not create errors. Standard warns and Strict errors through the common
   diagnostic severity resolver.
5. The Proof boundary projection adds canonical source/participant identity
   and equivalent Contract anchors while retaining a representative Contract
   anchor for display. The facet projection contract advances to
   `mitase/facet-projection-report/v5`. There is no v4 adapter or compatibility
   serializer.
6. No authoring field or new Contract meaning is introduced. Repository test
   execution and assertion review remain outside Mitase.

## Consequences

Changing only a Contract identifier, role, kind label, participant order, or
alias cannot split a Proof or make duplicated Criteria appear independent. A
one-sided participant extension also cannot establish independent guarantees;
same-source Contracts need unique exact participants on both sides. Different
exact sources remain independent when existing guarantee relations connect
them to the Criteria. Proof ownership, quality diagnostics, and facet
projection share one structural identity instead of maintaining separate
Contract comparators.
