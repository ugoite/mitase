---
title: "REQ-INIT-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-INIT-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-INIT-001#criterion.workspace-bootstrap-cli
- REQ-INIT-001#criterion.workspace-bootstrap-plan
- REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default
- REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default

## Criteria

- **id**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **kind**: behavior
  - **statement**: The CLI applies bounded bootstrap metadata and the initialized workspace passes check.
  - **implementation_targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
  - **verification_targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
  - **verification**: declared
- **id**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **kind**: behavior
  - **statement**: Bootstrap planning proposes only the minimal Mitase configuration and specification-root marker.
  - **implementation_targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
  - **verification_targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **targets**:
    - POL-AUTHORITY-001#rule.bootstrap-metadata
- **relation**: governed-by
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **targets**:
    - POL-AUTHORITY-001#rule.bootstrap-metadata
- **relation**: verifies
  - **source**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
  - **targets**:
    - REQ-INIT-001#criterion.workspace-bootstrap-cli/proof.default
- **relation**: verifies
  - **source**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
  - **targets**:
    - REQ-INIT-001#criterion.workspace-bootstrap-plan/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
- **relation**: catalog-implementation-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
- **relation**: catalog-verification-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
- **relation**: implementation-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
- **relation**: verification-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1

## Bindings

- **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
      - **adapter**: rust
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: initialized_workspace_passes_check_after_commit
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:tests/cli.rs::test::initialized_workspace_passes_check_after_commit@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-cli
            - **id**: default
- **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
      - **adapter**: rust
      - **path**: src/init.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::default_plan_creates_minimal_config_and_marker
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/init.rs::test::tests::default_plan_creates_minimal_config_and_marker@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-plan
            - **id**: default

## Verification Claims

- **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-cli
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-cli
      - **id**: default
- **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-plan
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-plan
      - **id**: default
