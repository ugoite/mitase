---
title: "REQ-DOCS-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-DOCS-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-DOCS-001#criterion.default
- REQ-DOCS-001#binding.proof-default-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-DOCS-001#criterion.default
  - **targets**:
    - POL-013#rule.default
- **relation**: verifies
  - **source**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
  - **targets**:
    - REQ-DOCS-001#criterion.default/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-DOCS-001#binding.proof-default-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:tests/cli.rs::test::&#123;"provider":"rust","name":"generated_spec_reference_projects_every_canonical_graph_item","harness":"Cargo.toml::cli"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-DOCS-001#criterion.default
            - **id**: default
      - **current**: True
      - **id**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: generated_spec_reference_projects_every_canonical_graph_item

## Criteria

- **id**: REQ-DOCS-001#criterion.default
  - **implementation_targets**:
    - FEAT-DOCS-001#binding.facet-documentation/target.generated-index
  - **kind**: documentation
  - **statement**: Every canonical specification source has a current generated reference page and index entry.
  - **verification**: declared
  - **verification_targets**:
    - REQ-DOCS-001#binding.proof-default-default/target.owner-1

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

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-DOCS-001#criterion.default
      - **id**: default
    - **status**: valid
    - **verification**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-DOCS-001#criterion.default
    - **id**: default
  - **verification**: REQ-DOCS-001#binding.proof-default-default/target.owner-1
