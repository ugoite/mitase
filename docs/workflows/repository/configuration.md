# Configuration

`mitase` uses one strict `mitase/config/v2` repository configuration. Unknown fields are rejected.

For a new repository, run `mitase init`. This page documents the complete configuration contract.

The repository root `mitase.yaml` is Mitase's self-hosting profile. New repositories start from the minimal `init` output and add settings only for a real non-default boundary.

Configuration controls how Mitase interprets and validates the repository-owned
specification; it does not transfer authority over repository work to Mitase.
The specification remains the source of declared meaning, while current
inventory and exact target resolution provide the evidence used for derived
state. Readiness is therefore a bounded evidence report, not a planning or
delivery status.

The input contract remains strict about unknown fields, while the effective
configuration may supply a small set of explicit repository conventions. A
minimal input is valid:

```yaml
schema: mitase/config/v2
```

Inspect the complete resolved configuration without changing the workspace:

```bash
mitase config effective . --format yaml
mitase config effective . --format json
```

The output includes `applied_conventions`. Explicit values always win over
conventions. The initial conventions cover the standard spec root and
excludes, one default inventory profile, Rust/JavaScript/TypeScript source and
test discovery, and validation defaults. Authoring validation defaults to a maximum of 1000 nonblank source
lines per file:

```yaml
validation:
  authoring:
    limits:
      max_nonblank_lines: 1000
```

This is a hard safety ceiling, not a recommended file size. Set a positive
value to tighten or relax it for the repository. A value of zero is invalid.
The effective config output shows the resolved value, while
`applied_conventions` identifies defaults that were not set in `mitase.yaml`.
For example:

```yaml
validation:
  authoring:
    limits:
      max_nonblank_lines: 1600
```

When a normal workspace load applies one of these mechanical conventions, the
CLI and LSP expose it as the shared informational diagnostic
`MITASE-CONFIG-003`. Its reason names the resolved convention, its candidate is
the resolved value, and its suggested action shows the explicit config key to
set when a repository wants to override the convention. Configuration parse
failures use the same object (`MITASE-CONFIG-001` for an obsolete pre-release
shape and `MITASE-CONFIG-002` for current-shape errors), including the
`mitase.yaml` path/span and a next action.

For a single self-hosted profile that needs only a small number of
non-discoverable exceptions, `inventory.discovery: true` combines repository
provider discovery with the direct `inventory.providers` map. Explicit provider
settings override discovered settings; `roots` are merged so a provider can
add an exceptional subtree without repeating discovered roots. Named
`inventory.profiles` remain fully explicit and do not use this merge mode.
Declared file and path-prefix targets are the intended use for such exceptions:

```yaml
inventory:
  discovery: true
  providers:
    markdown: { roots: [docs/understand] }
    declared: { roots: [docs/project] }
```

```yaml
schema: mitase/config/v2
workspace:
  spec_roots: [docs/mitase]
  excludes: [target/**, node_modules/**]
inventory:
  active_profile: default
  profiles:
    - id: default
      providers:
        rust: { mode: test, include_tests: true }
        javascript: { roots: [web/src] }
        typescript: { roots: [packages] }
        openapi: { roots: [api/openapi.yaml] }
        markdown: { roots: [docs] }
        json-schema: { roots: [schemas] }
validation:
  preset: strict
  limits:
    max_ownership_scope_units: 64
  changed:
    baseline: { strategy: merge-base, against: origin/main }
    require_owned_changes: true
```

## Place the Rust build cache on another volume

Cargo keeps intermediate Rust build artifacts in the configured `build-dir`.
The repository default uses Cargo's cache-home placeholder, while
`CARGO_BUILD_BUILD_DIR` can override it when a developer needs another volume.
Keep that override in the local shell profile (for example, `~/.zprofile` on
macOS) and keep machine-specific absolute paths out of the repository:
The directory name below is only an example; choose any suitable local cache
location for the machine running the build.

```sh
export CARGO_BUILD_BUILD_DIR="/path/to/large-disk/mitase/cargo-build"
```

`CARGO_TARGET_DIR` controls final build outputs separately and remains the
portable repository `target/rust` location.

Key fields:

- `workspace.spec_roots`: canonical specification roots.
- `workspace.excludes`: paths excluded from specification and inventory discovery.
- `inventory.active_profile`: the one provider profile used to build canonical artifact identities.
- `validation.limits.max_ownership_scope_units`: atomic upper bound for one explicit ownership scope (default `64`).
- `validation.authoring.limits.max_nonblank_lines`: the maximum number of
  nonblank source lines in one authoring document (default `1000`).
