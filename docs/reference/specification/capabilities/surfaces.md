---
title: "Mitase functional units / Surfaces"
description: "Generated reference for docs/mitase/features/capabilities/surfaces.yaml"
---

> Generated from `docs/mitase/features/capabilities/surfaces.yaml`.

## Parsed content

### Schema

- mitase/authoring/v2

### Kind

- features

### Namespace

- capabilities

### Category

- Mitase functional units

### Features

- **id**: FEAT-CONTRACT-001
  - **title**: Contract closure
  - **summary**: Close contract participants and guarantees over exact targets.
  - **status**: implemented
  - **bindings**:
    - **id**: implementation
      - **role**: implementation
      - **facet**: contract
      - **responsibility**: Represent exact contract participants and guarantees.
      - **targets**:
        - **id**: contract-model
          - **adapter**: rust
          - **path**: crates/mitase-spec-model/src/lib.rs
          - **selector**:
            - **kind**: symbol
            - **name**: Contract
          - **claims**:
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.contract-closure
- **id**: FEAT-CLI-001
  - **title**: CLI entrypoints
  - **summary**: Expose workspace validation, readiness, and deterministic read-only specification discovery.
  - **status**: implemented
  - **bindings**:
    - **id**: implementation
      - **role**: implementation
      - **facet**: cli
      - **responsibility**: Expose canonical validation, readiness, show, and list commands.
      - **targets**:
        - **id**: cli-run
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: symbol
            - **name**: run
          - **claims**:
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.cli-entrypoints
      - **owns**:
        - **id**: cli-readiness
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: module
            - **name**: lib::run_readiness
        - **id**: cli-type
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: module
            - **name**: lib::Cli
        - **id**: cli-validation-inputs
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: module
            - **name**: lib::ValidationInputs
        - **id**: cli-validate
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: module
            - **name**: lib::run_validate
        - **id**: cli-baseline
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: module
            - **name**: lib::parse_cli_baseline
        - **id**: cli-validation-inputs-for-cli
          - **adapter**: rust
          - **path**: src/lib.rs
          - **selector**:
            - **kind**: module
            - **name**: lib::validation_inputs_for_cli
