---
title: "FEAT-PROJECT-CONFIG-001"
description: "Load and validate mitase/config/v2 project configuration."
---

# FEAT-PROJECT-CONFIG-001

> Feature · `docs/mitase/specification.yaml`

Load and validate mitase/config/v2 project configuration.

## Anchors

- FEAT-PROJECT-CONFIG-001#binding.facet-configuration

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
  - **targets**:
    - REQ-PROJECT-CONFIG-001#criterion.default

## Bindings

- **facet**: configuration
  - **id**: FEAT-PROJECT-CONFIG-001#binding.facet-configuration
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ChangeBaseline
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-2
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ChangedConfig
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-3
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ReadinessLimits
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-4
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: tests[cfg(test)]
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-project-model/src/lib.rs::lib::ProjectConfig
      - **claims**:
        - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
      - **lifecycle**: present
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: ProjectConfig

## Status

- implemented
