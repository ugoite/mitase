---
title: "POL-RELATION-001"
description: "Every current Criterion creates a proof obligation whose implementation and owner resolve from exact repository references."
---

# POL-RELATION-001

> Policy · `docs/mitase/specification.yaml`

Every current Criterion creates a proof obligation whose implementation and owner resolve from exact repository references.

## Anchors

- POL-RELATION-001#rule.typed-proof-path
- POL-RELATION-001#binding.enforces-typed-proof-path

## Authored Relations

- **relation**: enforces
  - **source**: POL-RELATION-001#binding.enforces-typed-proof-path/target.target-1
  - **targets**:
    - POL-RELATION-001#rule.typed-proof-path
- **relation**: governed-by
  - **source**: POL-RELATION-001#rule.typed-proof-path
  - **targets**:
    - PHIL-003#principle.durable-rules
    - PHIL-005#principle.authority-without-workflow-ownership

## Bindings

- **id**: POL-RELATION-001#binding.enforces-typed-proof-path
  - **role**: enforcement
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: POL-RELATION-001#binding.enforces-typed-proof-path/target.target-1
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate_document_shapes
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate_document_shapes
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-RELATION-001#rule.typed-proof-path
