---
title: "REQ-RESOLUTION-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-RESOLUTION-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-RESOLUTION-001#criterion.exact-identity
- REQ-RESOLUTION-001#criterion.ownership-resolution
- REQ-RESOLUTION-001#binding.proof-exact-identity-default
- REQ-RESOLUTION-001#binding.proof-ownership-resolution-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-RESOLUTION-001#criterion.exact-identity
  - **targets**:
    - POL-RESOLUTION-001#rule.default
- **relation**: governed-by
  - **source**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.default
- **relation**: verifies
  - **source**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
  - **targets**:
    - REQ-RESOLUTION-001#criterion.exact-identity/proof.default
- **relation**: verifies
  - **source**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
  - **targets**:
    - REQ-RESOLUTION-001#criterion.ownership-resolution/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-RESOLUTION-001#binding.proof-exact-identity-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::test::tests::inventory_headings_are_exact_and_duplicate_titles_are_ambiguous@0::harness::crates/mitase-workspace/Cargo.toml::mitase_workspace
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
            - **id**: default
      - **current**: True
      - **id**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::inventory_headings_are_exact_and_duplicate_titles_are_ambiguous
- **facet**: (empty)
  - **id**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::test::tests::planned_features_do_not_own_active_artifacts@0::harness::crates/mitase-workspace/Cargo.toml::mitase_workspace
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
            - **id**: default
      - **current**: True
      - **id**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::planned_features_do_not_own_active_artifacts

## Criteria

- **id**: REQ-RESOLUTION-001#criterion.exact-identity
  - **implementation_targets**:
    - FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
  - **kind**: behavior
  - **statement**: An exact heading selector resolves one inventory identity and reports ambiguity when titles collide.
  - **verification**: declared
  - **verification_targets**:
    - REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
- **id**: REQ-RESOLUTION-001#criterion.ownership-resolution
  - **implementation_targets**:
    - FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
  - **kind**: behavior
  - **statement**: Current ownership excludes planned Features and resolves each active governed artifact to one exact owner.
  - **verification**: declared
  - **verification_targets**:
    - REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1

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

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
      - **id**: default
    - **status**: valid
    - **verification**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
    - **id**: default
  - **verification**: REQ-RESOLUTION-001#binding.proof-exact-identity-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
      - **id**: default
    - **status**: valid
    - **verification**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
    - **id**: default
  - **verification**: REQ-RESOLUTION-001#binding.proof-ownership-resolution-default/target.owner-1
