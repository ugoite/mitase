---
title: "POL-RESOLUTION-001"
description: "Criteria, implementation relationships, and verification claims remain declarations until their typed targets resolve in the current repository."
---

# POL-RESOLUTION-001

> Policy · `docs/mitase/specification.yaml`

Criteria, implementation relationships, and verification claims remain declarations until their typed targets resolve in the current repository.

## Anchors

- POL-RESOLUTION-001#rule.exact-resolution
- POL-RESOLUTION-001#binding.enforces-exact-resolution

## Authored Relations

- **relation**: enforces
  - **source**: POL-RESOLUTION-001#binding.enforces-exact-resolution/target.target-1
  - **targets**:
    - POL-RESOLUTION-001#rule.exact-resolution
- **relation**: governed-by
  - **source**: POL-RESOLUTION-001#rule.exact-resolution
  - **targets**:
    - PHIL-005#principle.authority-without-workflow-ownership
    - PHIL-006#principle.resolved-evidence

## Bindings

- **id**: POL-RESOLUTION-001#binding.enforces-exact-resolution
  - **role**: enforcement
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: POL-RESOLUTION-001#binding.enforces-exact-resolution/target.target-1
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: resolve_target
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::resolve_target
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-RESOLUTION-001#rule.exact-resolution
