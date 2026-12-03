# Ugoite-shaped multi-runner acceptance fixture

This compact fixture exercises the repository shapes used by Ugoite without
mirroring its production repository or changing it. It combines a Cargo
workspace whose Rust test task uses nextest, Deno workspace tasks with runner
arguments, configured Vitest and Playwright projects, and three trusted checker
tasks registered in the same Mise manifest. It evaluates both the default and
browser inventory profiles: the default profile includes Rust and Vitest
discovery, while the browser profile adds Playwright and its release guarantee.

The integration test supplies one ephemeral external inventory snapshot per
profile from outside the fixture checkout. The fixture evidence generator
uses an explicit, checked-in set of native identity records and validates each
record's exact source span. It never attempts to discover tests by parsing
source text. Runner versions come from Deno imports and checker registrations
come from Mise for each configured profile. The default profile collects two
complete Vitest scopes and the Deno test scope selected by the root task. The
browser profile adds a complete Playwright scope. Mitase consumes those
identities and source locations; it does not invoke Deno, Vitest, Playwright,
nextest, or any checker.

These compact records test Mitase's external-inventory consumer contract. They
are not evidence that a runner discovered the fixture's complete test set;
release acceptance records live native collection separately. CLI negative
controls remove or downgrade the Deno collection and require Strict to fail
for the derived Deno scope.

The authoring file has one Requirement per independent product guarantee. The
additional native test identities are inventory evidence, not generated
Requirements. One active test is deliberately unclaimed, one is inactive, and
one partial-scope test is unknown so consumers can review all three states
without treating discovery as proof of a complete repository test set.
