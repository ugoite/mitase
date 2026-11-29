---
title: "FEAT-DOCS-001"
description: "Generate a navigable documentation product from the canonical specification and its guides."
---

# FEAT-DOCS-001

> Feature · `docs/mitase/specification.yaml`

Generate a navigable documentation product from the canonical specification and its guides.

## Status

- implemented

## Anchors

- FEAT-DOCS-001#binding.facet-documentation

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-DOCS-001#binding.facet-documentation/target.generated-index
  - **targets**:
    - REQ-DOCS-001#criterion.default

## Bindings

- **id**: FEAT-DOCS-001#binding.facet-documentation
  - **role**: implementation
  - **facet**: documentation
  - **responsibility**: (empty)
  - **owns**:
    - **id**: scope-1
      - **adapter**: markdown
      - **path**: docs/index.md
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-2
      - **adapter**: declared
      - **path**: scripts/generate-docs-site-extras.py
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-3
      - **adapter**: declared
      - **path**: scripts/ci/check-generated-docs-freshness.sh
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-4
      - **adapter**: declared
      - **path**: scripts/ci/coverage.sh
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-5
      - **adapter**: javascript
      - **path**: website/docusaurus.config.js
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-6
      - **adapter**: javascript
      - **path**: website/sidebars.js
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-7
      - **adapter**: markdown
      - **path**: README.md
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-8
      - **adapter**: markdown
      - **path**: editors/vscode/README.md
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **id**: scope-9
      - **adapter**: javascript
      - **path**: website/src/pages/index.js
      - **selector**:
        - **kind**: module
        - **name**: *
      - **supports**:
        - (empty list)
  - **targets**:
    - **id**: FEAT-DOCS-001#binding.facet-documentation/target.generated-index
      - **adapter**: declared
      - **path**: scripts/generate-site-docs.py
      - **selector**:
        - **kind**: file
      - **lifecycle**: present
      - **current**: True
      - **artifact**: declared:scripts/generate-site-docs.py
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-DOCS-001#criterion.default
