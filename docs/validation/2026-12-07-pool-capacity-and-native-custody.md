# Actual managed-pool capacity and PostgreSQL acknowledgement custody

The bounded pool repair in [subplan 51](../plans/subplan_step51_of_bob1.md) is
accepted for the tested graph. Deadpool 0.13.1 left unallocated semaphore permits
behind when shrinking a partly filled pool. The real held-ACK test observed
max/size/available `(1,2,1)` despite a one-connection limit. Its assertion remains
unchanged. The reviewed vendored slot/permit implementation accounts for
borrowed/creating objects, cancellation, hooks, detach and return, and serializes
close/resize so a closed pool cannot be reported with newly grown capacity.

The original package and both license texts are retained; only one extra final
blank line in each license is normalized for the repository whitespace gate. The bounded upstream basis
is `9d725773b6bae541102e9ae6279723ea8eb6b3fe`; the open upstream proposal is not
acceptance evidence. Root Cargo changes no dependency versions or edges. It
selects the exact path successor; the lockfile only drops Deadpool's registry
source/checksum. The application still resolves Tokio 1.54.1. The standalone
package's own locked generic test graph resolves Tokio 1.53.1.

Evidence retained under `target/validation/`:

- `b1-subplan51-vendor-source-audit-20261207.json`: released crate checksum,
  exact unchanged and changed files, bounded patch and attribution audit.
- R522: 42 real selected generic tests, including slot/model invariants,
  cancellation stress, hook/recycle/create failures, resize and concurrent close.
  R531: strict lint for that same locked package and selected test targets.
- R529: actual-feature Composition/Turns/ProductWorkflow all-target strict lint.
- R533: Apple test library and companion worker compiled successfully;
  artifact collection initially failed the actual local disk gate. R537 removed
  only 11 inventoried obsolete incremental files under Cargo/lsof checks; R538
  collected the original job without recompilation. R534 retains its read-only
  exact source. Job `b349e64d-2fd8-43e9-af20-63ae59edc87a`.
- R535: all five actual macOS PostgreSQL cases pass with one selected test each,
  zero failures/ignored, original artifact verification before/after, no remaining
  own PostgreSQL markers/processes or test-group workers. They establish real
  checkout refusal at zero/one capacity, unchanged backend PID/object identity
  after healthy reuse, BEGIN/COMMIT cancellation retirement, original-only
  readback, and honest shutdown failure for held acknowledgements.
- R532: the same five actual Linux PostgreSQL cases pass. Its compiler and worker
  both pass; all nine preceding native cases pass. The overall run remains failed
  because an unrelated new Catalogue replay test expected the wrong refusal
  stage. Preserve that failed result; it is not a full-suite success. Own
  PostgreSQL/worker cleanup and terminal Sandbox stop are confirmed.

R535's notification was actually received, accepted and its Screen socket ended.
R532 likewise ended with its actual failure notification; its collected results
remain distinct from compiler success. Previous R493 failure remains historical.
No capacity assertion, required test, transport policy or global resource limit
was suppressed. Later Catalogue fixture/feature-gate corrections change no pool
runtime behavior. Documentation-only acceptance updates do not claim new runtime
execution. This receipt closes only the pool prerequisite. Catalogue full-Q1,
human approval, publication, full CI and the remaining Bob plans have separate gates.
