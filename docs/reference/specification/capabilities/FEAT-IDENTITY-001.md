---
title: "FEAT-IDENTITY-001"
description: "Resolve one exact editable or observable artifact target per identity."
---

# FEAT-IDENTITY-001

> Feature · `docs/mitase/specification.yaml`

Resolve one exact editable or observable artifact target per identity.

## Anchors

- FEAT-IDENTITY-001#binding.facet-identity

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-IDENTITY-001#binding.facet-identity/target.profile-projection
  - **targets**:
    - REQ-INVENTORY-001#criterion.profile-projection
- **relation**: satisfies
  - **source**: FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
  - **targets**:
    - REQ-INVENTORY-001#criterion.line-qualifier-resolution
- **relation**: satisfies
  - **source**: FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
  - **targets**:
    - REQ-RESOLUTION-001#criterion.exact-identity

## Bindings

- **facet**: identity
  - **id**: FEAT-IDENTITY-001#binding.facet-identity
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::SpecWorkspace
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-2
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::WorkspaceMatcher
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-3
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::collect_yaml
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-4
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::find_root
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-5
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::impl(WorkspaceMatcher)::build
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-6
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::is_obsolete_pre_release_config
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-7
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::is_obsolete_pre_release_spec
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-8
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::resolve_target_from_content
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-9
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::resolve_artifact_unit
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-10
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::tests::target
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-11
      - **path**: crates/mitase-workspace/src/lib.rs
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
        - **criterion**: REQ-INVENTORY-001#criterion.profile-projection
          - **kind**: satisfies
      - **id**: FEAT-IDENTITY-001#binding.facet-identity/target.profile-projection
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: SpecWorkspace
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-INVENTORY-001#criterion.line-qualifier-resolution
          - **kind**: satisfies
        - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
          - **kind**: satisfies
      - **id**: FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: resolve_target_against_inventory

## Status

- implemented
