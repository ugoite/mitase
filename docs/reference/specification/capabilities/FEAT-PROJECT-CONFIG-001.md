---
title: "FEAT-PROJECT-CONFIG-001"
description: "Load and validate mitase/config/v2 project configuration."
---

# FEAT-PROJECT-CONFIG-001

> Feature · `docs/mitase/specification.yaml`

Load and validate mitase/config/v2 project configuration.

## Status

- implemented

## Anchors

- FEAT-PROJECT-CONFIG-001#binding.facet-configuration

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
  - **targets**:
    - REQ-PROJECT-CONFIG-001#criterion.default

## Bindings

- **id**: FEAT-PROJECT-CONFIG-001#binding.facet-configuration
  - **role**: implementation
  - **facet**: configuration
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: rust
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ChangeBaseline
      - **supports**:
        - (empty list)
    - **id**: scope-2
      - **adapter**: rust
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ChangedConfig
      - **supports**:
        - (empty list)
    - **id**: scope-3
      - **adapter**: rust
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ReadinessLimits
      - **supports**:
        - (empty list)
    - **id**: scope-4
      - **adapter**: rust
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: tests[cfg(test)]
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
      - **adapter**: rust
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: ProjectConfig
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-project-model/src/lib.rs::lib::ProjectConfig
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
