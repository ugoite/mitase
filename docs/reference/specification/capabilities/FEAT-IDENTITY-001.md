---
title: "FEAT-IDENTITY-001"
description: "Resolve one exact editable or observable artifact target per identity."
---

# FEAT-IDENTITY-001

> Feature · `docs/mitase/specification.yaml`

Resolve one exact editable or observable artifact target per identity.

## Status

- implemented

## Anchors

- FEAT-IDENTITY-001#binding.facet-identity

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
  - **targets**:
    - REQ-RESOLUTION-001#criterion.exact-identity

## Bindings

- **id**: FEAT-IDENTITY-001#binding.facet-identity
  - **role**: implementation
  - **facet**: identity
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::SpecWorkspace
      - **supports**:
        - (empty list)
    - **id**: scope-2
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::WorkspaceMatcher
      - **supports**:
        - (empty list)
    - **id**: scope-3
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::collect_yaml
      - **supports**:
        - (empty list)
    - **id**: scope-4
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::find_root
      - **supports**:
        - (empty list)
    - **id**: scope-5
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::impl(WorkspaceMatcher)::build
      - **supports**:
        - (empty list)
    - **id**: scope-6
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::is_obsolete_pre_release_config
      - **supports**:
        - (empty list)
    - **id**: scope-7
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::is_obsolete_pre_release_spec
      - **supports**:
        - (empty list)
    - **id**: scope-8
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::resolve_target_from_content
      - **supports**:
        - (empty list)
    - **id**: scope-9
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::resolve_artifact_unit
      - **supports**:
        - (empty list)
    - **id**: scope-10
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::tests::target
      - **supports**:
        - (empty list)
    - **id**: scope-11
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::tests[cfg(test)]
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-IDENTITY-001#binding.facet-identity/target.target-resolver
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: resolve_target_in_workspace
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::lib::resolve_target_in_workspace
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-RESOLUTION-001#criterion.exact-identity
