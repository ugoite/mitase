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
    - PHIL-005#principle.default
- **relation**: governed-by
  - **source**: POL-AUTHORITY-001#rule.repository-meaning
  - **targets**:
    - PHIL-005#principle.default

## Bindings

- **facet**: (empty)
  - **id**: POL-AUTHORITY-001#binding.enforces-bootstrap-metadata
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: enforcement
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:src/init.rs::init::plan_init
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-AUTHORITY-001#rule.bootstrap-metadata
      - **current**: True
      - **id**: POL-AUTHORITY-001#binding.enforces-bootstrap-metadata/target.target-1
      - **lifecycle**: present
      - **path**: src/init.rs
      - **selector**:
        - **kind**: symbol
        - **name**: plan_init
- **facet**: (empty)
  - **id**: POL-AUTHORITY-001#binding.enforces-repository-meaning
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: enforcement
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::lib::validate
      - **claims**:
        - **kind**: enforces
          - **rule**: POL-AUTHORITY-001#rule.repository-meaning
      - **current**: True
      - **id**: POL-AUTHORITY-001#binding.enforces-repository-meaning/target.target-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: validate
