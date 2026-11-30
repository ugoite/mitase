---
title: "REQ-INIT-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-INIT-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-INIT-001#criterion.workspace-bootstrap-cli
- REQ-INIT-001#criterion.workspace-bootstrap-plan
- REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default
- REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default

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

## Bindings

- **facet**: (empty)
  - **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:tests/cli.rs::test::&#123;"provider":"rust","name":"initialized_workspace_passes_check_after_commit","harness":"Cargo.toml::cli"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-cli
            - **id**: default
      - **current**: True
      - **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: initialized_workspace_passes_check_after_commit
- **facet**: (empty)
  - **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:src/init.rs::test::&#123;"provider":"rust","name":"tests::default_plan_creates_minimal_config_and_marker","harness":"Cargo.toml::mitase"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-plan
            - **id**: default
      - **current**: True
      - **id**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/init.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::default_plan_creates_minimal_config_and_marker

## Criteria

- **id**: REQ-INIT-001#criterion.workspace-bootstrap-cli
  - **implementation_targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
  - **kind**: behavior
  - **statement**: The CLI applies bounded bootstrap metadata and the initialized workspace passes check.
  - **verification**: declared
  - **verification_targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
- **id**: REQ-INIT-001#criterion.workspace-bootstrap-plan
  - **implementation_targets**:
    - FEAT-INIT-001#binding.facet-bootstrap/target.init-plan
  - **kind**: behavior
  - **statement**: Bootstrap planning proposes only the minimal Mitase configuration and specification-root marker.
  - **verification**: declared
  - **verification_targets**:
    - REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1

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

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-cli
      - **id**: default
    - **status**: valid
    - **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-cli
    - **id**: default
  - **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-cli-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-plan
      - **id**: default
    - **status**: valid
    - **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-INIT-001#criterion.workspace-bootstrap-plan
    - **id**: default
  - **verification**: REQ-INIT-001#binding.proof-workspace-bootstrap-plan-default/target.owner-1
