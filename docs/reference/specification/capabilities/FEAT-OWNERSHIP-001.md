---
title: "FEAT-OWNERSHIP-001"
description: "Resolve ownership scopes and target claims without path-only inference."
---

# FEAT-OWNERSHIP-001

> Feature · `docs/mitase/specification.yaml`

Resolve ownership scopes and target claims without path-only inference.

## Anchors

- FEAT-OWNERSHIP-001#binding.facet-ownership

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
  - **targets**:
    - REQ-RESOLUTION-001#criterion.ownership-resolution

## Bindings

- **facet**: ownership
  - **id**: FEAT-OWNERSHIP-001#binding.facet-ownership
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::OwnershipRef
      - **claims**:
        - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: OwnershipRef

## Status

- implemented
