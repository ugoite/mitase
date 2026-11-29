---
title: "FEAT-INVENTORY-001"
description: "Discover active artifact units through profile-selected providers."
---

# FEAT-INVENTORY-001

> Feature · `docs/mitase/specification.yaml`

Discover active artifact units through profile-selected providers.

## Status

- implemented

## Anchors

- FEAT-INVENTORY-001#binding.facet-inventory

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-INVENTORY-001#binding.facet-inventory/target.inventory-registry
  - **targets**:
    - REQ-INVENTORY-001#criterion.inventory-discovery
- **relation**: satisfies
  - **source**: FEAT-INVENTORY-001#binding.facet-inventory/target.inventory-registry
  - **targets**:
    - REQ-INVENTORY-001#criterion.language-aware-inventory
- **relation**: satisfies
  - **source**: FEAT-INVENTORY-001#binding.facet-inventory/target.semantic-diff
  - **targets**:
    - REQ-INVENTORY-001#criterion.semantic-diff
- **relation**: satisfies
  - **source**: FEAT-INVENTORY-001#binding.facet-inventory/target.semantic-diff
  - **targets**:
    - REQ-INVENTORY-001#criterion.stable-identity

## Bindings

- **id**: FEAT-INVENTORY-001#binding.facet-inventory
  - **role**: implementation
  - **facet**: inventory
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: rust
      - **path**: crates/mitase-inventory/src/lib.rs
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-2
      - **adapter**: declared
      - **path**: crates/mitase-inventory/Cargo.toml
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-INVENTORY-001#binding.facet-inventory/target.inventory-registry
      - **adapter**: rust
      - **path**: crates/mitase-inventory/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: InventoryRegistry
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-inventory/src/lib.rs::lib::InventoryRegistry
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-INVENTORY-001#criterion.inventory-discovery
        - **kind**: satisfies
          - **criterion**: REQ-INVENTORY-001#criterion.language-aware-inventory
    - **id**: FEAT-INVENTORY-001#binding.facet-inventory/target.semantic-diff
      - **adapter**: rust
      - **path**: crates/mitase-inventory/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: semantic_diff
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-inventory/src/lib.rs::lib::semantic_diff
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-INVENTORY-001#criterion.semantic-diff
        - **kind**: satisfies
          - **criterion**: REQ-INVENTORY-001#criterion.stable-identity