- **id**: FEAT-LSP-001
  - **title**: LSP
  - **summary**: Serve canonical specification diagnostics, navigation, and hover information.
  - **status**: implemented
  - **bindings**:
    - **id**: implementation
      - **role**: implementation
      - **facet**: lsp
      - **responsibility**: Serve canonical specification language-server state and shared validation diagnostics.
      - **targets**:
        - **id**: lsp-server
          - **adapter**: rust
          - **path**: src/lsp/mod.rs
          - **selector**:
            - **kind**: symbol
            - **name**: run_lsp_server
          - **claims**:
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.lsp-navigation
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.lsp-diagnostics
- **id**: FEAT-FACET-PROJECTION-001
  - **title**: Facet projection report
  - **summary**: Project exact implementation claims by opaque Binding facet without creating a second specification model.
  - **status**: implemented
  - **bindings**:
    - **id**: implementation
      - **role**: implementation
      - **facet**: query
      - **responsibility**: Build deterministic facet projection read models.
      - **targets**:
        - **id**: facet-projection
          - **adapter**: rust
          - **path**: src/facet_projection.rs
          - **selector**:
            - **kind**: symbol
            - **name**: build_facet_projection
          - **claims**:
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.facet-projection
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.facet-projection-opaque
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.facet-projection-declaration
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.facet-projection-cli
- **id**: FEAT-INIT-001
  - **title**: Bounded workspace bootstrap
  - **summary**: Initialize missing Mitase configuration and specification-root metadata without authoring normative meaning or implementation files.
  - **status**: implemented
  - **bindings**:
    - **id**: implementation
      - **role**: implementation
      - **facet**: bootstrap
      - **responsibility**: Plan and apply deterministic workspace bootstrap writes inside the target workspace only.
      - **targets**:
        - **id**: init-plan
          - **adapter**: rust
          - **path**: src/init.rs
          - **selector**:
            - **kind**: symbol
            - **name**: plan_init
          - **claims**:
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.workspace-bootstrap-plan
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.workspace-bootstrap-cli
- **id**: FEAT-DOCS-001
  - **title**: Documentation generation
  - **summary**: Generate a navigable documentation product from the canonical specification and its guides.
  - **status**: implemented
  - **bindings**:
    - **id**: implementation
      - **role**: implementation
      - **facet**: documentation
      - **responsibility**: Own the pre-v1 documentation tree as a product surface; replace obsolete information architecture outright without legacy routes or aliases.
      - **owns**:
        - **id**: documentation-contribute
          - **adapter**: declared
          - **path**: docs/contribute
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/contribute
        - **id**: documentation-project
          - **adapter**: declared
          - **path**: docs/project
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/project
        - **id**: documentation-reference
          - **adapter**: declared
          - **path**: docs/reference
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/reference
        - **id**: documentation-start-here
          - **adapter**: declared
          - **path**: docs/start-here
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/start-here
        - **id**: documentation-mitase
          - **adapter**: declared
          - **path**: docs/mitase
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/mitase
        - **id**: documentation-understand
          - **adapter**: declared
          - **path**: docs/understand
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/understand
        - **id**: documentation-workflows
          - **adapter**: declared
          - **path**: docs/workflows
          - **selector**:
            - **kind**: path-prefix
            - **value**: docs/workflows
        - **id**: documentation-index
          - **adapter**: declared
          - **path**: docs/index.md
          - **selector**:
            - **kind**: file
        - **id**: site-docs-generator
          - **adapter**: declared
          - **path**: scripts/generate-site-docs.py
          - **selector**:
            - **kind**: file
        - **id**: site-docs-extras-generator
          - **adapter**: declared
          - **path**: scripts/generate-docs-site-extras.py
          - **selector**:
            - **kind**: file
        - **id**: site-docs-freshness-check
          - **adapter**: declared
          - **path**: scripts/ci/check-generated-docs-freshness.sh
          - **selector**:
            - **kind**: file
        - **id**: site-docs-coverage-check
          - **adapter**: declared
          - **path**: scripts/ci/coverage.sh
          - **selector**:
            - **kind**: file
        - **id**: docs-site-configuration
          - **adapter**: declared
          - **path**: website/docusaurus.config.js
          - **selector**:
            - **kind**: file
        - **id**: docs-site-sidebar
          - **adapter**: declared
          - **path**: website/sidebars.js
          - **selector**:
            - **kind**: file
        - **id**: repository-readme
          - **adapter**: declared
          - **path**: README.md
          - **selector**:
            - **kind**: file
        - **id**: vscode-readme
          - **adapter**: declared
          - **path**: editors/vscode/README.md
          - **selector**:
            - **kind**: file
        - **id**: docs-site-homepage
          - **adapter**: javascript
          - **path**: website/src/pages/index.js
          - **selector**:
            - **kind**: module
            - **name**: *
      - **targets**:
        - **id**: generated-index
          - **adapter**: declared
          - **path**: docs/reference/specification/index.md
          - **selector**:
            - **kind**: file
          - **claims**:
            - **kind**: satisfies
              - **criterion**: REQ-CAPABILITY-001#criterion.docs-generation

## Source YAML

