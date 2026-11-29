---
title: "REQ-CHANGE-VALIDATION-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CHANGE-VALIDATION-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-CHANGE-VALIDATION-001#criterion.default
- REQ-CHANGE-VALIDATION-001#binding.proof-default-default

## Criteria

- **id**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **kind**: security
  - **statement**: Changed semantic artifacts are rejected when ownership, lifecycle, or semantic impact is incomplete.
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **verification_targets**:
    - REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - POL-EVIDENCE-001#rule.derived-state
    - POL-RELATION-001#rule.typed-proof-path
- **relation**: verifies
  - **source**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#criterion.default/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: catalog-verification-targets
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: verification-targets
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1

## Bindings

- **id**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::validate_reports_deleted_criterion_without_artifact_update
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::test::tests::validate_reports_deleted_criterion_without_artifact_update@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
      - **id**: default
