---
title: "POL-AUTHORITY-001"
description: "Mitase may report whether repository-owned declarations and evidence agree, but it does not become the authority for repository work."
---

# POL-AUTHORITY-001

> Policy · `docs/mitase/specification.yaml`

Mitase may report whether repository-owned declarations and evidence agree, but it does not become the authority for repository work.

## Anchors

- POL-AUTHORITY-001#rule.bootstrap-metadata
- POL-AUTHORITY-001#rule.repository-meaning
- POL-AUTHORITY-001#binding.enforces-bootstrap-metadata
- POL-AUTHORITY-001#binding.enforces-repository-meaning

## Authored Relations

- **relation**: enforces
  - **source**: POL-AUTHORITY-001#binding.enforces-bootstrap-metadata/target.target-1
  - **targets**:
    - POL-AUTHORITY-001#rule.bootstrap-metadata
- **relation**: enforces
  - **source**: POL-AUTHORITY-001#binding.enforces-repository-meaning/target.target-1
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: POL-AUTHORITY-001#rule.bootstrap-metadata
  - **targets**:
    - PHIL-005#principle.authority-without-workflow-ownership
- **relation**: governed-by
  - **source**: POL-AUTHORITY-001#rule.repository-meaning
  - **targets**:
    - PHIL-005#principle.authority-without-workflow-ownership

## Bindings

- **id**: POL-AUTHORITY-001#binding.enforces-bootstrap-metadata
  - **role**: enforcement
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: POL-AUTHORITY-001#binding.enforces-bootstrap-metadata/target.target-1
      - **adapter**: rust
      - **path**: src/init.rs
      - **selector**:
        - **kind**: symbol
        - **name**: plan_init
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/init.rs::init::plan_init
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-AUTHORITY-001#rule.bootstrap-metadata
- **id**: POL-AUTHORITY-001#binding.enforces-repository-meaning
  - **role**: enforcement
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: POL-AUTHORITY-001#binding.enforces-repository-meaning/target.target-1
      - **adapter**: rust
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-AUTHORITY-001#rule.repository-meaning
