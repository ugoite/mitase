---
title: "FEAT-CONTRACT-001"
description: "Close contract participants and guarantees over exact targets."
---

# FEAT-CONTRACT-001

> Feature · `docs/mitase/specification.yaml`

Close contract participants and guarantees over exact targets.

## Anchors

- FEAT-CONTRACT-001#binding.facet-contract

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
  - **targets**:
    - REQ-CONTRACT-001#criterion.default

## Bindings

- **facet**: contract
  - **id**: FEAT-CONTRACT-001#binding.facet-contract
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::lib::Contract
      - **claims**:
        - **criterion**: REQ-CONTRACT-001#criterion.default
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: Contract

## Status

- implemented
