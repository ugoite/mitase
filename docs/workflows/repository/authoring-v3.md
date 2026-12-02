---
title: Sparse authoring v3
---

Mitase authoring v3 is the only active source format. YAML collection keys select the concept; each collection maps stable IDs to the smallest independent meaning and exact repository references. The semantic graph and reverse indexes are derived views, not additional files to maintain.

```yaml
requirements:
  REQ-SAVE-001:
    statement: Retrying the same save request does not add another history entry.
    implements: crates/store/src/save.rs#symbol=save_once
    verifies: crates/store/src/save.rs#test=tests::save_is_idempotent
```

A single statement derives its default Criterion. Mitase derives the artifact relationship and the implicit proof obligation from those exact references. There is no per-document `schema`, `kind`, `namespace`, `category`, priority, binding ID, runner command, or repeated coverage list.

When one Requirement contains independent guarantees, name them once:

```yaml
requirements:
  REQ-SAVE-001:
    criteria:
      retry:
        statement: Retrying a save does not add another history entry.
        implements: crates/store/src/save.rs#symbol=save_once
        verifies: crates/store/src/save.rs#test=tests::save_is_idempotent
      resume:
        statement: A user can resume a save after a lost response.
        implements: frontend/src/save.ts#symbol=resume_save
        verifies: e2e/save.test.ts#test=recovers_after_lost_response
```

Use a Feature only when it has an independent responsibility shared across artifacts, such as a boundary or public contract. Exact target aliases are optional and let a Requirement refer to a target without repeating its path:

```yaml
features:
  FEAT-SAVE-001:
    targets:
      commit: crates/store/src/save.rs#symbol=save_once
      recover: frontend/src/save.ts#symbol=resume_save
requirements:
  REQ-SAVE-001:
    criteria:
      retry:
        statement: Retrying a save does not add another history entry.
        implements: spec:FEAT-SAVE-001#target.commit
        verifies: crates/store/src/save.rs#test=tests::save_is_idempotent
```

A target can be a path or an exact selector (`symbol`, `test`, `heading`, `operation`, `pointer`, or `marker`). Reserved characters in selector values use percent encoding. Paths are workspace-relative and cannot escape the repository. Extensions and selectors select the inventory adapter; duplicate or ambiguous identities fail closed.

Native test selectors normally need only the runner-reported name. Add `&line=<one-based-line>` only when a runner assigns the same native name to multiple declarations in the same file and suite. The line comes from the runner's collected source location and resolves one declaration only when each duplicate has a distinct start line; duplicates at the same start line remain ambiguous. A line locator does not prove that the test applies or ran.

`implements` and `verifies` accept one exact reference or a non-empty list. Omitting either means that relationship is undeclared; names, directories, and test bodies are not used to guess it. `status: planned` is explicit and does not satisfy a current obligation. A target can use a detail mapping when it needs `lifecycle: absent` or an exact `generated_from` relation.

Feature `facets` group aliases for projections. They do not create contract obligations. Declare `contracts` only when the boundary contract has independent participants or guarantees. Declare `owns` only for a real ownership boundary that inventory cannot safely derive.

Use `mitase normalize <file> --stdout` to inspect the derived semantic graph. The output is read-only and is not accepted as authoring input. `mitase config effective .` shows repository defaults and their sources; do not copy derived values back into configuration.
