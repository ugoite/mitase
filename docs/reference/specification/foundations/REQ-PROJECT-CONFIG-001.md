---
title: "REQ-PROJECT-CONFIG-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-PROJECT-CONFIG-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-PROJECT-CONFIG-001#criterion.default
- REQ-PROJECT-CONFIG-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-PROJECT-CONFIG-001#criterion.default
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: verifies
  - **source**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-PROJECT-CONFIG-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-PROJECT-CONFIG-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-project-model/src/lib.rs::test::&#123;"provider":"rust","name":"tests::project_config_preserves_scope_limits_and_rejects_retired_readiness","harness":"crates/mitase-project-model/Cargo.toml::mitase_project_model"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
            - **id**: default
      - **current**: True
      - **id**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-project-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::project_config_preserves_scope_limits_and_rejects_retired_readiness

## Criteria

- **id**: REQ-PROJECT-CONFIG-001#criterion.default
  - **implementation_targets**:
    - FEAT-PROJECT-CONFIG-001#binding.facet-configuration/target.project-config
  - **kind**: behavior
  - **statement**: Project configuration preserves explicit inventory, ownership limits, and severity settings while rejecting unknown fields.
  - **verification**: declared
  - **verification_targets**:
    - REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1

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

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
      - **id**: default
    - **status**: valid
    - **verification**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-PROJECT-CONFIG-001#criterion.default
    - **id**: default
  - **verification**: REQ-PROJECT-CONFIG-001#binding.proof-default-default/target.owner-1
