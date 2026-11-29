# Existing repository

Adopt Mitase one capability at a time. Start with one independent promise,
connect it to exact implementation and verification references, and let
Mitase derive the Criterion, bindings, Proof obligation, and reverse links.

Mitase interprets repository-owned meaning and validates its exact relations.
Planning, implementation, test execution, review, and delivery remain with
external repository tooling.

## 1. Initialize, then inspect discovery

```bash
mitase init .
mitase config effective .
```

`init` creates only the minimal `mitase.yaml` and spec-root marker. Repository
conventions resolve the standard spec root, excludes, inventory providers,
and validation defaults. Add configuration only when a nonstandard boundary
or provider cannot be derived. Readiness is an optional maturity view; it does
not select which Proof obligations validation checks.

## 2. Connect one implemented capability

Write a sparse Requirement with its independent statement and exact links:

```yaml
requirements:
  REQ-ACCOUNT-001:
    statement: Repeating an account lookup returns the same account.
    implements: crates/account/src/lookup.rs#symbol=lookup
    verifies: crates/account/tests/lookup.rs#test=repeated_lookup_returns_same_account
```

This declares the meaning and its implementation and proof-owner relations
once. A single statement derives one default Criterion. That Criterion creates
one Proof obligation even if `verifies` is omitted. Strict validation requires
an exact implementation and one eligible native test or trusted checker owner.
Use explicit Criteria to separate independently refutable guarantees. Create a
Feature only when an independent responsibility or shared boundary needs to be
named.

Planned items are catalog context and do not satisfy current obligations. Do
not mark an unfinished current promise as planned to make validation pass.
Once the implementation and owner are ready, run:

```bash
mitase validate workspace .
mitase check .
```

## 3. Raise maturity deliberately

Readiness reports inventory and maturity over the same canonical graph and
Proof assessment:

```bash
mitase readiness report . --format json
```

Use a repository-wide readiness target only when the additional maturity floor
has independent value for the whole current specification. Readiness cannot
hide an unimplemented or unowned current obligation; `strict` checks them all.

## 4. Expand without duplicating inventory

Add the next independent promise and exact references. Inventory already
discovers supported symbols and tests, so author public behavior and ownership
boundaries rather than a catalog of every symbol, helper, reverse link, runner
command, or test case. Use exact refs for relationships; do not infer them from
names or directories.

The examples show Rust, TypeScript, polyglot, and fallback adapters. Native
test ownership is limited to identities that the configured inventory and
harness metadata can establish. A path to a test file or a source marker alone
is not proof. Mitase reports structural relationships; CI remains responsible
for executing tests and checking their results.
