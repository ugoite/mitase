# Tokio native-test inventory release fixture

This fixture verifies that a standard Cargo libtest target exposes the exact
identity of a `#[tokio::test]` declaration and resolves it as a sparse v3
verification target. Mitase inspects the declared source and Cargo metadata;
the fixture's test body is not executed by validation or release smoke tests.
