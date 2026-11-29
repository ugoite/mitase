---
title: "POL-EVIDENCE-001"
description: "Implemented and verified status must remain explainable from the repository evidence that the configured specification targets resolve to."
---

# POL-EVIDENCE-001

> Policy · `docs/mitase/specification.yaml`

Implemented and verified status must remain explainable from the repository evidence that the configured specification targets resolve to.

## Anchors

- POL-EVIDENCE-001#rule.derived-state
- POL-EVIDENCE-001#binding.enforces-derived-state

## Authored Relations

- **relation**: enforces
  - **source**: POL-EVIDENCE-001#binding.enforces-derived-state/target.target-1
  - **targets**:
    - POL-EVIDENCE-001#rule.derived-state
- **relation**: governed-by
  - **source**: POL-EVIDENCE-001#rule.derived-state
  - **targets**:
    - PHIL-005#principle.authority-without-workflow-ownership
    - PHIL-006#principle.resolved-evidence

## Bindings

- **id**: POL-EVIDENCE-001#binding.enforces-derived-state
  - **role**: enforcement
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: POL-EVIDENCE-001#binding.enforces-derived-state/target.target-1
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate_workspace
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate_workspace
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-EVIDENCE-001#rule.derived-state
