---
title: "REQ-AUTHORING-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-AUTHORING-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-AUTHORING-001#criterion.default
- REQ-AUTHORING-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-AUTHORING-001#criterion.default
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: verifies
  - **source**: REQ-AUTHORING-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-AUTHORING-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-AUTHORING-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-authoring/src/lib.rs::test::&#123;"provider":"rust","name":"tests::normative_statements_must_contain_non_whitespace_text","harness":"crates/mitase-authoring/Cargo.toml::mitase_authoring"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-AUTHORING-001#criterion.default
            - **id**: default
      - **current**: True
      - **id**: REQ-AUTHORING-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-authoring/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::normative_statements_must_contain_non_whitespace_text

## Criteria

- **id**: REQ-AUTHORING-001#criterion.default
  - **implementation_targets**:
    - FEAT-AUTHORING-001#binding.facet-authoring/target.authoring-normalize
  - **kind**: behavior
  - **statement**: Normative authoring values must contain meaningful statement text before entering the semantic graph.
  - **verification**: declared
  - **verification_targets**:
    - REQ-AUTHORING-001#binding.proof-default-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-AUTHORING-001#criterion.default
  - **targets**:
    - FEAT-AUTHORING-001#binding.facet-authoring/target.authoring-normalize
- **relation**: catalog-verification-targets
  - **source**: REQ-AUTHORING-001#criterion.default
  - **targets**:
    - REQ-AUTHORING-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-AUTHORING-001#criterion.default
  - **targets**:
    - FEAT-AUTHORING-001#binding.facet-authoring/target.authoring-normalize
- **relation**: verification-targets
  - **source**: REQ-AUTHORING-001#criterion.default
  - **targets**:
    - REQ-AUTHORING-001#binding.proof-default-default/target.owner-1

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-AUTHORING-001#criterion.default
      - **id**: default
    - **status**: valid
    - **verification**: REQ-AUTHORING-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-AUTHORING-001#criterion.default
    - **id**: default
  - **verification**: REQ-AUTHORING-001#binding.proof-default-default/target.owner-1
