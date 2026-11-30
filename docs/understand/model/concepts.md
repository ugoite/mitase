# Concepts

The active Mitase model is a persistent specification graph. It describes the
conditions a repository must satisfy and the artifacts that carry the
responsibility or proof. It does not own a work queue or an execution session.

Core ideas:

- Requirements state observable behavior or contracts.
- Criteria make each Requirement independently verifiable.
- Features are implementation responsibilities, not execution jobs.
- Bindings connect Features to exact Artifact targets.
- Proof obligations are derived from current Criteria and structural
  boundaries, with one exact verification owner per obligation.
- Reverse relationships are derived by `SpecIndex` rather than persisted twice.

See the [domain glossary](./domain-glossary.md) for the complete vocabulary and
the [architecture](./architecture.md) for resolution and validation rules.

## Philosophy

The durable ideal that should survive implementation changes.

## Policy

The repository-wide rule that makes the ideal actionable and reviewable.

## Requirements

The observable behavior or contract that must be satisfied.

## Criterion

One independently refutable guarantee. A single-statement Requirement gets
one default Criterion automatically; authors split multiple guarantees
explicitly.

## Features

The implementation responsibility that realizes one or more Requirements.

## Binding

The connection between a Feature and an exact repository Artifact target.

## Artifact

An object outside the specification hierarchy, such as source, test,
configuration, API definition, workflow, directory, or symbol.
