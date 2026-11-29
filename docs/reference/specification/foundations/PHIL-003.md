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

## Bindings

- **facet**: (empty)
  - **id**: PHIL-003#binding.documents-durable-rules
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: documentation
  - **targets**:
    - **adapter**: markdown
      - **artifact**: markdown:docs/understand/model/architecture.md::heading::Semantic graph
      - **claims**:
        - **anchor**: PHIL-003#principle.durable-rules
          - **kind**: documents
      - **current**: True
      - **id**: PHIL-003#binding.documents-durable-rules/target.target-1
      - **lifecycle**: present
      - **path**: docs/understand/model/architecture.md
      - **selector**:
        - **kind**: heading
        - **value**: Semantic graph
- **facet**: (empty)
  - **id**: PHIL-003#binding.documents-reusable-validation
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: documentation
  - **targets**:
    - **adapter**: markdown
      - **artifact**: markdown:docs/understand/model/architecture.md::heading::Semantic graph
      - **claims**:
        - **anchor**: PHIL-003#principle.reusable-validation
          - **kind**: documents
      - **current**: True
      - **id**: PHIL-003#binding.documents-reusable-validation/target.target-1
      - **lifecycle**: present
      - **path**: docs/understand/model/architecture.md
      - **selector**:
        - **kind**: heading
        - **value**: Semantic graph

## Derived Relations

- **relation**: reverse-governed-by
  - **source**: PHIL-003#principle.durable-rules
  - **targets**:
    - POL-013#rule.default
    - POL-GRAPH-001#rule.default
    - POL-RELATION-001#rule.default
- **relation**: reverse-governed-by
  - **source**: PHIL-003#principle.reusable-validation
  - **targets**:
    - POL-009#rule.default
