---
title: "FEAT-OWNERSHIP-001"
description: "Resolve ownership scopes and target claims without path-only inference."
---

# FEAT-OWNERSHIP-001

> Feature · `docs/mitase/specification.yaml`

Resolve ownership scopes and target claims without path-only inference.

## Status

- implemented

## Anchors

- FEAT-OWNERSHIP-001#binding.facet-ownership

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
  - **targets**:
    - REQ-RESOLUTION-001#criterion.ownership-resolution

## Bindings

- **id**: FEAT-OWNERSHIP-001#binding.facet-ownership
  - **role**: implementation
  - **facet**: ownership
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: FEAT-OWNERSHIP-001#binding.facet-ownership/target.ownership-ref
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: OwnershipRef
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::OwnershipRef
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-RESOLUTION-001#criterion.ownership-resolution
