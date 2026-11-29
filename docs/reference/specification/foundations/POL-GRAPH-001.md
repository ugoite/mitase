---
title: "POL-GRAPH-001"
description: "The specification has one canonical semantic graph; reverse relations are indexed from authored-forward relationships rather than stored as competing authority."
---

# POL-GRAPH-001

> Policy · `docs/mitase/specification.yaml`

The specification has one canonical semantic graph; reverse relations are indexed from authored-forward relationships rather than stored as competing authority.

## Anchors

- POL-GRAPH-001#rule.default
- POL-GRAPH-001#binding.enforces-default

## Authored Relations

- **relation**: enforces
  - **source**: POL-GRAPH-001#binding.enforces-default/target.target-1
  - **targets**:
    - POL-GRAPH-001#rule.default
- **relation**: governed-by
  - **source**: POL-GRAPH-001#rule.default
  - **targets**:
    - PHIL-003#principle.durable-rules

## Bindings

- **facet**: (empty)
  - **id**: POL-GRAPH-001#binding.enforces-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: enforcement
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::SpecIndex
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-GRAPH-001#rule.default
      - **current**: True
      - **id**: POL-GRAPH-001#binding.enforces-default/target.target-1
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SpecIndex
