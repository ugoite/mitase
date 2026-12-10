---
title: "Release train acceptance"
description: "Release gates for immutable Mitase candidates on the v0.3 authoring line."
sidebar_position: 5
---

# Release train acceptance

The v0.3.1 release followed the breaking v0.3.0 release built from sparse
authoring v3 and the single derived ProofAssessment. Earlier release tags remain
immutable historical artifacts. The v0.3.2 acceptance below records the
transition to complete configured inventory profiles and multiple exact
checkers. The v0.3.3 release added native Ugoite collection acceptance and
all-profile scope reporting. The v0.3.4 candidate added strict native-test
applicability assessment and the opt-in PR regression gate. The v0.3.5
candidate adds exact Rust module discovery, validates the packaged native-test
ownership projection, and includes implementation identity changes in PR
review output. The v0.3.6 candidate adds exact native-test audit acceptance,
reports custom harness and build-script cfg limits, and checks that supporting
tests remain separate from Proof ownership. The v0.3.7 candidate recognizes
Tokio native tests in standard libtest targets without expanding macros or
executing tests.

The release candidate workflow runs
[`check-release-acceptance.sh`](../../scripts/ci/check-release-acceptance.sh)
after `mise run ci`. The v0.3.3 release closed the Deno inventory,
external-merge, and completeness-trust gaps identified in the Ugoite adoption
review. This is repository release tooling. It does not add
release, planning, execution, test-running, or mutation responsibilities to
the Mitase executable.

The candidate gate reruns the v0.3 cutover-debt audit before packaging. It
checks that retired parsers, proof evaluators, adapters, compatibility
fixtures, and authoring guides are absent from active product paths. Historical
release notes and the legacy-schema rejection fixture remain as history and
negative coverage, not as an alternate input path.

For v0.3.1, the same gate also requires the canonical graph projection to
include exact discovered native-test statuses and source provenance. The
focused inventory acceptance covers complete and partial collections,
unclaimed, unknown, inactive, and owned identities, plus advisory severity
configuration. The Ugoite-shaped fixture combines a Cargo/nextest workspace,
Deno workspace tasks, configured Vitest and Playwright projects, and a trusted
Mise checker. Its deterministic fixture collector supplies a temporary exact
inventory snapshot; Mitase does not run those tools. Partial inventory scopes
remain visible and are not treated as complete test discovery.

## v0.3.1 candidate gates

The release-grade acceptance gate checks:

- the repository's strict self-specification and representative Ugoite and
  facet-oriented workspaces;
- rejection of authoring v2 by both `check` and `validate`, with a source
  diagnostic and no migration path;
- the v3 normalization result and canonical graph, proof, and facet report
  contracts;
- the frozen architecture boundary and execution-free product contract.

The packaged binary smoke test repeats only the release-specific contracts on
the exact archive: version identity, the representative v3 workspace, v2
rejection, and machine-readable graph and proof projections. Focused semantic
matrices run in normal CI and are not duplicated in the release acceptance
script.

Candidate selection uses an exact merged source SHA. The candidate manifest
records that SHA and artifact digests. Promotion downloads the candidate by
run ID and candidate ID, verifies the same bytes, then publishes them without
rebuilding from `main` or a mutable tag. See the [release candidate identity
contract](./release-candidate-contract.md).

## v0.3.2 candidate gates

The v0.3.2 gate extends the existing v0.3 release contract without adding
required authoring fields. It evaluates every configured profile from one
canonical graph, distinguishes missing or partial external collection from a
complete inventory, and preserves separate checker identities registered in
one `mise.toml`. Exact checker task and entrypoint resolution is required
before a checker can own a Proof.

Focused CI fixtures cover deterministic duplicate obligations across IDs,
distinct independent guarantees, ownership status for discovered tests,
profile and Proof regressions, and complete/partial/unknown/inactive collection
states. The release acceptance uses a compact Ugoite-shaped multi-profile
fixture; it does not claim a full Ugoite migration, test execution, or a
production CI speedup. Recorded timings describe this fixture only.

The candidate must be built from the exact merged source SHA and pass the
repository gate, this acceptance script, packaged smoke tests on all four
supported Unix targets, and the cutover-debt audit. Promotion identifies the
candidate by workflow run ID and candidate ID and verifies the same archive
bytes before publishing. Release PR metadata changes are merged before this
candidate run so the archive version, installer default, notes, and candidate
manifest all agree.

