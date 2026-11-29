---
title: "REQ-CLI-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CLI-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-CLI-001#criterion.default
- REQ-CLI-001#binding.proof-default-default

## Criteria

- **id**: REQ-CLI-001#criterion.default
  - **kind**: behavior
  - **statement**: The CLI exposes canonical workspace validation, readiness reporting, and deterministic read-only specification discovery through stable commands.
  - **implementation_targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
  - **verification_targets**:
    - REQ-CLI-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CLI-001#criterion.default
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.derived-state
- **relation**: verifies
  - **source**: REQ-CLI-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-CLI-001#criterion.default/proof.default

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

## Bindings

- **id**: REQ-CLI-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-CLI-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: current_workspace_checks_and_reports_effective_readiness_target
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:tests/cli.rs::test::current_workspace_checks_and_reports_effective_readiness_target@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CLI-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-CLI-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CLI-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-CLI-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-CLI-001#criterion.default
      - **id**: default
