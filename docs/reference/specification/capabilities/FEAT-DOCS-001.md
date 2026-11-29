---
title: "FEAT-DOCS-001"
description: "Generate a navigable documentation product from the canonical specification and its guides."
---

# FEAT-DOCS-001

> Feature · `docs/mitase/specification.yaml`

Generate a navigable documentation product from the canonical specification and its guides.

## Anchors

- FEAT-DOCS-001#binding.facet-documentation

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-DOCS-001#binding.facet-documentation/target.generated-index
  - **targets**:
    - REQ-DOCS-001#criterion.default

## Bindings

- **facet**: documentation
  - **id**: FEAT-DOCS-001#binding.facet-documentation
  - **owns**:
    - **adapter**: markdown
      - **id**: scope-1
      - **path**: docs/index.md
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: declared
      - **id**: scope-2
      - **path**: scripts/generate-docs-site-extras.py
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: declared
      - **id**: scope-3
      - **path**: scripts/ci/check-generated-docs-freshness.sh
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: declared
      - **id**: scope-4
      - **path**: scripts/ci/coverage.sh
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: javascript
      - **id**: scope-5
      - **path**: website/docusaurus.config.js
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: javascript
      - **id**: scope-6
      - **path**: website/sidebars.js
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: markdown
      - **id**: scope-7
      - **path**: README.md
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: markdown
      - **id**: scope-8
      - **path**: editors/vscode/README.md
      - **selector**:
        - **kind**: file
      - **supports**:
        - (empty list)
    - **adapter**: javascript
      - **id**: scope-9
      - **path**: website/src/pages/index.js
      - **selector**:
        - **kind**: module
        - **name**: *
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: declared
      - **artifact**: declared:scripts/generate-site-docs.py
      - **claims**:
        - **criterion**: REQ-DOCS-001#criterion.default
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-DOCS-001#binding.facet-documentation/target.generated-index
      - **lifecycle**: present
      - **path**: scripts/generate-site-docs.py
      - **selector**:
        - **kind**: file

## Status

- implemented
