---
title: "REQ-PROFILE-REPORT-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-PROFILE-REPORT-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-PROFILE-REPORT-001#criterion.default
- REQ-PROFILE-REPORT-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-PROFILE-REPORT-001#criterion.default
  - **targets**:
    - POL-EVIDENCE-001#rule.default
    - POL-RELATION-001#rule.default
- **relation**: verifies
  - **source**: REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-PROFILE-REPORT-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-PROFILE-REPORT-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::test::&#123;"provider":"rust","name":"tests::pr_report_exposes_profile_proof_regressions_and_incomplete_inventory","harness":"crates/mitase-validation/Cargo.toml::mitase_validation"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-PROFILE-REPORT-001#criterion.default
            - **id**: default
      - **current**: True
      - **id**: REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::pr_report_exposes_profile_proof_regressions_and_incomplete_inventory

## Criteria

- **id**: REQ-PROFILE-REPORT-001#criterion.default
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
  - **kind**: behavior
  - **statement**: PR context reports configured-profile inventory completeness and identifies when a previously owned current Criterion loses its Proof state.
  - **verification**: declared
  - **verification_targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.default
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
- **relation**: catalog-verification-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.default
  - **targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.default
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
- **relation**: verification-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.default
  - **targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-PROFILE-REPORT-001#criterion.default
      - **id**: default
    - **status**: valid
    - **verification**: REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-PROFILE-REPORT-001#criterion.default
    - **id**: default
  - **verification**: REQ-PROFILE-REPORT-001#binding.proof-default-default/target.owner-1
