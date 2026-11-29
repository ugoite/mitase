---
title: "POL-EVIDENCE-001"
description: "Implemented and verified status must remain explainable from the repository evidence that the configured specification targets resolve to."
---

# POL-EVIDENCE-001

> Policy · `docs/mitase/specification.yaml`

Implemented and verified status must remain explainable from the repository evidence that the configured specification targets resolve to.

## Anchors

- POL-EVIDENCE-001#rule.default
- POL-EVIDENCE-001#binding.enforces-default

## Authored Relations

- **relation**: enforces
  - **source**: POL-EVIDENCE-001#binding.enforces-default/target.target-1
  - **targets**:
    - POL-EVIDENCE-001#rule.default
- **relation**: governed-by
  - **source**: POL-EVIDENCE-001#rule.default
  - **targets**:
    - PHIL-005#principle.default
    - PHIL-006#principle.default

## Bindings

- **facet**: (empty)
  - **id**: POL-EVIDENCE-001#binding.enforces-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: enforcement
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-EVIDENCE-001#rule.default
      - **current**: True
      - **id**: POL-EVIDENCE-001#binding.enforces-default/target.target-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate
