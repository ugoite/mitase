---
title: "FEAT-CHANGE-VALIDATION-001"
description: "Validate changed artifacts against the canonical workspace and ownership."
---

# FEAT-CHANGE-VALIDATION-001

> Feature · `docs/mitase/specification.yaml`

Validate changed artifacts against the canonical workspace and ownership.

## Anchors

- FEAT-CHANGE-VALIDATION-001#binding.facet-validation

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#criterion.default
- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **targets**:
    - REQ-INVENTORY-001#criterion.profile-projection
- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **targets**:
    - REQ-QUALITY-001#criterion.duplicate-obligation-identity
- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **targets**:
    - REQ-QUALITY-001#criterion.duplicate-obligation-target-control
- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.pr-regression-gate
  - **targets**:
    - REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
  - **targets**:
    - REQ-PROFILE-REPORT-001#criterion.profile-proof-state

## Bindings

- **facet**: validation
  - **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
          - **kind**: satisfies
        - **criterion**: REQ-INVENTORY-001#criterion.profile-projection
          - **kind**: satisfies
        - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
          - **kind**: satisfies
        - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
          - **kind**: satisfies
      - **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
          - **kind**: satisfies
      - **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.pr-regression-gate
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/pr_context.rs
      - **selector**:
        - **kind**: symbol
        - **name**: assess_pr_gate
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-PROFILE-REPORT-001#criterion.profile-proof-state
          - **kind**: satisfies
      - **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/pr_context.rs
      - **selector**:
        - **kind**: symbol
        - **name**: compare_profile_proofs

## Status

- implemented
