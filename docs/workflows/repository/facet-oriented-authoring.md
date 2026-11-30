---
title: "Facet-oriented projections"
description: "Project one independent Feature responsibility across opaque facets."
---

# Facet-oriented projections

Authoring v3 groups exact Feature targets in a mapping. Optional `facets` name a useful projection category for each alias; the category does not create a contract, guarantee, ownership boundary, or Proof obligation.

```yaml
features:
  FEAT-ENTRY-001:
    targets:
      core: crates/example/src/entry.rs#symbol=create_entry
      frontend: frontend/src/lib/entry-api.ts#symbol=entry_api
    facets:
      storage: [core]
      browser: [frontend]
requirements:
  REQ-ENTRY-001:
    statement: A created entry is available through the browser client.
    implements:
      - spec:FEAT-ENTRY-001#target.core
      - spec:FEAT-ENTRY-001#target.frontend
    verifies: frontend/tests/entry.test.ts#test=creates_entry
```

Mitase treats facet names as opaque strings. Missing facets are not validation failures, and a facet label alone never creates an authored Contract. Declare a contract only when the boundary has independent participants or guarantees. Declare exact ownership scope only when repository inventory cannot derive the real boundary safely.

One exact artifact should have one canonical Feature owner. The facet report
keeps implementation rows separate from Proof evidence: shared Criterion and
Contract evidence appears once at its canonical boundary, while exact
Artifact-scoped evidence is associated only with matching facets. A shared
Proof owner does not imply separate evidence for every surface. The report
declares relationships and does not claim that a test ran or passed. It is
read-only and does not decide which surfaces a product requires.