## M5 resource profile

The pre-release profile compared Mitase baseline
`b33ceba432cfb3f14e7a8323ac51bc1142dc3d60` with the v0.3 cutover candidate
`6d94a129e856003a83abe7abe34783f78c5e2344` on the same Ugoite source snapshot
`478eb991be5c191aa343829943896a292a14f835`. Both versions used a strict
Rust-only native inventory with one `REQ-OPS-006` CLI-configuration criterion,
the exact `canonical_global_config_path` implementation, and the exact
`test_cli_req_ops_006_config_path_precedence_and_home_fallback` native test.
The PR-report run used the same no-op source-comment diff on both snapshots.
Each workload had ten warm Linux x86_64 debug runs, alternating revisions.
The reported p95 is the nearest-rank result for ten samples; p50 is the
median. The self-spec `check:repo` row is an operational before/after
comparison of each revision's own strict self-spec; those authored graphs are
not identical and should not be read as a same-input performance result.

| Workload and metric | v0.2.5 baseline | v0.3.0 candidate |
| --- | ---: | ---: |
| Ugoite `check` wall p50 / p95 | 8.737 / 9.046 s | 8.880 / 8.989 s |
| Ugoite `check` RSS p50 / max | 79,834 / 80,032 KiB | 83,382 / 83,692 KiB |
| Ugoite `report pr` wall p50 / p95 | 17.686 / 18.162 s | 18.189 / 18.579 s |
| Ugoite `report pr` RSS p50 / max | 105,596 / 105,884 KiB | 110,530 / 110,816 KiB |
| Self-spec `check:repo` wall p50 / p95 | 1.995 / 2.056 s | 2.133 / 2.259 s |
| Self-spec `check:repo` RSS p50 / max | 36,380 / 36,556 KiB | 38,908 / 39,112 KiB |

One syscall trace per workload reported `openat` / `getdents64` counts of
743 / 18 versus 771 / 18 for Ugoite `check`, 10,608 / 1,032 versus 10,665 /
1,032 for Ugoite `report pr`, and 1,103 / 1,343 versus 986 / 957 for the
self-spec `check:repo` lane. These counts do not show an additional directory
walk. Peak map sampling for Ugoite `check` showed about 2,104 KiB of added
private clean pages and 1,668 KiB of added private anonymous pages. The
Rust-only profile did not load a TypeScript inventory provider.

At p50, wall time increased by 0.14–0.50 s across the three workloads. At p95,
Ugoite `check` improved by 0.057 s, while Ugoite `report pr` increased by
0.417 s and self-spec `check:repo` increased by 0.203 s. Peak RSS increased by
2.5–4.8 MiB (4.4–7.0%). The increase is real, but the
profile and independent code review found one inventory snapshot and one
canonical proof assessment per snapshot, with no duplicate consumer evaluator
to remove. The v0.3.0 release accepted this bounded overhead for exact native
identity and proof ownership. Cold filesystem-cache runs and per-source parse
counts were not collected for this v0.3.0 comparison; the later multi-runner
acceptance measurement is recorded below.

## v0.3.1 Ugoite-shaped multi-runner profile

Issue #1126 added a compact synthetic fixture with Cargo/nextest, Deno tasks,
configured Vitest and Playwright projects, and a Mise checker. It exercises the
external inventory boundary without copying Ugoite production files or running
any test tool from Mitase. A deterministic fixture collector supplied exact,
revision-bound evidence for the configured runners. The fixture intentionally
contained a partial Playwright scope in the earlier candidate fixture. The
current candidate's normal CLI acceptance has a complete positive snapshot
and separate negative snapshots for missing, partial, and selected-only Deno
collections. It asserts that the complete profiles pass Strict and each
incomplete Deno scope fails with `MITASE-INVENTORY-002`. Resolved
configuration conventions and discovered-but-unclaimed tests remain
independent findings.

The proof projection now collapses a source-level test symbol only when its
adapter, path, and full source span match one consistent native identity. A
source symbol remains `unknown` when that match is missing or ambiguous, such
as a shared Rust test function built by multiple harnesses.

