# Mitase architecture

Mitase is a compiler for executable software specifications. It reads a
repository's declared intent and exact artifact references, resolves those
references against repository inventory, and reports whether the declared
relationships are complete and valid.

> Mitase tells you what must be true. It does not make it true.

## Product boundary

| Mitase owns | External repository tooling owns |
| --- | --- |
| Normative specification and semantic graph | Work requests and plans |
| Exact relations to implementation, tests, contracts, and documentation | Shell and test execution |
| Repository inventory and artifact resolution | Patch application and workspace mutation |
| Proof obligations, ownership, diagnostics, and projections | Agents, retries, CI plans, and delivery state |

Mitase does not execute a test or checker. A resolved verification relationship
states who owns a proof obligation; it does not state whether the test ran,
passed, or checks the intended assertion. The bounded `init` command may create
missing Mitase configuration and a spec-root marker, but never authors
specification meaning or implementation evidence.

## Semantic graph

```text
Philosophy → Policy → Requirement → Criterion → Feature → Binding → Artifact
                                      │
                                      └→ Proof → Verification Owner
```

An author writes each independent normative statement and exact relation once.
Authoring v3 derives a default Criterion for a single-statement Requirement,
an implicit default Proof for every current Criterion, and the bindings and
reverse indexes needed to resolve those relations. An explicit Feature or
ownership scope is used when it represents an independent responsibility or
boundary. A one-off exact implementation link does not require a descriptive
Feature record.

`SpecIndex` is the canonical resolved graph for one workspace snapshot. It
derives reverse relations and current/catalog indexes from the authored
forward edges and inventory. It does not infer links from similar names,
directory placement, or arbitrary dependency reachability.

## Exact artifacts and proof ownership

An Artifact may be a file, symbol, native test, document heading, API
operation, schema node, or an explicitly referenced text marker. A marker is
resolved by exact occurrence in an active inventory file; repeated occurrences
are ambiguous. HTML markers retain their `data-*` attribute semantics.
Unsupported adapters, excluded paths, unresolved identities, and inactive
targets do not count as resolved evidence.

Each current Criterion creates a Proof obligation whether or not `verifies` is
present. Strict validation requires at least one exact implementation and
exactly one eligible owner for each Proof. Standard validation evaluates the
same graph and assessment, with missing obligations reported at lower
severity. An owner is an exact active native test identity or a trusted
checker relation; file existence and arbitrary script presence are not proof.

One test may own multiple independent Proofs. A Proof with multiple distinct
owners is a conflict. Multiple implementation artifacts do not multiply the
number of Proof obligations. Explicit `proofs` mappings are independent only
when their scopes resolve to distinct structural boundaries: the Criterion, a
guaranteed Contract, or an exact implementation identity. Observation text is
explanatory and cannot create independence. Aliases to one artifact collapse
to one boundary. Facet reports list shared Criterion and Contract evidence
once, and associate exact Artifact-scoped evidence only with matching facets.

The canonical proof assessment also projects each discovered native test as
`owned`, `unclaimed`, `unknown`, or `inactive`, with applicability reported on
a separate axis. Exact active tests without current Proof owners produce an
informational `MITASE-TEST-001` finding in Standard and a warning in Strict,
unless they have a valid exact-ID audit role as supporting evidence for a
current Proof or as a regression test. Audit roles remain separate from Proof
ownership. Unresolved exact-test applicability produces `MITASE-TEST-002` as a
warning in Standard and an error in Strict. Configuration can adjust these
findings. This is a review signal, not a requirement to specify every test.
The graph report keeps partial inventory scopes visible and never treats an
incomplete collection as proof that no other tests exist. A checker is
separate evidence and is not a native test.

## Evaluation and projections

```text
sparse authoring + effective config + repository snapshot
  → schema-less semantic IR
  → inventory and exact resolution
  → canonical SpecIndex
  → one ProofAssessment
  → diagnostics and severity resolution
  → CLI, JSON, LSP, facets, PR context, and editor views
```

The semantic IR and resolved graph are derived data, not alternate authoring
formats. Each product surface projects the same evaluated facts. It may format
those facts for navigation or reporting, but must not recalculate ownership,
proof validity, or coverage.

`standard` and `strict` operate on the same authored source and resolved
snapshot. Presets affect severity only. Schema errors, unsafe paths, ambiguous
identities, and invalid relationships remain fixed errors. Quality diagnostics
continue to distinguish certain duplication from lower-confidence semantic
similarity.

Readiness is an optional maturity view over the same inventory and proof
assessment. It cannot hide current obligations or replace strict validation.

## Crate responsibilities

| Crate | Responsibility |
| --- | --- |
| `mitase-spec-model` | Semantic types, stable anchors, and exact relations |
| `mitase-authoring` | Sparse YAML frontend and derived semantic normalization |
| `mitase-project-model` | Config v2, effective defaults, provider profiles, and rule settings |
| `mitase-inventory` | Repository artifact inventory and native test identity discovery |
| `mitase-code-intel` | Language-aware symbol resolution |
| `mitase-workspace` | Workspace loading, canonical index, exact resolution, and inventory ownership |
| `mitase-validation` | Structural, semantic, repository, quality, and Proof evaluation |
| `mitase-diagnostics` | Stable diagnostic data, sorting, and output contracts |
| `mitase` | CLI, LSP, and specification-facing projections |

Repository checkers, test runners, CI systems, editors, and release tools may
consume the public projections. They remain outside Mitase's executable
responsibilities.
