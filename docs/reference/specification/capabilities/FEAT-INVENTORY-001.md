---
title: "FEAT-INVENTORY-001"
description: "Discover active artifact units through profile-selected providers."
---

# FEAT-INVENTORY-001

> Feature · `docs/mitase/specification.yaml`

Discover active artifact units through profile-selected providers.

## Anchors

- FEAT-INVENTORY-001#binding.facet-inventory

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-INVENTORY-001#binding.facet-inventory/target.external-inventory
  - **targets**:
    - REQ-INVENTORY-001#criterion.duplicate-native-labels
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

- **facet**: inventory
  - **id**: FEAT-INVENTORY-001#binding.facet-inventory
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: crates/mitase-inventory/src/lib.rs
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: declared
      - **id**: scope-2
      - **path**: crates/mitase-inventory/Cargo.toml
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: declared
      - **claims**:
        - **criterion**: REQ-INVENTORY-001#criterion.duplicate-native-labels
          - **kind**: satisfies
      - **id**: FEAT-INVENTORY-001#binding.facet-inventory/target.external-inventory
      - **lifecycle**: present
      - **path**: crates/mitase-inventory/src/external.rs
      - **selector**:
        - **kind**: file
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-INVENTORY-001#criterion.inventory-discovery
          - **kind**: satisfies
        - **criterion**: REQ-INVENTORY-001#criterion.language-aware-inventory
          - **kind**: satisfies
      - **id**: FEAT-INVENTORY-001#binding.facet-inventory/target.inventory-registry
      - **lifecycle**: present
      - **path**: crates/mitase-inventory/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: InventoryRegistry
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-INVENTORY-001#criterion.semantic-diff
          - **kind**: satisfies
        - **criterion**: REQ-INVENTORY-001#criterion.stable-identity
          - **kind**: satisfies
      - **id**: FEAT-INVENTORY-001#binding.facet-inventory/target.semantic-diff
      - **lifecycle**: present
      - **path**: crates/mitase-inventory/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: semantic_diff

## Status

- implemented
