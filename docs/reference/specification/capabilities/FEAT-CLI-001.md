---
title: "FEAT-CLI-001"
description: "Expose workspace validation, readiness, and deterministic read-only specification discovery."
---

# FEAT-CLI-001

> Feature · `docs/mitase/specification.yaml`

Expose workspace validation, readiness, and deterministic read-only specification discovery.

## Status

- implemented

## Anchors

- FEAT-CLI-001#binding.facet-cli

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.cli-run
  - **targets**:
    - REQ-CLI-001#criterion.default

## Bindings

- **id**: FEAT-CLI-001#binding.facet-cli
  - **role**: implementation
  - **facet**: cli
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::run_readiness
      - **supports**:
        - (empty list)
    - **id**: scope-2
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::Cli
      - **supports**:
        - (empty list)
    - **id**: scope-3
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ValidationInputs
      - **supports**:
        - (empty list)
    - **id**: scope-4
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::run_validate
      - **supports**:
        - (empty list)
    - **id**: scope-5
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::parse_cli_baseline
      - **supports**:
        - (empty list)
    - **id**: scope-6
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::validation_inputs_for_cli
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-CLI-001#binding.facet-cli/target.cli-run
      - **adapter**: rust
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/lib.rs::lib::run
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-CLI-001#criterion.default