The same fixture and no-op PR diff were measured with baseline
`533a174c3a8e2fe59055857f84ffeef68556ebf5` and candidate
`ed25d17633465ccb2ab89876059cd0b35c88c3c6`, using Linux x86_64 debug builds.
The PR report used a comment-only edit to `frontend/src/save.ts`. Separate
revision-bound external inventory snapshots represented the two fixture
revisions. We ran twenty fresh processes per workload, alternating baseline
and candidate. p50 is the median; p95 is nearest-rank. RSS is the process
high-water mark sampled from `/proc`.

| Workload and metric | Baseline | Candidate |
| --- | ---: | ---: |
| `check` wall p50 / p95 | 0.0344 / 0.0433 s | 0.0344 / 0.0429 s |
| `check` RSS p50 / max | 20,776 / 21,256 KiB | 20,682 / 21,248 KiB |
| `report graph` wall p50 / p95 | 0.0370 / 0.0394 s | 0.0364 / 0.0407 s |
| `report graph` RSS p50 / max | 21,602 / 21,772 KiB | 21,588 / 21,768 KiB |
| `report pr` wall p50 / p95 | 0.0710 / 0.0840 s | 0.0698 / 0.0803 s |
| `report pr` RSS p50 / max | 21,200 / 21,376 KiB | 21,306 / 21,572 KiB |

The baseline graph contains nine native-test rows, including one source-level
Rust row without an identity. The candidate contains eight exact identities
across Rust (1), Deno (1), Vitest (4), and Playwright (2), plus one trusted
checker; all five Proof obligations remain. The exact-identity statuses are
four owned, two unclaimed, one inactive, and one unknown in the partial
Playwright scope. The external evidence has two revision snapshots, four
runner scopes, six external test records, and 14 distinct collection
source/config paths. Mitase does not expose an exact source-parse counter, so
this profile reports resolved inventory and evidence counts instead of
inferring parser calls.

No material regression is visible in this compact fixture. Wall p50 is
unchanged or improves by up to 1.2 ms. At p95, `report pr` improves by 3.7 ms,
while the largest increase is 1.3 ms. Peak RSS changes by less than 0.2 MiB.
These sub-0.09-second timings validate this fixture, not latency at Ugoite's
production repository
scale. Cold filesystem cache runs were unavailable because this environment
does not permit dropping the kernel page cache. Production-scale polyglot
timing remains an adoption check on the Ugoite side; Mitase does not add a
benchmark or runner execution to routine CI.

## v0.3.2 multi-profile and checker acceptance

The release acceptance fixture evaluates two distinct inventory profiles
from one authored graph. `default` uses Cargo/Rust plus the two configured
Vitest scopes and is complete. `browser` uses the shared TypeScript inventory
plus Playwright and is partial because one Playwright collection is
deliberately partial. Profile-specific Rust, browser, and checker guarantees
are validated only in their declared profiles. The fixture supplies one
revision-bound external snapshot per profile and preserves three different
checker identities registered in the same `mise.toml`. It also projects exact
native-test ownership without creating one Requirement per test. Mitase does
not invoke Cargo, Deno, Vitest, Playwright, Mise, or any checker.

The performance profile compares baseline
`927f4c0105cc46bd225f9abe0fd30ab2881650cc` with all-profile candidate
`1d7442870580f80806d15ae53a3ce9384e292449` on the same synthetic two-profile
fixture and repository revisions. Both use the same default-profile
requirements, sources, runner snapshots, and comment-only PR diff. The
candidate evaluates the browser profile and Playwright collection as
additional work. Browser-only Requirements are omitted from this comparison
fixture because the baseline validates only the active profile and cannot
resolve their browser-only targets. The comparison therefore measures the
cost of evaluating an additional profile over shared guarantees; it is not a
same-semantics before/after comparison for browser obligations.

Each workload had twenty fresh Linux x86_64 debug processes. Baseline and
candidate runs alternated; wall time used a monotonic clock, RSS used each
child process's `ru_maxrss`, p50 is the median, and p95 is nearest-rank. The PR
report used the same comment-only edit to `frontend/src/save.ts` and separate
revision-bound inventory snapshots for base and head.

