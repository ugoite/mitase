---
title: "REQ-READINESS-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-READINESS-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-READINESS-001#criterion.default
- REQ-READINESS-001#binding.proof-default-default

## Criteria

- **id**: REQ-READINESS-001#criterion.default
  - **kind**: quality
  - **statement**: Readiness advances monotonically through traceable, seedable, and verifiable evidence.
  - **implementation_targets**:
    - FEAT-READINESS-001#binding.facet-readiness/target.readiness-evaluate
  - **verification_targets**:
    - REQ-READINESS-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-READINESS-001#criterion.default
  - **targets**:
    - POL-EVIDENCE-001#rule.derived-state
- **relation**: verifies
  - **source**: REQ-READINESS-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-READINESS-001#criterion.default/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-READINESS-001#criterion.default
  - **targets**:
    - FEAT-READINESS-001#binding.facet-readiness/target.readiness-evaluate
- **relation**: catalog-verification-targets
  - **source**: REQ-READINESS-001#criterion.default
  - **targets**:
    - REQ-READINESS-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-READINESS-001#criterion.default
  - **targets**:
    - FEAT-READINESS-001#binding.facet-readiness/target.readiness-evaluate
- **relation**: verification-targets
  - **source**: REQ-READINESS-001#criterion.default
  - **targets**:
    - REQ-READINESS-001#binding.proof-default-default/target.owner-1

## Bindings

- **id**: REQ-READINESS-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-READINESS-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/readiness.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::readiness_levels_add_axes_monotonically
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-validation/src/readiness.rs::test::tests::readiness_levels_add_axes_monotonically@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-READINESS-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-READINESS-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-READINESS-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-READINESS-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-READINESS-001#criterion.default
      - **id**: default