- `validation.changed.baseline`: optional Git baseline for change validation.
- `validation.changed.require_owned_changes`: require changed semantic
  artifacts to resolve to an implementation owner (default `true`). Set it to
  `false` only when a repository intentionally wants to skip that ownership
  gate for change validation; ordinary support files and private helpers do
  not need individual specification entries.
- `validation.native_test_audit`: optional repository-relative path to a
  `mitase/native-test-audit/v1` manifest. Groups name exact test identities from
  `report graph`, one configured inventory profile, and a rationale. A
  `supports-proof` group names one existing exact Proof. A `regression` group
  records tests that protect an implementation boundary. These assignments
  are review metadata and never create Proof owners.
- `validation.rules.MITASE-TEST-001`: optional `info` (default) or
  `warning` severity in Standard, `warning` by default in Strict, or `error`
  for exact active native tests without a current Proof owner or valid audit
  assignment. Setting it to `info` suppresses the Strict warning without
  changing ownership facts.
- `validation.rules.MITASE-TEST-002`: optional `warning` in Standard and
  `error` in Strict by default for exact native tests with unresolved
  applicability. Use the native runner's collection facts to establish active
  or inactive status; do not treat an incomplete collection as evidence of
  applicability.
- Each current Criterion derives one Proof obligation. Its exact test or
  trusted checker owner is a relationship; Mitase does not record execution
  commands or results. Explicit `proofs` split obligations only through
  distinct canonical Criterion, guaranteed Contract, or exact implementation
  boundaries; observation text alone does not split them.

For example, a repository can record supporting and regression tests in one
manifest while keeping the primary Proof owner in its existing Requirement:

```yaml
# mitase.yaml
validation:
  native_test_audit: docs/mitase/native-tests.yaml
```

```yaml
# docs/mitase/native-tests.yaml
schema: mitase/native-test-audit/v1
groups:
  - id: retry-regressions
    profile: default
    role:
      kind: supports-proof
      proof: REQ-SAVE-001#criterion.retry/proof.default
    rationale: Covers recovery after a transient storage failure.
    tests:
      - 'rust:tests/save.rs::test::{"provider":"rust","name":"retries","suite":[],"harness":"Cargo.toml::save"}'
  - id: parser-regressions
    profile: default
    role:
      kind: regression
    rationale: Protects malformed input rejection at the parser boundary.
    tests:
      - 'rust:tests/parser.rs::test::{"provider":"rust","name":"rejects_invalid_header","suite":[],"harness":"Cargo.toml::parser"}'
```

The graph report prints exact native identities for copying into the manifest.
Every group member must resolve to one active exact test in the named profile.
One test cannot appear in two groups in the same profile. A valid audit
assignment does not change `proofs.native_tests[].status`, its `proofs`, or a
Criterion's Proof assessment. Repositories that want tests without either a
Proof owner or a reviewed audit role to fail validation can promote the
diagnostic:

```yaml
validation:
  rules:
    MITASE-TEST-001: error
```

This changes only the diagnostic severity. It does not change the discovered
test states, make strict mode require a Requirement per test, or treat
discovery as test execution. Invalid audit entries produce fixed
`MITASE-TEST-003` errors and never exempt tests. Standard reports the default
`MITASE-TEST-001` finding as informational; Strict reports it as a warning.

Workspace validation evaluates every current obligation. Profile applicability filters which declared obligations are current, and the scope expansion limit prevents partial ownership results.

Inventory profiles are executable build boundaries. Rust `mode`, `features`,
`target`, and test settings determine which `cfg` artifacts are active;
conditional artifacts remain visible to semantic comparison but cannot resolve
as editable targets. JavaScript and TypeScript providers inventory exported and
private declarations, OpenAPI inventories operations, Markdown inventories
headings, and `json`, `yaml`, or `json-schema` providers inventory exact JSON
Pointer nodes. Enabling several providers unions their semantic units; it does
not select one language at the expense of another.

A target with `generated_from` must name exact source target references.
Generated artifacts remain derived context and direct edits are rejected by
validation.

## Review context rules

The optional `review.always` section adds selected specification item IDs to a
PR Context Report when a changed repository path matches one of the rule's
patterns:

```yaml
review:
  always:
    - id: frontend-review
      paths: ["web/src/**"]
      items: [POL-006, PHIL-INTERACTION-001]
```

Patterns are validated when the effective configuration is loaded. Item IDs
must resolve in the specification graph; unresolved IDs are reported as
evidence gaps instead of being ignored. A matching rule contributes a display
reason and its path/rule evidence, but does not declare a specification
relation or imply direct impact. See the [PR Context Report guide](./pr-context-report.md).
