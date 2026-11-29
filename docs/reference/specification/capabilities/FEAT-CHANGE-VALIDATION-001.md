---
title: "FEAT-CHANGE-VALIDATION-001"
description: "Validate changed artifacts against the canonical workspace and ownership."
---

# FEAT-CHANGE-VALIDATION-001

> Feature · `docs/mitase/specification.yaml`

Validate changed artifacts against the canonical workspace and ownership.

## Status

- implemented

## Anchors

- FEAT-CHANGE-VALIDATION-001#binding.facet-validation

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **targets**:
    - REQ-CHANGE-VALIDATION-001#criterion.default

## Bindings

- **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation
  - **role**: implementation
  - **facet**: validation
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-CHANGE-VALIDATION-001#criterion.default
