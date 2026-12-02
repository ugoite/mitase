---
title: "FEAT-SPEC-MODEL-001"
description: "Provide the typed semantic specification model, including explicit present and absent target lifecycle declarations."
---

# FEAT-SPEC-MODEL-001

> Feature · `docs/mitase/specification.yaml`

Provide the typed semantic specification model, including explicit present and absent target lifecycle declarations.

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
- **relation**: satisfies
  - **source**: FEAT-SPEC-MODEL-001#binding.facet-model/target.test-qualifiers
  - **targets**:
    - REQ-INVENTORY-001#criterion.line-qualifier-syntax

## Bindings

- **facet**: model
  - **id**: FEAT-SPEC-MODEL-001#binding.facet-model
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ArtifactTarget
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-2
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::is_present_target_lifecycle
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-3
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::tests[cfg(test)]
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
          - **kind**: satisfies
      - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: format_sha256
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
          - **kind**: satisfies
      - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SemanticDocument
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
          - **kind**: satisfies
      - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: ArtifactTargetLifecycle
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-INVENTORY-001#criterion.line-qualifier-syntax
          - **kind**: satisfies
      - **id**: FEAT-SPEC-MODEL-001#binding.facet-model/target.test-qualifiers
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: TestQualifiers

## Status

- implemented
