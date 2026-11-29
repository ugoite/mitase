---
title: "PHIL-006"
description: "Treat declared relationships as authoritative only when their exact repository evidence resolves."
---

# PHIL-006

> Philosophy · `docs/mitase/specification.yaml`

Treat declared relationships as authoritative only when their exact repository evidence resolves.

## Anchors

- PHIL-006#principle.resolved-evidence
- PHIL-006#binding.documents-resolved-evidence

## Authored Relations

- **relation**: documents
  - **source**: PHIL-006#binding.documents-resolved-evidence/target.target-1
  - **targets**:
    - PHIL-006#principle.resolved-evidence

## Derived Relations

- **relation**: reverse-governed-by
  - **source**: PHIL-006#principle.resolved-evidence
  - **targets**:
    - POL-EVIDENCE-001#rule.derived-state
    - POL-RESOLUTION-001#rule.exact-resolution

## Bindings

- **id**: PHIL-006#binding.documents-resolved-evidence
  - **role**: documentation
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: PHIL-006#binding.documents-resolved-evidence/target.target-1
      - **adapter**: markdown
      - **path**: docs/understand/model/architecture.md
      - **selector**:
        - **kind**: heading
        - **value**: Exact artifacts and proof ownership
      - **lifecycle**: present
      - **current**: True
      - **artifact**: markdown:docs/understand/model/architecture.md::heading::Exact artifacts and proof ownership
      - **claims**:
        - **kind**: documents
          - **anchor**: PHIL-006#principle.resolved-evidence
