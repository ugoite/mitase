---
title: "REQ-CLI-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CLI-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-CLI-001#criterion.default
- REQ-CLI-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CLI-001#criterion.default
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.default
- **relation**: verifies
  - **source**: REQ-CLI-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-CLI-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-CLI-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:tests/cli.rs::test::current_workspace_check_uses_the_cli_v2_envelope@0::harness::Cargo.toml::cli
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CLI-001#criterion.default
            - **id**: default
      - **current**: True
      - **id**: REQ-CLI-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: current_workspace_check_uses_the_cli_v2_envelope

## Criteria

- **id**: REQ-CLI-001#criterion.default
  - **implementation_targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
  - **kind**: behavior
  - **statement**: The CLI exposes canonical workspace validation and deterministic read-only specification discovery through stable commands.
  - **verification**: declared
  - **verification_targets**:
    - REQ-CLI-001#binding.proof-default-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-CLI-001#criterion.default
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
- **relation**: catalog-verification-targets
  - **source**: REQ-CLI-001#criterion.default
  - **targets**:
    - REQ-CLI-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-CLI-001#criterion.default
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
- **relation**: verification-targets
  - **source**: REQ-CLI-001#criterion.default
  - **targets**:
    - REQ-CLI-001#binding.proof-default-default/target.owner-1

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-CLI-001#criterion.default
      - **id**: default
    - **status**: valid
    - **verification**: REQ-CLI-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CLI-001#criterion.default
    - **id**: default
  - **verification**: REQ-CLI-001#binding.proof-default-default/target.owner-1
