# Ugoite-shaped multi-runner acceptance fixture

This compact fixture exercises the repository shapes used by Ugoite without
mirroring its production repository or changing it. It combines a Cargo
workspace whose Rust test task uses nextest, Deno workspace tasks with runner
arguments, configured Vitest and Playwright projects, and two trusted checker
tasks registered in the same Mise manifest.

The integration test supplies an ephemeral external inventory snapshot from
outside the fixture checkout. The fixture evidence generator reads native test
names and source lines from the test files, runner versions from Deno imports,
and both checker tasks from Mise. It models complete Vitest and Playwright
collections plus a partial Playwright collection. Mitase consumes those exact
identities and source locations; it does not invoke Deno, Vitest, Playwright,
nextest, or either checker.

The authoring file has one Requirement per independent product guarantee. The
additional native test identities are inventory evidence, not generated
Requirements. One active test is deliberately unclaimed, one is inactive, and
one partial-scope test is unknown so consumers can review all three states
without treating discovery as proof of a complete repository test set.
