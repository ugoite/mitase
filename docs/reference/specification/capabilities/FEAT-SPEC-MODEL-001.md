---
title: "FEAT-SPEC-MODEL-001"
description: "Provide the typed semantic specification model, including explicit present and absent target lifecycle declarations."
---

# FEAT-SPEC-MODEL-001

> Feature · `docs/mitase/specification.yaml`

Provide the typed semantic specification model, including explicit present and absent target lifecycle declarations.

## Status

- implemented

## Anchors

- FEAT-SPEC-MODEL-001#binding.facet-model

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
  - **targets**:
    - REQ-SPEC-MODEL-001#criterion.digest-format
- **relation**: satisfies
  - **source**: FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
  - **targets**:
    - REQ-SPEC-MODEL-001#criterion.spec-model
- **relation**: satisfies
  - **source**: FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
  - **targets**:
    - REQ-SPEC-MODEL-001#criterion.target-lifecycle

## Bindings

- **id**: FEAT-SPEC-MODEL-001#binding.facet-model
  - **role**: implementation
  - **facet**: model
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ArtifactTarget
      - **supports**:
        - (empty list)
    - **id**: scope-2
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::is_present_target_lifecycle
      - **supports**:
        - (empty list)
    - **id**: scope-3
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::tests[cfg(test)]
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: format_sha256
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::lib::format_sha256
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
    - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SemanticDocument
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::lib::SemanticDocument
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
    - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: ArtifactTargetLifecycle
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::lib::ArtifactTargetLifecycle
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
