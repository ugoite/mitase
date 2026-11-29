---
title: "REQ-SPEC-MODEL-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-SPEC-MODEL-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-SPEC-MODEL-001#criterion.digest-format
- REQ-SPEC-MODEL-001#criterion.spec-model
- REQ-SPEC-MODEL-001#criterion.target-lifecycle
- REQ-SPEC-MODEL-001#binding.proof-digest-format-default
- REQ-SPEC-MODEL-001#binding.proof-spec-model-default
- REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default

## Criteria

- **id**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **kind**: behavior
  - **statement**: Canonical digests use the sha256 prefix and lowercase hexadecimal representation.
  - **implementation_targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
  - **verification_targets**:
    - REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
  - **verification**: declared
- **id**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **kind**: behavior
  - **statement**: Semantic specification documents serialize their typed domain graph without authoring schema metadata.
  - **implementation_targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
  - **verification_targets**:
    - REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
  - **verification**: declared
- **id**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **kind**: behavior
  - **statement**: Artifact target lifecycle defaults to present and supports explicit absence.
  - **implementation_targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
  - **verification_targets**:
    - REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **targets**:
    - POL-GRAPH-001#rule.canonical-graph
- **relation**: governed-by
  - **source**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **targets**:
    - POL-GRAPH-001#rule.canonical-graph
- **relation**: verifies
  - **source**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
  - **targets**:
    - REQ-SPEC-MODEL-001#criterion.digest-format/proof.default
- **relation**: verifies
  - **source**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
  - **targets**:
    - REQ-SPEC-MODEL-001#criterion.spec-model/proof.default
- **relation**: verifies
  - **source**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
  - **targets**:
    - REQ-SPEC-MODEL-001#criterion.target-lifecycle/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
- **relation**: catalog-implementation-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
- **relation**: catalog-implementation-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
- **relation**: catalog-verification-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **targets**:
    - REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **targets**:
    - REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **targets**:
    - REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
- **relation**: implementation-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
- **relation**: implementation-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
- **relation**: verification-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **targets**:
    - REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **targets**:
    - REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **targets**:
    - REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1

## Bindings

- **id**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::sha256_digests_use_the_canonical_lowercase_representation
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::tests::sha256_digests_use_the_canonical_lowercase_representation@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
            - **id**: default
- **id**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::semantic_documents_serialize_without_a_schema_field
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::tests::semantic_documents_serialize_without_a_schema_field@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
            - **id**: default
- **id**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
      - **adapter**: rust
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::artifact_target_lifecycle_defaults_to_present_and_accepts_absent
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::tests::artifact_target_lifecycle_defaults_to_present_and_accepts_absent@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
            - **id**: default

## Verification Claims

- **verification**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
      - **id**: default
- **verification**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
      - **id**: default
- **verification**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
      - **id**: default