| Workload and metric | #1156 baseline | #1158 candidate |
| --- | ---: | ---: |
| `check` wall p50 / p95 | 39.085 / 52.351 ms | 49.776 / 70.061 ms |
| `check` RSS p50 / max | 22,110 / 22,448 KiB | 22,114 / 22,684 KiB |
| `report pr` wall p50 / p95 | 80.271 / 93.253 ms | 108.822 / 125.573 ms |
| `report pr` RSS p50 / max | 22,240 / 22,576 KiB | 22,988 / 23,188 KiB |

The full acceptance fixture, including all seven current Requirements, three
checker owners, and both configured profiles, was also run with the candidate
for twenty fresh processes per workload:

| Workload and metric | #1158 full acceptance fixture |
| --- | ---: |
| `check` wall p50 / p95 | 46.997 / 50.519 ms |
| `check` RSS p50 / max | 22,226 / 22,696 KiB |
| `report pr` wall p50 / p95 | 100.235 / 111.474 ms |
| `report pr` RSS p50 / max | 22,832 / 23,328 KiB |

The candidate-only measurement describes the Ugoite-shaped fixture; the
baseline comparison shows the bounded cost of a second profile and its extra
runner scope. Neither profile has production Ugoite's graph size, so these
numbers validate multi-profile behavior and resource scaling on the fixture,
not whole-repository Ugoite latency. Cold filesystem-cache runs and source
parse counters were unavailable. Mitase does not add these measurements to
routine CI or claim a Ugoite CI speedup.

The official graph output size was also compared for the same authored
multi-profile fixture and the same external inventory. The v0.3.2 release
binary (`25c986fc2fce255ec8cbb445f4d4599ef4116929`) emitted only its active
profile, while the all-profile candidate (`d94b8c2d45f1b43f5509bac6c5159fabfb4f0593`)
included both `default` and `browser` assessment projections. Both outputs
contain the same 12 graph items; the candidate reports the browser inventory
as partial instead of presenting only the active default profile as complete.

| Graph projection | Output bytes | Profiles | Inventory status |
| --- | ---: | --- | --- |
| v0.3.2 release | 76,915 | active profile only | complete |
| all-profile candidate | 130,470 | `default`, `browser` | partial |

The additional 53,555 bytes (69.6%) are the second profile's assessment and
collection state, not duplicated authored graph items. This is an output-size
observation, not a runtime regression measurement. The candidate comparison
predates the native duplicate-label line qualifier added for the live Ugoite
collection probe; that fixture has no duplicate native labels, so the
qualifier does not change its graph projection. The captured outputs are
generated JSON streams and are not checked in. Their SHA-256 digests were
`7e837d77672cd150043ec0403a4b6a8976f17c1bf275f454671691488d5185e2` for the
all-profile candidate and
`9da173f07b0d109a971622fac90306870136db615947293380a22d964425380b` for the
v0.3.2 release output.

## v0.3.3 live Ugoite runner collection probe

On 2026-12-02, native collection was checked against clean Ugoite revision
`478eb991be5c191aa343829943896a292a14f835`, without changing its checkout.
Using Deno 2.9.8, the official Vitest JSON list contained 1,407 frontend tests
and 8 Docsite tests. The official Playwright `test --list --reporter=json`
reported 173 E2E declarations without running their bodies. Cargo Nextest 0.9.143
listed all 55 `ugoite-core` test identities without running them. The root Deno
tool tests were run and passed: 174 passed, 0 failed. These commands exercise
the existing runner configuration and dynamic test names rather than a Mitase
source parser.

Each retained gzip capture has a SHA-256 digest in the manifest; the
normalizer checks the digest of the compressed bytes before parsing it. The
original runner output streams are not retained, so these are not hashes of
the original raw output bytes.

| Retained capture | Compressed capture SHA-256 |
| --- | --- |
| Frontend Vitest JSON list | `63316f27f33d0c41ca60d3a902736e9cbbccdfd030da378ae128c9f2257d5d4f` |
| Docsite Vitest JSON list | `03e67c9286ddeb2244bd302d8df230aaf58470f6c244008e945b79886c11c6ff` |
| Playwright JSON list | `18b1e9b695517ded2400a670fa574c45de3cbe1318514274e4da2f709c0b8f27` |
| Nextest JSON list (`ugoite-core`) | `998ccea97146a3c58afab2280cc4a57e5334b989823f9314ef6eb9ef5ae4a828` |
| Deno tools JUnit report | `d502cf03990110a28d35641344ea0fefded4a8a85824a2e18e8229c913d03473` |

