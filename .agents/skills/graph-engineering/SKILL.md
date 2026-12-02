---
name: graph-engineering
description: Model knowledge graphs or agent task graphs for System Settings 2, including section dependencies, evidence provenance, and acceptance flow. Use when graph structure or graph-based orchestration is part of the request.
---

# Graph engineering for System Settings 2

Choose a graph when the work needs multi-hop relationships, shared entities across records, or explicit task dependencies. Use a simpler table or checklist when it answers the questions directly.

## Knowledge graphs

1. Define the questions the graph must answer and the sources it will cover.
2. Model a small ontology before extraction: entity types, precise relation verbs, and attributes.
3. Preserve source location, observation time, and confidence/proof status on every extracted fact.
4. Validate types and source support before resolving duplicate entities or publishing edges.
5. Keep evidence distinct from inference. A catalog label, static symbol, live observation, store trap, and two-way acceptance are different evidence strengths in this repo.

For settings data, use stable section/control/store identifiers and explicit relations such as `CONTAINS_CONTROL`, `WRITES_STORE`, `OBSERVED_IN_BUILD`, and `ACCEPTED_BY`. Do not model an unverified store guess as a fact.

## Agent task graphs

Represent jobs as nodes and actual prerequisites as directed edges. For a settings slice, the usual dependency path is:

```mermaid
flowchart LR
  inventory[Catalog and scope] --> observe[Dump and trap]
  observe --> backend[Rust store and API]
  backend --> clients[ss2 and Slint sync]
  clients --> accept[Two-way acceptance]
  accept --> records[Feature and evidence records]
  records --> publish[Commit and push]
```

Only fan out independent, read-only work when parallel work is authorized and useful. Keep live device mutations serial. Use a separate verifier context for consequential claims when available. Put external actions and irreversible changes behind the required human gate; do not represent elapsed time as approval.

## Evaluation

Check whether the graph answers the original questions, whether each edge has a clear meaning and source, and whether unsupported or duplicate nodes remain. For a task graph, verify that dependencies are complete, no job starts early, and there is a defined completion condition.
