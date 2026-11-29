---
title: "REQ-RESOLUTION-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-RESOLUTION-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-RESOLUTION-001#criterion.exact-identity
- REQ-RESOLUTION-001#criterion.ownership-resolution
- REQ-RESOLUTION-001#binding.proof-exact-identity-default
- REQ-RESOLUTION-001#binding.proof-ownership-resolution-default

## Criteria

- **id**: REQ-RESOLUTION-001#criterion.exact-identity
  - **kind**: behavior
  - **statement**: An exact selector resolves one artifact identity and rejects ambiguous headings, markers, or symbols.
  - **implementation_targets**:
    - FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
  - **verification_targets**:
    - REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
  - **verification**: declared
- **id**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **kind**: behavior
  - **statement**: Current ownership excludes planned Features and resolves each active governed artifact to one exact owner.
  - **implementation_targets**:
    - FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
  - **verification_targets**:
    - REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-RESOLUTION-001#criterion.exact-identity
  - **targets**:
    - POL-RESOLUTION-001#rule.exact-resolution
- **relation**: governed-by
  - **source**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.derived-state
- **relation**: verifies
  - **source**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
  - **targets**:
    - REQ-RESOLUTION-001#criterion.exact-identity/proof.default
- **relation**: verifies
  - **source**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
  - **targets**:
    - REQ-RESOLUTION-001#criterion.ownership-resolution/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-RESOLUTION-001#criterion.exact-identity
  - **targets**:
    - FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
- **relation**: catalog-implementation-targets
  - **source**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **targets**:
    - FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
- **relation**: catalog-verification-targets
  - **source**: REQ-RESOLUTION-001#criterion.exact-identity
  - **targets**:
    - REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **targets**:
    - REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-RESOLUTION-001#criterion.exact-identity
  - **targets**:
    - FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
- **relation**: implementation-targets
  - **source**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **targets**:
    - FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
- **relation**: verification-targets
  - **source**: REQ-RESOLUTION-001#criterion.exact-identity
  - **targets**:
    - REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **targets**:
    - REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1

## Bindings

- **id**: REQ-RESOLUTION-001#binding.proof-exact-identity-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::heading_selectors_reject_ambiguity
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::test::tests::heading_selectors_reject_ambiguity@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
            - **id**: default
- **id**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::planned_features_do_not_own_active_artifacts
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::test::tests::planned_features_do_not_own_active_artifacts@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
            - **id**: default

## Verification Claims

- **verification**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
      - **id**: default
- **verification**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
      - **id**: default
