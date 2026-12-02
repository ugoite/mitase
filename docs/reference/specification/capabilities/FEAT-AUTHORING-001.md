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
- **relation**: satisfies
  - **source**: FEAT-AUTHORING-001#binding.facet-authoring/target.exact-reference
  - **targets**:
    - REQ-INVENTORY-001#criterion.line-qualifier-syntax

## Bindings

- **facet**: authoring
  - **id**: FEAT-AUTHORING-001#binding.facet-authoring
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-AUTHORING-001#criterion.default
          - **kind**: satisfies
      - **id**: FEAT-AUTHORING-001#binding.facet-authoring/target.authoring-normalize
      - **lifecycle**: present
      - **path**: crates/mitase-authoring/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: AuthoringDocument
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-INVENTORY-001#criterion.line-qualifier-syntax
          - **kind**: satisfies
      - **id**: FEAT-AUTHORING-001#binding.facet-authoring/target.exact-reference
      - **lifecycle**: present
      - **path**: crates/mitase-authoring/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: parse_artifact_ref

## Status

- implemented
