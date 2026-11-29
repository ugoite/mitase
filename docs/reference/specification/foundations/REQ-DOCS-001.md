---
title: "REQ-DOCS-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-DOCS-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-DOCS-001#criterion.default
- REQ-DOCS-001#binding.proof-default-default

## Criteria

- **id**: REQ-DOCS-001#criterion.default
  - **kind**: documentation
  - **statement**: Every canonical specification source has a current generated reference page and index entry.
  - **implementation_targets**:
    - FEAT-DOCS-001#binding.facet-documentation/target.generated-index
  - **verification_targets**:
    - REQ-DOCS-001#binding.proof-default-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-DOCS-001#criterion.default
  - **targets**:
    - POL-013#rule.specification-before-implementation
- **relation**: verifies
  - **source**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-DOCS-001#criterion.default/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-DOCS-001#criterion.default
  - **targets**:
    - FEAT-DOCS-001#binding.facet-documentation/target.generated-index
- **relation**: catalog-verification-targets
  - **source**: REQ-DOCS-001#criterion.default
  - **targets**:
    - REQ-DOCS-001#binding.proof-default-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-DOCS-001#criterion.default
  - **targets**:
    - FEAT-DOCS-001#binding.facet-documentation/target.generated-index
- **relation**: verification-targets
  - **source**: REQ-DOCS-001#criterion.default
  - **targets**:
    - REQ-DOCS-001#binding.proof-default-default/target.owner-1

## Bindings

- **id**: REQ-DOCS-001#binding.proof-default-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
      - **adapter**: rust
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: generated_spec_reference_projects_every_canonical_graph_item
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:tests/cli.rs::test::generated_spec_reference_projects_every_canonical_graph_item@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-DOCS-001#criterion.default
            - **id**: default

## Verification Claims

- **verification**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-DOCS-001#criterion.default
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-DOCS-001#criterion.default
      - **id**: default
