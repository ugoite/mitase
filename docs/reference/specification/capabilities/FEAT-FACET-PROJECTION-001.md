---
title: "FEAT-FACET-PROJECTION-001"
description: "Project exact implementation claims by opaque Binding facet without creating a second specification model."
---

# FEAT-FACET-PROJECTION-001

> Feature · `docs/mitase/specification.yaml`

Project exact implementation claims by opaque Binding facet without creating a second specification model.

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

- **facet**: query
  - **id**: FEAT-FACET-PROJECTION-001#binding.facet-query
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:src/facet_projection.rs::facet_projection::build_facet_projection
      - **claims**:
        - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection
          - **kind**: satisfies
        - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
          - **kind**: satisfies
        - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
          - **kind**: satisfies
        - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
      - **lifecycle**: present
      - **path**: src/facet_projection.rs
      - **selector**:
        - **kind**: symbol
        - **name**: build_facet_projection

## Status

- implemented
