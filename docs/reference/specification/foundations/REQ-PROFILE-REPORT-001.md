---
title: "REQ-PROFILE-REPORT-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-PROFILE-REPORT-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-PROFILE-REPORT-001#criterion.profile-proof-state
- REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
- REQ-PROFILE-REPORT-001#binding.proof-profile-proof-state-default
- REQ-PROFILE-REPORT-001#binding.proof-regression-gate-assessment-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-PROFILE-REPORT-001#criterion.profile-proof-state
  - **targets**:
    - POL-EVIDENCE-001#rule.default
    - POL-RELATION-001#rule.default
- **relation**: governed-by
  - **source**: REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
  - **targets**:
    - POL-EVIDENCE-001#rule.default
    - POL-RELATION-001#rule.default
- **relation**: verifies
  - **source**: REQ-PROFILE-REPORT-001#binding.proof-profile-proof-state-default/target.owner-1
  - **targets**:
    - REQ-PROFILE-REPORT-001#criterion.profile-proof-state/proof.default
- **relation**: verifies
  - **source**: REQ-PROFILE-REPORT-001#binding.proof-regression-gate-assessment-default/target.owner-1
  - **targets**:
    - REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-PROFILE-REPORT-001#binding.proof-profile-proof-state-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-PROFILE-REPORT-001#criterion.profile-proof-state
            - **id**: default
      - **id**: REQ-PROFILE-REPORT-001#binding.proof-profile-proof-state-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::pr_report_exposes_profile_proof_regressions_and_incomplete_inventory
- **facet**: (empty)
  - **id**: REQ-PROFILE-REPORT-001#binding.proof-regression-gate-assessment-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
            - **id**: default
      - **id**: REQ-PROFILE-REPORT-001#binding.proof-regression-gate-assessment-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::pr_report_exposes_profile_proof_regressions_and_incomplete_inventory

## Criteria

- **id**: REQ-PROFILE-REPORT-001#criterion.profile-proof-state
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
  - **kind**: behavior
  - **statement**: PR context reports configured-profile inventory completeness and identifies when a previously owned current Criterion loses its Proof state.
  - **verification_targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-profile-proof-state-default/target.owner-1
- **id**: REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.pr-regression-gate
  - **kind**: behavior
  - **statement**: The opt-in PR gate fails on proven current-Proof, implementation-link, or validation-scope reductions and refuses to pass when a required base/head comparison is incomplete.
  - **verification_targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-regression-gate-assessment-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.profile-proof-state
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.profile-proof-report
- **relation**: catalog-implementation-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.pr-regression-gate
- **relation**: catalog-verification-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.profile-proof-state
  - **targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-profile-proof-state-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-PROFILE-REPORT-001#criterion.regression-gate-assessment
  - **targets**:
    - REQ-PROFILE-REPORT-001#binding.proof-regression-gate-assessment-default/target.owner-1

## Status

- implemented
