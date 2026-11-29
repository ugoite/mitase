---
title: "REQ-CONTRACT-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CONTRACT-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-CONTRACT-001#criterion.default
- REQ-CONTRACT-001#binding.proof-default-default

## Criteria

- **id**: REQ-CONTRACT-001#criterion.default
  - **kind**: behavior
  - **statement**: Contract sources, participants, and guarantees retain exact typed references.
  - **implementation_targets**:
    - FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
  - **verification_targets**:
    - REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - POL-RELATION-001#rule.typed-proof-path
- **relation**: verifies
  - **source**: REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-CONTRACT-001#criterion.default/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
- **relation**: catalog-verification-targets
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - FEAT-CONTRACT-001#binding.facet-contract/target.contract-model
- **relation**: verification-targets
  - **source**: REQ-CONTRACT-001#criterion.default
  - **targets**:
    - REQ-CONTRACT-001#binding.proof-default-default/target.owner-1

## Bindings

- **id**: REQ-CONTRACT-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::binding_level_relations_and_non_target_contract_refs_are_rejected
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::tests::binding_level_relations_and_non_target_contract_refs_are_rejected@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CONTRACT-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CONTRACT-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-CONTRACT-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-CONTRACT-001#criterion.default
      - **id**: default
