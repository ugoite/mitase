---
title: "Release train acceptance"
description: "Release gates for immutable Mitase candidates and the v0.3 authoring cutover."
sidebar_position: 5
---

# Release train acceptance

The v0.3 release candidate is the first release built from sparse authoring v3
and the single derived proof assessment. Earlier release tags remain immutable
historical artifacts; current source, package, and candidate gates describe
the v0.3 product contract.

The release candidate workflow runs
[`check-release-acceptance.sh`](../../scripts/ci/check-release-acceptance.sh)
after `mise run ci`. This is repository release tooling. It does not add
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

## v0.3 candidate gates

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
to remove. The v0.3 release accepts this bounded overhead for exact native
identity and proof ownership. Cold filesystem-cache runs and per-source parse
counts were not collected for this v0.3.0 comparison; the later multi-runner
acceptance measurement is recorded below.

## v0.3.1 Ugoite-shaped multi-runner profile

Issue #1126 added a compact synthetic fixture with Cargo/nextest, Deno tasks,
configured Vitest and Playwright projects, and a Mise checker. It exercises the
external inventory boundary without copying Ugoite production files or running
any test tool from Mitase. A deterministic fixture collector supplied exact,
revision-bound evidence for the configured runners. The fixture intentionally
contains a partial Playwright scope, so strict `check`, graph, and PR reports
return `partial`; strict validation exits successfully with no errors. Its
five informational diagnostics are three resolved configuration conventions
and two discovered-but-unclaimed tests.

The same committed fixture and external inventory were run with baseline
`daa375d845e4a757cdbae792531f55b87f679d9c` and measured candidate
`f7ef62871647aa7a95070b9ef2774b5b3250537c`, both Linux x86_64 debug builds.
The fixture-evidence generator was subsequently tightened to require a clean
checked-out revision; it emits the same evidence records. This PR changes
acceptance fixtures and tooling, not Mitase's runtime code. The PR report used
the same no-op diff on both: a comment-only edit to
`frontend/src/save.ts`. We ran ten fresh processes per workload, alternating
baseline and candidate. p50 is the median; p95 is nearest-rank (the maximum
for ten samples). RSS is the process high-water mark sampled from `/proc`.

| Workload and metric | Baseline | Candidate |
| --- | ---: | ---: |
| `check` wall p50 / p95 | 0.0358 / 0.0446 s | 0.0360 / 0.0430 s |
| `check` RSS p50 / max | 20,196 / 20,844 KiB | 20,798 / 21,512 KiB |
| `report graph` wall p50 / p95 | 0.0377 / 0.0462 s | 0.0376 / 0.0465 s |
| `report graph` RSS p50 / max | 21,216 / 21,476 KiB | 21,570 / 22,080 KiB |
| `report pr` wall p50 / p95 | 0.0715 / 0.0791 s | 0.0748 / 0.0798 s |
| `report pr` RSS p50 / max | 20,500 / 21,000 KiB | 21,142 / 21,568 KiB |

The graph resolves five proof obligations and eight exact native test
identities across Rust (1), Deno (1), Vitest (4), and Playwright (2), plus one
trusted checker. The exact-identity statuses are four owned, two unclaimed,
one inactive, and one unknown in the partial Playwright scope. The projection
also reports one source-level test artifact without a native identity as
unknown. The external evidence has two revision snapshots, four runner scopes,
six external test records, and 14 distinct collection source/config paths.
Mitase does not expose an exact source-parse counter, so this profile reports
resolved inventory and evidence counts instead of inferring parser calls.

No material performance regression is visible in this compact fixture. Wall
p50 changes by at most 3.3 ms and peak RSS by at most 0.7 MiB; p95 differs by
less than 2 ms across all three workloads. These sub-0.08-second timings
validate the evaluation shape, not latency at Ugoite's production repository
scale. Cold filesystem cache runs were unavailable because this environment
does not permit dropping the kernel page cache. Production-scale polyglot
timing remains an adoption check on the Ugoite side; Mitase does not add a
benchmark or runner execution to routine CI.
