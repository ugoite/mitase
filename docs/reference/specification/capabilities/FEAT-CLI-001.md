---
title: "FEAT-CLI-001"
description: "Expose workspace validation and deterministic read-only specification discovery."
---

# FEAT-CLI-001

> Feature · `docs/mitase/specification.yaml`

Expose workspace validation and deterministic read-only specification discovery.

## Anchors

- FEAT-CLI-001#binding.facet-cli

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.cli-run
  - **targets**:
    - REQ-CLI-001#criterion.default

## Bindings

- **facet**: cli
  - **id**: FEAT-CLI-001#binding.facet-cli
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::Cli
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-2
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ValidationInputs
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-3
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::run_validate
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-4
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::parse_cli_baseline
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-5
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::validation_inputs_for_cli
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:src/lib.rs::lib::run
      - **claims**:
        - **criterion**: REQ-CLI-001#criterion.default
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-CLI-001#binding.facet-cli/target.cli-run
      - **lifecycle**: present
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run

## Status

- implemented