This is a runner collection probe, not a full Ugoite migration or strict
workspace acceptance: that revision still uses the pre-v3 authoring config.
The release fixture separately checks that Mitase consumes per-profile
external inventory, reports profile-specific Proof state, and keeps the
result independent of `active_profile`. The checked-in compact fixture uses
explicit identity records and validates their source spans; it does not infer
test names from source text and does not claim native collection by itself.
Production Ugoite adoption must pass its own complete profile inventory and
CI execution-result checks after its authoring migration. This probe did not
list every Rust package or execute the Vitest, Playwright, or Nextest test
bodies; the native listing and `ugoite-core` package sample are not a
substitute for those adoption checks.

For v0.3.3 acceptance, parsed runner outputs are retained as compressed,
repository-relative captures with a manifest pinning the Ugoite revision,
runner versions, collection scopes, and source/configuration digests. The
release acceptance script normalizes the
captures and runs negative controls that remove a declaration, replace one
identity without changing the count, and introduce an unrepresented Playwright
project. On the clean pinned checkout, a focused Mitase Inventory adapter
recollected the Rust source identities with Cargo metadata and resolved the
normalized external inventory against all listed source/configuration bytes:
1,407 frontend Vitest, 8 Docsite Vitest, 173 Playwright, and 174 Deno test
declarations resolved through four external runner scopes. The 55 Nextest
identities were matched one-to-one to Mitase's native Rust Inventory and are
not duplicated as external Rust records. Deno reports 174 passing tool tests;
this required running those test bodies because the selected Deno task does not
provide a collection-only listing. Vitest, Playwright, and Nextest listings do
not execute their test bodies. This establishes native identity and source
resolution for the pinned runner scopes, not a complete Ugoite specification
migration, runtime test success for every suite, or a production CI speedup.

The normalizer and focused Inventory adapter can be rerun from the repository
root with a clean checkout at the pinned revision. Set `UGOITE_CHECKOUT` to
that checkout, `RUST_INDEX` and `NORMALIZED_INVENTORY` to temporary output
paths, then run:

```sh
cargo run --quiet \
  --manifest-path scripts/acceptance/ugoite-native-inventory/Cargo.toml \
  -- --workspace "$UGOITE_CHECKOUT" \
  --output "$RUST_INDEX"
python3 scripts/acceptance/normalize-ugoite-native-inventory.py \
  --workspace "$UGOITE_CHECKOUT" \
  --rust-index "$RUST_INDEX" \
  --negative-controls \
  --output "$NORMALIZED_INVENTORY"
cargo run --quiet \
  --manifest-path scripts/acceptance/ugoite-native-inventory/Cargo.toml \
  -- --workspace "$UGOITE_CHECKOUT" \
  --inventory "$NORMALIZED_INVENTORY"
```

The helper resolves four external JS/TS runner scopes. Frontend Vitest,
Docsite Vitest, and Playwright are full collections. The Deno `tools` scope is
`SelectedOnly` because its existing task provides no collection-only mode and
the 174 test bodies were run to obtain JUnit identities. The helper accepts
exactly this one selected-only Deno scope and rejects missing, partial,
unknown, or any unexpected selected-only scope. The 55 Nextest declarations
are cross-checked against native Rust Inventory and are not added as external
Rust records. This bounded probe establishes exact identities only for these
declared scopes; it does not claim complete discovery across all Ugoite tests
or profiles.

The focused inventory-resolution adapter was then run in ten fresh processes
against that same clean checkout and normalized inventory on Linux x86_64 with
warm filesystem cache. Each process reran `cargo metadata --no-deps`, native
Rust inventory discovery for the selected `ugoite-core` package, and external
snapshot validation/resolution over 1,762 JS/TS/Deno declarations and 55 Rust
declarations. Wall time was measured around the process; RSS is the maximum
child high-water mark across the ten samples.

| Workload | Runs | Wall p50 | Wall p95 (nearest rank) | Maximum RSS |
| --- | ---: | ---: | ---: | ---: |
| Native inventory discovery and exact external resolution | 10 | 0.575 s | 0.690 s | 28,780 KiB |

