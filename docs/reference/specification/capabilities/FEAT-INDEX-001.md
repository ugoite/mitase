---
title: "FEAT-INDEX-001"
description: "Index specifications, targets, claims, and contracts into one graph."
---

# FEAT-INDEX-001

> Feature · `docs/mitase/specification.yaml`

Index specifications, targets, claims, and contracts into one graph.

## Status

- implemented

## Anchors

- FEAT-INDEX-001#binding.facet-index

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-INDEX-001#binding.facet-index/target.spec-index
  - **targets**:
    - REQ-GRAPH-INDEX-001#criterion.default

## Bindings

- **id**: FEAT-INDEX-001#binding.facet-index
  - **role**: implementation
  - **facet**: index
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: FEAT-INDEX-001#binding.facet-index/target.spec-index
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SpecIndex
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::SpecIndex
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
