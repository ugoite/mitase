---
title: "REQ-PROJECT-CONFIG-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-PROJECT-CONFIG-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-PROJECT-CONFIG-001#criterion.default
- REQ-PROJECT-CONFIG-001#binding.proof-default-default

## Criteria

- **id**: REQ-PROJECT-CONFIG-001#criterion.default
  - **kind**: behavior
  - **statement**: Project configuration preserves explicit inventory, readiness, and verification settings while rejecting unknown fields.
  - **implementation_targets**:
    - FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
  - **verification_targets**:
    - REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-PROJECT-CONFIG-001#criterion.default
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: verifies
  - **source**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-PROJECT-CONFIG-001#criterion.default/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-PROJECT-CONFIG-001#criterion.default
  - **targets**:
    - FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
- **relation**: catalog-verification-targets
  - **source**: REQ-PROJECT-CONFIG-001#criterion.default
  - **targets**:
    - REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-PROJECT-CONFIG-001#criterion.default
  - **targets**:
    - FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
- **relation**: verification-targets
  - **source**: REQ-PROJECT-CONFIG-001#criterion.default
  - **targets**:
    - REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1

## Bindings

- **id**: REQ-PROJECT-CONFIG-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::project_config_preserves_readiness_configuration
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-project-model/src/lib.rs::test::tests::project_config_preserves_readiness_configuration@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
      - **id**: default
