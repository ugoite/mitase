---
title: "REQ-SPEC-MODEL-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-SPEC-MODEL-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-SPEC-MODEL-001#criterion.digest-format
- REQ-SPEC-MODEL-001#criterion.spec-model
- REQ-SPEC-MODEL-001#criterion.target-lifecycle
- REQ-SPEC-MODEL-001#binding.proof-digest-format-default
- REQ-SPEC-MODEL-001#binding.proof-spec-model-default
- REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **targets**:
    - POL-GRAPH-001#rule.default
- **relation**: governed-by
  - **source**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **targets**:
    - POL-GRAPH-001#rule.default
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

## Bindings

- **facet**: (empty)
  - **id**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::&#123;"provider":"rust","name":"tests::sha256_digests_use_the_canonical_lowercase_representation","harness":"crates/mitase-spec-model/Cargo.toml::mitase_spec_model"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
            - **id**: default
      - **current**: True
      - **id**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::sha256_digests_use_the_canonical_lowercase_representation
- **facet**: (empty)
  - **id**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::&#123;"provider":"rust","name":"tests::semantic_documents_serialize_without_a_schema_field","harness":"crates/mitase-spec-model/Cargo.toml::mitase_spec_model"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
            - **id**: default
      - **current**: True
      - **id**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::semantic_documents_serialize_without_a_schema_field
- **facet**: (empty)
  - **id**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:crates/mitase-spec-model/src/lib.rs::test::&#123;"provider":"rust","name":"tests::artifact_target_lifecycle_defaults_to_present_and_accepts_absent","harness":"crates/mitase-spec-model/Cargo.toml::mitase_spec_model"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
            - **id**: default
      - **current**: True
      - **id**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
      - **lifecycle**: present
      - **path**: crates/mitase-spec-model/src/lib.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::artifact_target_lifecycle_defaults_to_present_and_accepts_absent

## Criteria

- **id**: REQ-SPEC-MODEL-001#criterion.digest-format
  - **implementation_targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.digest-format
  - **kind**: behavior
  - **statement**: Canonical digests use the sha256 prefix and lowercase hexadecimal representation.
  - **verification**: declared
  - **verification_targets**:
    - REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
- **id**: REQ-SPEC-MODEL-001#criterion.spec-model
  - **implementation_targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.spec-document
  - **kind**: behavior
  - **statement**: Semantic specification documents serialize their typed domain graph without authoring schema metadata.
  - **verification**: declared
  - **verification_targets**:
    - REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
- **id**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
  - **implementation_targets**:
    - FEAT-SPEC-MODEL-001#binding.facet-model/target.target-lifecycle
  - **kind**: behavior
  - **statement**: Artifact target lifecycle defaults to present and supports explicit absence.
  - **verification**: declared
  - **verification_targets**:
    - REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1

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

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
      - **id**: default
    - **status**: valid
    - **verification**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-SPEC-MODEL-001#criterion.digest-format
    - **id**: default
  - **verification**: REQ-SPEC-MODEL-001#binding.proof-digest-format-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
      - **id**: default
    - **status**: valid
    - **verification**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-SPEC-MODEL-001#criterion.spec-model
    - **id**: default
  - **verification**: REQ-SPEC-MODEL-001#binding.proof-spec-model-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
      - **id**: default
    - **status**: valid
    - **verification**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-SPEC-MODEL-001#criterion.target-lifecycle
    - **id**: default
  - **verification**: REQ-SPEC-MODEL-001#binding.proof-target-lifecycle-default/target.owner-1
