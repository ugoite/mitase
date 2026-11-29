---
title: "REQ-GRAPH-INDEX-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-GRAPH-INDEX-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-GRAPH-INDEX-001#criterion.default
- REQ-GRAPH-INDEX-001#binding.proof-default-default

## Criteria

- **id**: REQ-GRAPH-INDEX-001#criterion.default
  - **kind**: behavior
  - **statement**: The workspace index loads configured specification roots and derives exact graph and target relations.
  - **implementation_targets**:
    - FEAT-INDEX-001#binding.facet-index/target.spec-index
  - **verification_targets**:
    - REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-GRAPH-INDEX-001#criterion.default
  - **targets**:
    - POL-GRAPH-001#rule.canonical-graph
- **relation**: verifies
  - **source**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-GRAPH-INDEX-001#criterion.default/proof.default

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

## Bindings

- **id**: REQ-GRAPH-INDEX-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-workspace/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::nested_spec_directories_load_from_noncanonical_workspace_roots
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-workspace/src/lib.rs::test::tests::nested_spec_directories_load_from_noncanonical_workspace_roots@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-GRAPH-INDEX-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-GRAPH-INDEX-001#criterion.default
      - **id**: default
