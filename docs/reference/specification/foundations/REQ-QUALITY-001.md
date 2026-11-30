---
title: "REQ-QUALITY-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-QUALITY-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-QUALITY-001#criterion.duplicate-obligation-identity
- REQ-QUALITY-001#criterion.duplicate-obligation-target-control
- REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default
- REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: verifies
  - **source**: REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
  - **targets**:
    - REQ-QUALITY-001#criterion.duplicate-obligation-identity/proof.default
- **relation**: verifies
  - **source**: REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1
  - **targets**:
    - REQ-QUALITY-001#criterion.duplicate-obligation-target-control/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::test::&#123;"provider":"rust","name":"tests::quality_duplicate_obligation_uses_exact_text_and_current_target_without_policy","harness":"crates/mitase-validation/Cargo.toml::mitase_validation"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
            - **id**: default
      - **current**: True
      - **id**: REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::quality_duplicate_obligation_uses_exact_text_and_current_target_without_policy
- **facet**: (empty)
  - **id**: REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-validation/src/lib.rs::test::&#123;"provider":"rust","name":"tests::quality_duplicate_obligation_uses_exact_text_and_current_target_without_policy","harness":"crates/mitase-validation/Cargo.toml::mitase_validation"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
            - **id**: default
      - **current**: True
      - **id**: REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-validation/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::quality_duplicate_obligation_uses_exact_text_and_current_target_without_policy

## Criteria

- **id**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **kind**: behavior
  - **statement**: Exact normalized Criterion text sharing one current implementation identity is reported as a duplicate even without a common Policy, while a different implementation stays silent.
  - **verification**: declared
  - **verification_targets**:
    - REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
- **id**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
  - **implementation_targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
  - **kind**: behavior
  - **statement**: Exact normalized Criterion text with different current implementation identities stays silent in the duplicate-obligation diagnostic.
  - **verification**: declared
  - **verification_targets**:
    - REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: catalog-implementation-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: catalog-verification-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
  - **targets**:
    - REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
  - **targets**:
    - REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: implementation-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
  - **targets**:
    - FEAT-CHANGE-VALIDATION-001#binding.facet-validation/target.change-validate
- **relation**: verification-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
  - **targets**:
    - REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
  - **targets**:
    - REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
      - **id**: default
    - **status**: valid
    - **verification**: REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-identity
    - **id**: default
  - **verification**: REQ-QUALITY-001#binding.proof-duplicate-obligation-identity-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
      - **id**: default
    - **status**: valid
    - **verification**: REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-QUALITY-001#criterion.duplicate-obligation-target-control
    - **id**: default
  - **verification**: REQ-QUALITY-001#binding.proof-duplicate-obligation-target-control-default/target.owner-1
