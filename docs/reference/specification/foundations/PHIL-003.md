---
title: "PHIL-003"
description: "Encode product behavior as durable, reusable rules that can be continuously re-verified."
---

# PHIL-003

> Philosophy · `docs/mitase/specification.yaml`

Encode product behavior as durable, reusable rules that can be continuously re-verified.

## Anchors

- PHIL-003#principle.durable-rules
- PHIL-003#principle.reusable-validation
- PHIL-003#binding.documents-durable-rules
- PHIL-003#binding.documents-reusable-validation

## Authored Relations

- **relation**: documents
  - **source**: PHIL-003#binding.documents-durable-rules/target.target-1
  - **targets**:
    - PHIL-003#principle.durable-rules
- **relation**: documents
  - **source**: PHIL-003#binding.documents-reusable-validation/target.target-1
  - **targets**:
    - PHIL-003#principle.reusable-validation

## Derived Relations

- **relation**: reverse-governed-by
  - **source**: PHIL-003#principle.durable-rules
  - **targets**:
    - POL-013#rule.specification-before-implementation
    - POL-GRAPH-001#rule.canonical-graph
    - POL-RELATION-001#rule.typed-proof-path
- **relation**: reverse-governed-by
  - **source**: PHIL-003#principle.reusable-validation
  - **targets**:
    - POL-009#rule.validated-before-integration

## Bindings

- **id**: PHIL-003#binding.documents-durable-rules
  - **role**: documentation
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: PHIL-003#binding.documents-durable-rules/target.target-1
      - **adapter**: markdown
      - **path**: docs/understand/model/architecture.md
      - **selector**:
        - **kind**: heading
        - **value**: Semantic graph
      - **lifecycle**: present
      - **current**: True
      - **artifact**: markdown:docs/understand/model/architecture.md::heading::Semantic graph
      - **claims**:
        - **kind**: documents
          - **anchor**: PHIL-003#principle.durable-rules
- **id**: PHIL-003#binding.documents-reusable-validation
  - **role**: documentation
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: PHIL-003#binding.documents-reusable-validation/target.target-1
      - **adapter**: markdown
      - **path**: docs/understand/model/architecture.md
      - **selector**:
        - **kind**: heading
        - **value**: Semantic graph
      - **lifecycle**: present
      - **current**: True
      - **artifact**: markdown:docs/understand/model/architecture.md::heading::Semantic graph
      - **claims**:
        - **kind**: documents
          - **anchor**: PHIL-003#principle.reusable-validation
