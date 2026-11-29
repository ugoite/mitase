---
title: "POL-RESOLUTION-001"
description: "Criteria, implementation relationships, and verification claims remain declarations until their typed targets resolve in the current repository."
---

# POL-RESOLUTION-001

> Policy · `docs/mitase/specification.yaml`

Criteria, implementation relationships, and verification claims remain declarations until their typed targets resolve in the current repository.

## Anchors

- POL-RESOLUTION-001#rule.default
- POL-RESOLUTION-001#binding.enforces-default

## Authored Relations

- **relation**: enforces
  - **source**: POL-RESOLUTION-001#binding.enforces-default/target.target-1
  - **targets**:
    - POL-RESOLUTION-001#rule.default
- **relation**: governed-by
  - **source**: POL-RESOLUTION-001#rule.default
  - **targets**:
    - PHIL-005#principle.default
    - PHIL-006#principle.default

## Bindings

- **facet**: (empty)
  - **id**: POL-RESOLUTION-001#binding.enforces-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: enforcement
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::resolve_target_against_inventory
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-RESOLUTION-001#rule.default
      - **current**: True
      - **id**: POL-RESOLUTION-001#binding.enforces-default/target.target-1
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: resolve_target_against_inventory
