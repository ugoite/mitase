---
title: "FEAT-CONTRACT-001"
description: "Close contract participants and guarantees over exact targets."
---

# FEAT-CONTRACT-001

> Feature · `docs/mitase/specification.yaml`

Close contract participants and guarantees over exact targets.

## Status

- implemented

## Anchors

- FEAT-CONTRACT-001#binding.facet-contract

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
  - **targets**:
    - REQ-CONTRACT-001#criterion.default

## Bindings

- **id**: FEAT-CONTRACT-001#binding.facet-contract
  - **role**: implementation
  - **facet**: contract
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: Contract
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::lib::Contract
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-CONTRACT-001#criterion.default
