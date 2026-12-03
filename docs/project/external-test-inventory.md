---
title: "External test inventory"
description: "The snapshot contract for exact tests and trusted repository checkers."
sidebar_position: 8
---

# External test inventory

Mitase resolves ordinary native tests from repository inventory. When an
existing runner selects tests dynamically or its configuration cannot be
resolved statically, repository tooling can provide an external snapshot
through `MITASE_TEST_INVENTORY`. The snapshot supplies exact declarations and
selection facts; it does not supply test results, commands, assertions, or
specification relations. Mitase validates the snapshot and never invokes the
runner or checker that produced it.

The file is ephemeral evidence and must be stored outside the repository
checkout. A missing variable means no external inventory. A supplied file is
read with a 32 MiB limit and an invalid or stale snapshot is an error; it does
not silently weaken strict validation.

## Snapshot contract

The file is UTF-8 JSON with schema `mitase/test-inventory/v2` and one or more
repository snapshots. Each snapshot has:

| Field | Meaning |
| --- | --- |
| `revision` | Full 40- or 64-character Git object ID from which the external collector read repository state. |
| `profile` | Mitase inventory profile ID. |
| `fingerprint` | `sha256:` digest over all source/config input paths and file digests in the snapshot. |
| `collections` | Test declarations grouped by runner configuration scope, provider, and repository-relative collection root. |
| `checkers` | Optional exact checker registrations collected from repository tooling. |

Every file record contains a repository-relative `path` and a content digest
formatted as `sha256:<64 hexadecimal digits>`. Test collections distinguish
`source_files` (files from which the runner collected tests) from `inputs`
(manifests and configuration that affect selection). Every test record names
the exact file, native test name, optional suite/project/harness identity,
one-based source line span, and applicability (`active`, `inactive`, or
`unknown`). `complete` means the collector asserts that its listing contains
every applicable test from the declared test source files; `partial` records
can be inspected but cannot own a Proof. Each collection names `scope`, the
runner configuration whose discovery it describes, and `root` (`null` means
the repository root). `selection: full` declares collection of the entire
runner scope; `selected` says the collector selected a subset. A test
collection must include its `scope` file among hashed `inputs`, and each
declared test source file must sit under its collection root. Exact active
identities from a selected collection can own a Proof, but the runner scope is
reported as `selected-only`, never complete.

When one runner reports the same native name and suite more than once in a
source file, distinct one-based declaration start lines preserve each
declaration. Mitase adds a
deterministic declaration-order suffix to the internal identity only for those
collisions, so moving the declarations without changing their order does not
change their semantic identities. An authoring reference can use
`&line=<start>` to select one exact declaration from the runner output. The
line is a locator, not a way to infer collection completeness or test
applicability. Two duplicate labels reported at the same start line cannot be
distinguished by this selector and fail as ambiguous rather than receiving
separate identities.

The fingerprint is computed by sorting the snapshot's unique file records by
repository path, then hashing each path length as an unsigned 64-bit
big-endian integer, the UTF-8 path bytes, and the ASCII `sha256:` digest bytes.
The resulting SHA-256 is also formatted with the `sha256:` prefix. Repeated
paths with differing digests are rejected. At resolution time Mitase checks
the current bytes, workspace boundary, excludes, and revision. This binds the
snapshot to its declared inputs; it does not prove that the collector omitted
no applicable source file or test. `complete` is an explicit trust assertion
from the repository's native collector for the declared scope and selection.
Mitase derives the required runner scopes from repository configuration, then
compares those scopes with the collector's reported collections and exact
identities. A missing collection cannot declare itself complete. A dishonest
or defective collector can still falsely label an incomplete collection as
complete; validating that assertion belongs to the collector and the CI
workflow that runs it.

Mitase derives configured Vitest and Playwright scopes from their discovered
configuration files, and Deno test scopes from direct `deno test` tasks in
discovered `deno.json` and `deno.jsonc` manifests. For Deno tasks with explicit
file or glob arguments, the scope root is derived from their shared selected
directory. Tasks with shell expansion, unknown options, or no statically
bounded selection require the manifest root; an unparseable direct `deno test`
task is never treated as if no Deno scope exists. `report graph` reports each scope as `complete`,
`selected-only`, `partial`, `missing`, or `unknown`. No inventory is
`missing`, not complete. These states describe discovery coverage only; an
exact active identity can still be usable from a selected collection.
Inventory status does not state whether tests were run or passed; execution
and pass/fail remain external CI results.

For base/head reports, one file can hold snapshots for both revisions. The
report resolves each against its own checkout and rejects a missing or stale
side. An inventory file is not committed with source: CI should create it in
its temporary workspace and set `MITASE_TEST_INVENTORY` for the Mitase process.

## External checker registrations

The `mise` collection records exact checks that are already registered in the
repository's `mise.toml`. Each entry includes an exact registered task and a
source symbol that implements the check. The source symbol must resolve to
exactly one active artifact; a digest is not an identity proof. Multiple
checker tasks in one manifest remain distinct artifact identities.
`mise.toml` and the entrypoint source are hashed inputs. This
allows authoring to refer to `mise.toml#check=<exact task name>` as a Proof
owner without copying a shell command or its arguments into Mitase authoring.
Mitase checks the identity and source binding; the external CI workflow owns
execution and its result.

The task-to-entrypoint relation is not evidence that the task enforces every
Criterion that references it. A task that only orchestrates the full CI suite
or launches other tests is not a direct checker for each product guarantee.
Use a checker as a Proof owner only when its exact source entrypoint directly
checks that linked guarantee; broad orchestration and test execution remain
external CI responsibilities.

The snapshot must not contain command strings, environment values, credentials,
test outputs, assertions, or arbitrary task arguments. Collectors should emit
only exact identities, source/configuration digests, locations, and static
applicability. They remain repository tooling and are not part of the Mitase
product.

## Collection guidance

- Use the runner's own collection or listing interface for exact test names,
  suites, projects, and source locations. Do not infer identity from filenames
  or test titles alone.
- Include every runner configuration and manifest that controls selection in
  `inputs`; include every declared test file in `source_files`.
- Mark a collection `partial` when discovery omits dynamic or otherwise
  unresolved tests. Do not label an uncertain test active.
- Use `unknown` applicability when a test is discovered but the collector
  cannot establish whether it participates in the selected profile.
- Keep the generated file outside the checkout and regenerate it whenever the
  revision or any listed source/configuration input changes.
- Do not add a Mitase-specific runner, static config mirror, test list, or
  exception to the repository manifest. Reuse the repository's existing
  collection interface and provider metadata.
