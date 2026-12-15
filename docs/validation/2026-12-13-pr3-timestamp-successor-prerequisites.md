# PR3: maintained timestamp successor prerequisites

Cargo-deny still rejects Chrono under RUSTSEC-2026-0543. These private
experiments resolve specific compatibility questions for a maintained
`time`-based successor; they do not replace the public Host API Timestamp,
remove Chrono, migrate actual clock/database callers or qualify the worker ABI.
No advisory exemption is added.

## Historical wire contract

[Run 49419485207](https://github.com/chtugha/brassclaw/actions/runs/49419485207)
executes the four unchanged Host API wire tests against the private candidate,
plus two differential/ordering tests. All six pass, with zero failed or
ignored cases. The differential test compares 14,250 accepted/refused inputs
and exact serialized outputs against the original Chrono implementation;
3,116 inputs are accepted. It also checks 36 ordering pairs. Covered behavior
includes signed extended years, negative epochs, fractional precision,
UTC/offset normalization, relaxed historical grammar and leap seconds.

That workflow remains **failed** because strict all-target Clippy rejected
two unnecessary `pub` declarations in private test support. The visibility-only
correction in
[run 49420253570](https://github.com/chtugha/brassclaw/actions/runs/49420253570)
passes strict Host API all-target Clippy. It reuses the actual six tests above;
it does not claim another execution of them. The preceding run 49419004010
failed compilation before executing tests because the initial isolation missed
Audit's clock constructors. Public callers remain unchanged in the corrected
experiment.

## Arithmetic and SystemTime conversion

[Run 49425066752](https://github.com/chtugha/brassclaw/actions/runs/49425066752)
tests private head `3406d87b1abba1dcfee437f2ebf7aefad1e46455`. Both actual
integration tests pass, with zero failures or ignores, and strict Host API
all-target Clippy passes. The real test executable uses the ordinary optimized
test profile with debug and overflow checks; its SHA-256 is
`a3fdc8b15cd8421b856344ee7c921a7116a4a25e824f8ebb3d88b9cf2d6ffe74`.

The tests compare 630 checked additions/subtractions and 225 signed-duration
results with the original implementation, including leap-second fractions,
day boundaries, signed extended years and duration extrema. Forty-two actual
SystemTime conversions cover both sides of the Unix epoch and the original
year boundaries. Forty-seven extreme/out-of-range operations are refused.
The actual compiler/test process groups have ended and source/program hashes
remain unchanged. The six earlier wire tests are reused, not rerun here.
The actual program and logs remain in
[artifact 16825004832](https://github.com/chtugha/brassclaw/actions/runs/49425066752/artifacts/16825004832).

## Connected cutover remains open

Clock acquisition/error propagation, PostgreSQL binary timestamp precision
and boundaries, actual deadline/resource callers, scheduler behavior and
vendored Monty date/time/checkpoint compatibility still require their owning
implementations and acceptance. A JSON comparison is not SQL or checkpoint
compatibility. The public alias and production dependencies are unchanged;
these scoped results do not make the dependency gate or the full PR green.
