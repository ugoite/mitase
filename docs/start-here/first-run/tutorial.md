# Tutorial

This tutorial starts from a workspace that `mitase init .` already created:
`mitase.yaml` exists and `docs/mitase/` is ready. The first thing you write is one independent Requirement statement and its exact implementation and test references.

1. Run `mitase init .` and confirm `mitase check .` is green on the empty workspace.
2. Create `docs/mitase/requirement.yaml` using the sparse form below.
3. Add the referenced `src/example.rs` and native test.
4. Run `mitase check .`.

A minimal requirement slice looks like this:

```yaml
requirements:
  REQ-DEMO-001:
    statement: Repeating a save request does not add another history entry.
    implements: src/example.rs#symbol=save_once
    verifies: src/example.rs#test=tests::save_is_idempotent
```

Mitase derives the default Criterion and its proof obligation. It resolves the exact source and native test identity from repository inventory. It does not infer a missing relationship, execute the test, or record its result.

`mitase check . --format json` emits the same evaluation as text and LSP using the `mitase/cli/v2` machine contract. The command exit code remains the authority for automation; see the [CLI machine contract](../../workflows/repository/cli-machine-contract.md).

Use the [sparse authoring v3 guide](../../workflows/repository/authoring-v3.md) for multiple guarantees, Features, boundaries, lifecycle, and exact reference syntax. The checked-in [`fixtures/first-run-short`](https://github.com/ugoite/mitase/tree/main/fixtures/first-run-short) is the CI acceptance copy of this tutorial path.
