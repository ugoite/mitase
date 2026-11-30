# Troubleshooting

## Authoring source rejected

Active specification documents use typed root collections such as `requirements`, `features`, `policies`, and `philosophies`. The workspace selects `mitase/authoring/v3`; individual documents do not carry schema, kind, namespace, or category fields. A v0.2 source is rejected with an authoring diagnostic. Rewrite only the independent intent and relationships that remain necessary under the [sparse authoring v3 guide](./authoring-v3.md).

## Exact reference does not resolve

Use a workspace-relative path and, where needed, an exact selector such as `#symbol=save_once` or `#test=tests::save_is_idempotent`. Confirm the artifact is active under the effective inventory configuration. Mitase does not infer identity from filenames, matching names, or directory layout.

## Current Requirement has no implementation

A current Criterion is an obligation even when no test is declared. Link an exact implementation reference with `implements`. In Standard this gap is a warning; Strict makes it an error.

## Current Criterion has no Proof owner

Every current Criterion derives one implicit proof obligation. Link one exact native test with `verifies`, or an exact registered checker such as `mise.toml#check=check:wasm:parity` when it independently checks the obligation. If an existing dynamic runner configuration prevents static test discovery, supply a current [external test inventory](../../project/external-test-inventory.md) through `MITASE_TEST_INVENTORY`. Runner commands and test execution results belong to external repository tooling.

## Generated target is rejected

A generated target must declare its exact source targets using the target detail form and `generated_from`. Each generated output needs its own source relation.
