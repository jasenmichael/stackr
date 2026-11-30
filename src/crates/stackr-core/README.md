# stackr-core

The library behind [stackr](https://github.com/jasenmichael/stackr), a declarative,
user-level tool manager. It holds all of stackr's behavior (app loading and validation,
plans, execution, PATH refresh, version checks, core sync, stacks, doctor) and does no
terminal I/O. Frontends get back plans and reports, and stream progress through an
`EventSink`.

The `stackr` CLI lives in the same repository: [jasenmichael/stackr](https://github.com/jasenmichael/stackr).
