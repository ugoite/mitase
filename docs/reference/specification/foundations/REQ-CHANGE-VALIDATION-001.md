---
title: "REQ-CHANGE-VALIDATION-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CHANGE-VALIDATION-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-CHANGE-VALIDATION-001#criterion.default
- REQ-CHANGE-VALIDATION-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - POL-EVIDENCE-001#rule.default
    - POL-RELATION-001#rule.default
- **relation**: verifies
  - **source**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
            - **id**: default
      - **id**: REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::validate_reports_deleted_criterion_without_artifact_update

## Criteria

- **id**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **kind**: security
  - **statement**: Changed semantic artifacts are rejected when ownership, lifecycle, or semantic impact is incomplete.
  - **verification_targets**:
    - REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: catalog-verification-targets
  - **source**: REQ-CHANGE-VALIDATION-001#criterion.default
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#binding.proof-default-default/target.owner-1

## Status

- implemented
