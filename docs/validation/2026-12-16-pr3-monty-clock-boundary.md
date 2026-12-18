# Monty clock and timezone boundary

The `monty-types` normal dependency graph now uses pinned `time 0.3.55`
with `large-dates` instead of Chrono. `ClockDateTime` is an ephemeral,
checked seconds/nanoseconds input with the previous raw year range and
represented leap fraction. The existing interpreter calendar retains its
representation through explicit bridges. `OsPolicy` keeps its serialized
fields, and the original calendar dump stays byte-identical and executable.

This change does not remove Chrono from the interpreter or the public host
Timestamp/PostgreSQL contract. The dependency audit remains open. Browser
clock acquisition uses the existing `web-time` port; browser JavaScript
execution was not tested.

On parent `caa300261418039342139351cac3935755dbe4b2`, Native and independent
Linux checks each cover 111 distinct cases: four SDK, 54 interpreter, 15
Actor and 38 Service cases. These include previous-implementation range,
fraction, leap and named-zone comparisons; real datetime/time consumers;
and the actual old idle-session dictionary/set-key dump. The worker and
host cases use newly compiled actual programs, Rust 1.98.0, opt-level 1,
debug info 1, overflow/debug assertions and retained unwind information.

SDK strict Clippy passes with default and all features. Strict interpreter
and root host all-target Clippy pass on both systems. Native additionally
compiles the SDK for `wasm32-wasip2`; that is a compile-only check.

Initial failures and their actual passing portions remain recorded.
A new test initially used unsupported first-class `date.today` lookup;
wrappers now perform the supported direct calls without changing refusal
assertions. Later corrections only replace identical-path imports,
redundant raw-string delimiters and an equivalent method closure. Exact
inverse source hashes establish reuse of the unchanged behavioral evidence.
The 111 cases per system were executed across those stages, not repeatedly
rerun as a new complete suite after each lint correction.

Disk guards also stopped several batches. Newly built programs were retained
before scoped inactive cache removal. An old closed executable was preserved
in a fully decompressed/hash-verified gzip archive; six closed source-review
maps moved byte-identically to the canonical evidence volume with their old
read paths retained. No whole target clean, foreign process termination,
profile weakening or historical byte replacement was used. Native R1348
retains exit 1 from its final post-success disk guard: its Host Clippy and
WASI commands both exited 0. Resource closure and restored disk capacity
were independently verified afterward.

The independent receipt, complete source maps, actual program identities,
original execution records and byte-exact compressed Linux logs are under
`/Users/ollama/brassclaw-target/validation/pr3-monty-clock-accepted-r1348/`.
The receipt identifies all partial and final Screen results separately.
Both systems' owned workers, command groups and temporary directories ended.
This establishes this clock boundary, not whole-product acceptance,
suspended-task recovery, installed activation or global audit remediation.
