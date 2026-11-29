---
title: "PHIL-006"
description: "Treat declared relationships as authoritative only when their exact repository evidence resolves."
---

# PHIL-006

> Philosophy · `docs/mitase/specification.yaml`

Treat declared relationships as authoritative only when their exact repository evidence resolves.

## Anchors

- PHIL-006#principle.default
- PHIL-006#binding.documents-default

## Authored Relations

- **relation**: documents
  - **source**: PHIL-006#binding.documents-default/target.target-1
  - **targets**:
    - PHIL-006#principle.default

## Bindings

- **facet**: (empty)
  - **id**: PHIL-006#binding.documents-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: documentation
  - **targets**:
    - **adapter**: markdown
      - **artifact**: markdown:docs/understand/model/architecture.md::heading::Exact artifacts and proof ownership
      - **claims**:
        - **anchor**: PHIL-006#principle.default
          - **kind**: documents
      - **current**: True
      - **id**: PHIL-006#binding.documents-default/target.target-1
      - **lifecycle**: present
      - **path**: docs/understand/model/architecture.md
      - **selector**:
        - **kind**: heading
        - **value**: Exact artifacts and proof ownership

## Derived Relations

- **relation**: reverse-governed-by
  - **source**: PHIL-006#principle.default
  - **targets**:
    - POL-EVIDENCE-001#rule.default
    - POL-RESOLUTION-001#rule.default
