---
title: "POL-GRAPH-001"
description: "The specification has one canonical semantic graph; reverse relations are indexed from authored-forward relationships rather than stored as competing authority."
---

# POL-GRAPH-001

> Policy · `docs/mitase/specification.yaml`

The specification has one canonical semantic graph; reverse relations are indexed from authored-forward relationships rather than stored as competing authority.

## Anchors

- POL-GRAPH-001#rule.canonical-graph
- POL-GRAPH-001#binding.enforces-canonical-graph

## Authored Relations

- **relation**: enforces
  - **source**: POL-GRAPH-001#binding.enforces-canonical-graph/target.target-1
  - **targets**:
    - POL-GRAPH-001#rule.canonical-graph
- **relation**: governed-by
  - **source**: POL-GRAPH-001#rule.canonical-graph
  - **targets**:
    - PHIL-003#principle.durable-rules

## Bindings

- **id**: POL-GRAPH-001#binding.enforces-canonical-graph
  - **role**: enforcement
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: POL-GRAPH-001#binding.enforces-canonical-graph/target.target-1
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SpecIndex
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::SpecIndex
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-GRAPH-001#rule.canonical-graph
