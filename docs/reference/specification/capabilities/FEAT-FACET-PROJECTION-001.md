---
title: "FEAT-FACET-PROJECTION-001"
description: "Project exact implementation claims by opaque Binding facet without creating a second specification model."
---

# FEAT-FACET-PROJECTION-001

> Feature · `docs/mitase/specification.yaml`

Project exact implementation claims by opaque Binding facet without creating a second specification model.

## Status

- implemented

## Anchors

- FEAT-FACET-PROJECTION-001#binding.facet-query

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection
- **relation**: satisfies
  - **source**: FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
- **relation**: satisfies
  - **source**: FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
- **relation**: satisfies
  - **source**: FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque

## Bindings

- **id**: FEAT-FACET-PROJECTION-001#binding.facet-query
  - **role**: implementation
  - **facet**: query
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
      - **adapter**: rust
      - **path**: src/facet_projection.rs
      - **selector**:
        - **kind**: symbol
        - **name**: build_facet_projection
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/facet_projection.rs::facet_projection::build_facet_projection
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection
        - **kind**: satisfies
          - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
        - **kind**: satisfies
          - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
        - **kind**: satisfies
          - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
