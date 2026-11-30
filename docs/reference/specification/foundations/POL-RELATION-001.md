---
title: "POL-RELATION-001"
description: "Every current Criterion creates a proof obligation whose implementation, structural boundary, and owner resolve from exact repository relations."
---

# POL-RELATION-001

> Policy · `docs/mitase/specification.yaml`

Every current Criterion creates a proof obligation whose implementation, structural boundary, and owner resolve from exact repository relations.

## Anchors

- POL-RELATION-001#rule.default
- POL-RELATION-001#binding.enforces-default

## Authored Relations

- **relation**: enforces
  - **source**: POL-RELATION-001#binding.enforces-default/target.target-1
  - **targets**:
    - POL-RELATION-001#rule.default
- **relation**: governed-by
  - **source**: POL-RELATION-001#rule.default
  - **targets**:
    - PHIL-003#principle.durable-rules
    - PHIL-005#principle.default

## Bindings

- **facet**: (empty)
  - **id**: POL-RELATION-001#binding.enforces-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: enforcement
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate_document_shapes
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-RELATION-001#rule.default
      - **current**: True
      - **id**: POL-RELATION-001#binding.enforces-default/target.target-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate_document_shapes