This measures inventory resolution only. It does not include a migrated
Ugoite semantic graph, a full Mitase `check`, cold cache, test-body execution,
or a before/after baseline, so it is not evidence of end-to-end latency or a
CI speedup. The complete Ugoite adoption check remains a Ugoite-side gate.

## v0.3.3 candidate gates

The v0.3.3 candidate must pass `mise run ci`, the release-line acceptance
script, and the cutover-debt audit on the exact merged source revision. The
release-line gate checks the self-specification under Strict, canonical
Proof/Contract boundaries, Deno scope discovery through the ordinary CLI,
incomplete inventory severity, preservation of explicit marker artifacts
when external evidence is present, all-profile graph projection, PR scope
regressions, and package smoke. Its multi-runner snapshot proves declared
identity, selection, and input-digest facts. `complete` remains an assertion
made by the repository's native collector; its correctness belongs to the
collector and CI, not to a second test ledger or an execution engine in
Mitase. The gate rejects the pre-v3 authoring input and does not retain an
alternate parser or machine-report reader.

The bounded Ugoite collection probe above is part of the candidate evidence.
It consumes captured outputs from native Vitest, Playwright, Nextest, and Deno
collection/reporting commands, cross-checks the converted identities against
source spans and native Rust discovery, and runs negative controls for omitted
identities, replaced identities, missing Playwright projects, and Deno scope
states that would otherwise be incomplete. The evidence is scoped to the
pinned Ugoite revision and explicitly records that Deno test
bodies ran to produce the selected test identities. It is not a full Ugoite
specification migration, execution result for all suites, or CI performance
claim.

Release publishing remains separate from candidate validation. Build the four
Unix archives from the exact merged SHA, verify native package smoke and the
candidate manifest, then publish those same bytes using the recorded run ID
and candidate ID. Never rebuild from the release tag or overwrite a published
tag or archive.

## v0.3.4 candidate gates

The v0.3.4 release keeps sparse authoring v3, the existing Proof model, and
the shared profile evaluation. It adds no authoring fields, migration reader,
test execution path, or parallel evaluator. Candidate acceptance includes the
v0.3.3 collection and scope controls plus these end-to-end CLI checks:

- A complete two-profile Ugoite-shaped snapshot passes through the public
  `mitase check` command. Its Docsite Vitest owner is based on the exact
  eight-test collection captured from Ugoite commit
  `478eb991be5c191aa343829943896a292a14f835`; the fixture's Docsite source,
  test, and runner inputs are byte-for-byte pinned. The CLI projection must
  show that exact identity as `active` and `owned`.
- An otherwise unowned Vitest identity whose applicability is changed to
  `unknown` makes Strict fail with `MITASE-TEST-002`. It is not mislabeled as a
  proven unclaimed test. This check uses the normal CLI and the same inventory
  snapshot format used by the positive fixture.
- A complete base/head comparison that removes a current Proof owner fails
  `mitase report pr --gate` with a proven regression. Making one required base
  Playwright scope partial changes the gate result to `incomplete`; it cannot
  pass by treating an unobserved identity as absent.
- The installed CLI contract, release notes, installer default, mock package
  registry, and package smoke fixtures all identify v0.3.4. The candidate
  runs the v0.3 cutover-debt audit before packaging and verifies every archive
  on its native runner.

The runner capture proves exact collection identity and declared
applicability for its pinned input scope. It does not prove that any test body
ran or passed. The PR gate compares declared relationships and evidence
completeness; it is not a test result or release policy by itself. A consuming
CI workflow must choose to invoke the opt-in gate. Ugoite remains responsible
for matching its CI execution results to the graph and for the full migration.
The recorded native collection timings remain inventory-resolution
measurements, not a claim of end-to-end Ugoite or CI speedup.

## v0.3.5 candidate gates

The v0.3.5 release retains sparse authoring v3 and the existing Proof model.
It adds no compatibility reader, migration path, authored per-test ledger, or
test execution responsibility. Candidate acceptance includes all v0.3.4
gates plus these checks:

- Rust test inventory follows active declarations from Cargo targets through
  nested and inline modules, `#[path]`, and resolvable feature conditions.
  Regression fixtures compare the resulting fully qualified identities and
  harnesses with Cargo's test listing. Missing, ambiguous, cyclic, unreadable,
  or unparseable active declarations cannot produce a complete inventory;
  the affected Rust inventory becomes unavailable and Strict fails.
