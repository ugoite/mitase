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
    - REQ-QUALITY-001#criterion.duplicate-obligation-identity
- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **targets**:
    - REQ-QUALITY-001#criterion.duplicate-obligation-target-control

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
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate
      - **claims**:
        - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
          - **kind**: satisfies
        - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
          - **kind**: satisfies
        - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate

## Status

- implemented
