---
title: "FEAT-AUTHORING-001"
description: "Parse sparse authoring and derive the semantic graph without admitting empty normative statements."
---

# FEAT-AUTHORING-001

> Feature · `docs/mitase/specification.yaml`

Parse sparse authoring and derive the semantic graph without admitting empty normative statements.

## Anchors

- FEAT-AUTHORING-001#binding.facet-authoring

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-AUTHORING-001#binding.facet-authoring/target.authoring-normalize
  - **targets**:
    - REQ-AUTHORING-001#criterion.default

## Bindings

- **facet**: authoring
  - **id**: FEAT-AUTHORING-001#binding.facet-authoring
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-authoring/src/lib.rs::lib::AuthoringDocument
      - **claims**:
        - **criterion**: REQ-AUTHORING-001#criterion.default
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-AUTHORING-001#binding.facet-authoring/target.authoring-normalize
      - **lifecycle**: present
      - **path**: crates/mitase-authoring/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: AuthoringDocument

## Status

- implemented