- Feature conditions include package defaults and transitive feature
  activation. Explicit inventory exclusions remain excluded; known-inactive
  declarations remain visible with inactive status rather than being selected
  as active tests. Inventory collection reads repository sources and Cargo
  target metadata; Mitase does not run Cargo tests or evaluate test outcomes.
- The native package smoke requires a nonempty `proofs.native_tests` example
  with a valid exact identity, ownership status consistent with its Proof
  references, and source path and span provenance. Malformed, missing, or
  inconsistent rows fail the smoke on the packaged executable.
- When the PR gate reports an implementation identity replacement, its
  Markdown includes the added and removed exact identities for the matching
  Criterion and profile. Unchanged identities remain omitted, and the
  structured report and gate decision keep their existing contracts.
- Workspace package metadata, lockfile, installer default, package registry
  fixture, release notes, and acceptance contract identify v0.3.5. The
  candidate builds and smoke-tests all four supported Unix archives from the
  exact source SHA; the separate publish workflow promotes those same verified
  archive bytes.

The Rust inventory does not infer custom test harness representations or
`cfg` values generated by build scripts. These separate static-analysis
questions remain tracked in [#1192](https://github.com/ugoite/mitase/issues/1192)
and [#1193](https://github.com/ugoite/mitase/issues/1193). They do not make the
supported target and declaration forms above appear complete when unresolved.

## v0.3.6 candidate gates

The v0.3.6 release retains sparse authoring v3, the single-owner Proof model,
and the static inventory boundary. It adds no compatibility adapter for the
pre-v1 report contracts and no migration path. Candidate acceptance includes
the earlier v0.3 gates plus these checks:

- `MITASE-TEST-001:error` accepts test A as the primary Proof owner and test B
  as exact supporting evidence in the configured audit manifest. The graph
  preserves B as unclaimed with no Proof reference while projecting its audit
  group and role.
- The packaged smoke adds active test C to a temporary copy of the fixture.
  The exact archive must report C's `MITASE-TEST-001:error` with its exact
  identity and source path. It does not execute A, B, or C.
- The same A/B success and C failure are checked on all four native archive
  targets. The release acceptance also runs the focused check against the
  locally built executable.
- Native-test audit assignments remain review metadata. They do not create
  Proof owners, obligations, inventory completeness, runner scope, or test
  results. Exact identities and profile applicability remain required.
- Standard Rust targets resolve Cargo features and built-in target cfg values.
  Custom or unreadable test harnesses and unresolved build-script cfg values
  retain incomplete inventory when they could change test reachability or
  identity. Mitase does not run Cargo tests, build scripts, or custom
  harnesses.
- ADR 0013 records custom Cargo harness treatment and ADR 0014 records static
  Rust cfg reachability. The release notes, workspace versions, lockfile,
  installer default, registry fixture, and candidate contract identify
  v0.3.6.

The native-test audit fixture is repository release tooling. It validates the
product's static graph and diagnostics without adding test execution or
repository tooling capabilities to Mitase.

## v0.3.7 candidate gates

The v0.3.7 release retains the v0.3.6 authoring, Proof ownership, audit, and
static inventory contracts. Candidate acceptance adds the Tokio native-test
fixture:

- A sparse v3 Requirement resolves `src/lib.rs#test=tests::tokio_add` from a
  standard Cargo libtest target containing `#[tokio::test]`.
- The graph reports one exact Rust identity, one owned Proof, and a complete
  inventory profile. The fixture sets `MITASE-TEST-001:error`, so omission of
  the Tokio identity fails the release check.
- The same exact identity and scope checks run against each packaged archive
  on its native Unix target.
- A custom harness remains partial and does not receive guessed test
  identities. Unknown cfg conditions remain subject to ADR 0014.
- Release smoke inspects source and Cargo metadata only. It does not invoke
  Cargo tests, expand the Tokio macro, or execute the fixture test body.

ADR 0015 records the exact supported attribute and the continued static
inventory boundary. The workspace version, lockfile, installer default,
registry fixture, release notes, and candidate contract identify v0.3.7.
