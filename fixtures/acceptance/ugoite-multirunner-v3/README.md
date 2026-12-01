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
reads native test names and source lines from the test files, runner versions
from Deno imports, and all three checker tasks from Mise for each configured
profile. The default profile collects two complete Vitest scopes. The browser
profile adds complete and partial Playwright scopes. Mitase consumes those
exact identities and source locations; it does not invoke Deno, Vitest,
Playwright, nextest, or any checker.

The authoring file has one Requirement per independent product guarantee. The
additional native test identities are inventory evidence, not generated
Requirements. One active test is deliberately unclaimed, one is inactive, and
one partial-scope test is unknown so consumers can review all three states
without treating discovery as proof of a complete repository test set.