```yaml
schema: mitase/authoring/v2
kind: features
namespace: capabilities
category: Mitase functional units
features:
  - id: FEAT-CONTRACT-001
    title: Contract closure
    summary: Close contract participants and guarantees over exact targets.
    status: implemented
    bindings:
      - id: implementation
        role: implementation
        facet: contract
        responsibility: Represent exact contract participants and guarantees.
        targets:
          - id: contract-model
            adapter: rust
            path: crates/mitase-spec-model/src/lib.rs
            selector: { kind: symbol, name: Contract }
            claims: [{ kind: satisfies, criterion: REQ-CAPABILITY-001#criterion.contract-closure }]

  - id: FEAT-CLI-001
    title: CLI entrypoints
    summary: Expose workspace validation, readiness, and deterministic read-only specification discovery.
    status: implemented
    bindings:
      - id: implementation
        role: implementation
        facet: cli
        responsibility: Expose canonical validation, readiness, show, and list commands.
        targets:
          - id: cli-run
            adapter: rust
            path: src/lib.rs
            selector: { kind: symbol, name: run }
            claims:
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.cli-entrypoints
        owns:
          - id: cli-readiness
            adapter: rust
            path: src/lib.rs
            selector: { kind: module, name: 'lib::run_readiness' }
          - id: cli-type
            adapter: rust
            path: src/lib.rs
            selector: { kind: module, name: 'lib::Cli' }
          - id: cli-validation-inputs
            adapter: rust
            path: src/lib.rs
            selector: { kind: module, name: 'lib::ValidationInputs' }
          - id: cli-validate
            adapter: rust
            path: src/lib.rs
            selector: { kind: module, name: 'lib::run_validate' }
          - id: cli-baseline
            adapter: rust
            path: src/lib.rs
            selector: { kind: module, name: 'lib::parse_cli_baseline' }
          - id: cli-validation-inputs-for-cli
            adapter: rust
            path: src/lib.rs
            selector: { kind: module, name: 'lib::validation_inputs_for_cli' }

  - id: FEAT-LSP-001
    title: LSP
    summary: Serve canonical specification diagnostics, navigation, and hover information.
    status: implemented
    bindings:
      - id: implementation
        role: implementation
        facet: lsp
        responsibility: Serve canonical specification language-server state and shared validation diagnostics.
        targets:
          - id: lsp-server
            adapter: rust
            path: src/lsp/mod.rs
            selector: { kind: symbol, name: run_lsp_server }
            claims:
              - { kind: satisfies, criterion: REQ-CAPABILITY-001#criterion.lsp-navigation }
              - { kind: satisfies, criterion: REQ-CAPABILITY-001#criterion.lsp-diagnostics }

  - id: FEAT-FACET-PROJECTION-001
    title: Facet projection report
    summary: Project exact implementation claims by opaque Binding facet without creating a second specification model.
    status: implemented
    bindings:
      - id: implementation
        role: implementation
        facet: query
        responsibility: Build deterministic facet projection read models.
        targets:
          - id: facet-projection
            adapter: rust
            path: src/facet_projection.rs
            selector: { kind: symbol, name: build_facet_projection }
            claims:
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.facet-projection
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.facet-projection-opaque
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.facet-projection-declaration
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.facet-projection-cli

  - id: FEAT-INIT-001
    title: Bounded workspace bootstrap
    summary: Initialize missing Mitase configuration and specification-root metadata without authoring normative meaning or implementation files.
    status: implemented
    bindings:
      - id: implementation
        role: implementation
        facet: bootstrap
        responsibility: Plan and apply deterministic workspace bootstrap writes inside the target workspace only.
        targets:
          - id: init-plan
            adapter: rust
            path: src/init.rs
            selector: { kind: symbol, name: plan_init }
            claims:
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.workspace-bootstrap-plan
              - kind: satisfies
                criterion: REQ-CAPABILITY-001#criterion.workspace-bootstrap-cli

  - id: FEAT-DOCS-001
    title: Documentation generation
    summary: Generate a navigable documentation product from the canonical specification and its guides.
    status: implemented
    bindings:
      - id: implementation
        role: implementation
        facet: documentation
        responsibility: Own the pre-v1 documentation tree as a product surface; replace obsolete information architecture outright without legacy routes or aliases.
        owns:
          - { id: documentation-contribute, adapter: declared, path: docs/contribute, selector: { kind: path-prefix, value: docs/contribute } }
          - { id: documentation-project, adapter: declared, path: docs/project, selector: { kind: path-prefix, value: docs/project } }
          - { id: documentation-reference, adapter: declared, path: docs/reference, selector: { kind: path-prefix, value: docs/reference } }
          - { id: documentation-start-here, adapter: declared, path: docs/start-here, selector: { kind: path-prefix, value: docs/start-here } }
          - { id: documentation-mitase, adapter: declared, path: docs/mitase, selector: { kind: path-prefix, value: docs/mitase } }
          - { id: documentation-understand, adapter: declared, path: docs/understand, selector: { kind: path-prefix, value: docs/understand } }
          - { id: documentation-workflows, adapter: declared, path: docs/workflows, selector: { kind: path-prefix, value: docs/workflows } }
          - { id: documentation-index, adapter: declared, path: docs/index.md, selector: { kind: file } }
          - { id: site-docs-generator, adapter: declared, path: scripts/generate-site-docs.py, selector: { kind: file } }
          - { id: site-docs-extras-generator, adapter: declared, path: scripts/generate-docs-site-extras.py, selector: { kind: file } }
          - { id: site-docs-freshness-check, adapter: declared, path: scripts/ci/check-generated-docs-freshness.sh, selector: { kind: file } }
          - { id: site-docs-coverage-check, adapter: declared, path: scripts/ci/coverage.sh, selector: { kind: file } }
          - { id: docs-site-configuration, adapter: declared, path: website/docusaurus.config.js, selector: { kind: file } }
          - { id: docs-site-sidebar, adapter: declared, path: website/sidebars.js, selector: { kind: file } }
          - { id: repository-readme, adapter: declared, path: README.md, selector: { kind: file } }
          - { id: vscode-readme, adapter: declared, path: editors/vscode/README.md, selector: { kind: file } }
          - { id: docs-site-homepage, adapter: javascript, path: website/src/pages/index.js, selector: { kind: module, name: "*" } }
        targets:
          - id: generated-index
            adapter: declared
            path: docs/reference/specification/index.md
            selector: { kind: file }
            claims: [{ kind: satisfies, criterion: REQ-CAPABILITY-001#criterion.docs-generation }]
```
