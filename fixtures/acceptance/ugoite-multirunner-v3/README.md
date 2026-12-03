# Ugoite-shaped multi-runner acceptance fixture

This compact fixture exercises the repository shapes used by Ugoite without
mirroring its production repository or changing it. It combines a Cargo
workspace whose Rust test task uses nextest, Deno workspace tasks with runner
arguments, configured Vitest and Playwright projects, and three trusted checker
tasks registered in the same Mise manifest. It evaluates both the default and
browser inventory profiles: the default profile includes Rust and Vitest
discovery, while the browser profile adds Playwright and its release guarantee.

The integration test supplies one ephemeral external inventory snapshot per
profile from outside the fixture checkout. The frontend and runner inventory
records are compact synthetic evidence. The docsite files are copied
byte-for-byte from Ugoite commit `6b6cb4e174f27889587c177a7bc65337aaa59b1d`.
The captured eight-test Vitest list came from the earlier pinned Ugoite
snapshot `478eb991be5c191aa343829943896a292a14f835`; its docsite config and
test-source digests match the files at `6b6cb4e`. Vitest's native collection
list omits skipped tasks. One link-rewrite guarantee is resolved as a Proof
Owner through the normal Strict CLI check; the other cases remain unclaimed
review signals without Requirements. Runner versions come from Deno imports
and checker registrations come from Mise. Mitase consumes their identities
and source locations; it does not invoke Deno, Vitest, Playwright, nextest, or
any checker.

The docsite capture is digest-bound to the unchanged runner inputs and test
source at both cited Ugoite revisions. Other compact records test Mitase's
external-inventory consumer contract and do not claim native discovery. CLI
negative controls remove or downgrade the Deno collection and require Strict
to fail for the derived Deno scope.

The authoring file has one Requirement per independent product guarantee. The
additional native test identities are inventory evidence, not generated
Requirements. One active test is deliberately unclaimed, one is inactive, and
one partial-scope test is unknown so consumers can review all three states
without treating discovery as proof of a complete repository test set.
