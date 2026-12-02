---
title: "REQ-CONTRACT-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CONTRACT-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-CONTRACT-001#criterion.default
- REQ-CONTRACT-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - POL-RELATION-001#rule.default
- **relation**: verifies
  - **source**: REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-CONTRACT-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-CONTRACT-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CONTRACT-001#criterion.default
            - **id**: default
      - **id**: REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::binding_level_relations_and_non_target_contract_refs_are_rejected

## Criteria

- **id**: REQ-CONTRACT-001#criterion.default
  - **implementation_targets**:
    - FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
  - **kind**: behavior
  - **statement**: Contract sources, participants, and guarantees retain exact typed references.
  - **verification_targets**:
    - REQ-CONTRACT-001#binding.proof-default-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
- **relation**: catalog-verification-targets
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - REQ-CONTRACT-001#binding.proof-default-default/target.owner-1

## Status

- implemented
