---
title: "FEAT-INDEX-001"
description: "Index specifications, targets, claims, and contracts into one graph."
---

# FEAT-INDEX-001

> Feature · `docs/mitase/specification.yaml`

Index specifications, targets, claims, and contracts into one graph.

## Anchors

- FEAT-INDEX-001#binding.facet-index

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-INDEX-001#binding.facet-index/target.spec-index
  - **targets**:
    - REQ-GRAPH-INDEX-001#criterion.default

## Bindings

- **facet**: index
  - **id**: FEAT-INDEX-001#binding.facet-index
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::SpecIndex
      - **claims**:
        - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-INDEX-001#binding.facet-index/target.spec-index
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SpecIndex

## Status

- implemented
