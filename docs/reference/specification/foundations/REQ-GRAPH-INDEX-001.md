---
title: "REQ-GRAPH-INDEX-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-GRAPH-INDEX-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-GRAPH-INDEX-001#criterion.default
- REQ-GRAPH-INDEX-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-GRAPH-INDEX-001#criterion.default
  - **targets**:
    - POL-GRAPH-001#rule.default
- **relation**: verifies
  - **source**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-GRAPH-INDEX-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-GRAPH-INDEX-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::test::&#123;"provider":"rust","name":"tests::nested_spec_directories_load_from_noncanonical_workspace_roots","harness":"crates/mitase-workspace/Cargo.toml::mitase_workspace"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
            - **id**: default
      - **current**: True
      - **id**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::nested_spec_directories_load_from_noncanonical_workspace_roots

## Criteria

- **id**: REQ-GRAPH-INDEX-001#criterion.default
  - **implementation_targets**:
    - FEAT-INDEX-001#binding.facet-index/target.spec-index
  - **kind**: behavior
  - **statement**: The workspace index loads configured specification roots and derives exact graph and target relations.
  - **verification**: declared
  - **verification_targets**:
    - REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-GRAPH-INDEX-001#criterion.default
  - **targets**:
    - FEAT-INDEX-001#binding.facet-index/target.spec-index
- **relation**: catalog-verification-targets
  - **source**: REQ-GRAPH-INDEX-001#criterion.default
  - **targets**:
    - REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-GRAPH-INDEX-001#criterion.default
  - **targets**:
    - FEAT-INDEX-001#binding.facet-index/target.spec-index
- **relation**: verification-targets
  - **source**: REQ-GRAPH-INDEX-001#criterion.default
  - **targets**:
    - REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
      - **id**: default
    - **status**: valid
    - **verification**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
    - **id**: default
  - **verification**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
