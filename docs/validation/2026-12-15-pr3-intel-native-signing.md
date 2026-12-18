# Intel native Composition image identity

On published head `3749e8a707b5b906246bcb6fca03ed8fb733ab65`, the
[actual Intel native Composition job](https://github.com/chtugha/brassclaw/actions/runs/49620899659/job/152815773831)
passes every required command: ten PostgreSQL selection, five retained execution,
eight native Q1 and 24 model-host compatibility cases. All 47 names are distinct;
none fails or is ignored. The retained/running-image checks remain enabled.

Independent collection verifies the complete decoded Intel log SHA-256 and all
four summaries. Exact logs, per-partition schedules and `checked-summary-3749.json`
remain in native target `validation/pr3-ci-watch-r1259/`. All six workflows and
78 checks are terminal: 64 successful, ten failed and four skipped. The eight
Composition partitions schedule 1,857 distinct names: 1,848 passed, two failed
and seven existing ignored. The queue-storage and cold-delivery failures, E2E
migration and Style failures remain separate; this is not green combined CI.

The [Intel native Composition job](https://github.com/chtugha/brassclaw/actions/runs/49597879032/job/152733286016)
builds the worker and passes all ten actual PostgreSQL intent-selection tests.
Its five retained-execution tests then fail while preparing the real linked
native implementation, at `retained_program.rs:64`, with `Image(Verification)`.
Q1 and model-host compatibility commands are not reached. The actual closed log
is retained in native target `validation/pr3-ci-watch-r1249/` alongside the eight
partition logs and `composition-complete.json`.

`NativeExecutableImage` requires the retained signed executable to satisfy the
running process's exact code-directory hash. The macOS verifier obtains that
hash through bounded `codesign --display` output and checks both static and
running code. Intel linker output is unsigned by default, whereas Apple Silicon
receives an ad-hoc signature by default. Apple's
[linker documentation](https://github.com/apple-oss-distributions/ld64/blob/main/doc/man/man1/ld-classic.1)
defines `-adhoc_codesign` for explicitly producing that signature.

The existing native Composition job now supplies the target-specific Cargo
variable `CARGO_TARGET_X86_64_APPLE_DARWIN_RUSTFLAGS` with
`-C link-arg=-Wl,-adhoc_codesign`. It applies at link time to the actual Intel
worker and test executables; the Linux target does not consume it. No test,
platform, kernel check or identity comparison is removed. An ad-hoc signature
establishes code identity, not trusted provenance or Tool permission.

Local R1261 diagnoses the linker behavior using retained synthetic C programs
and actual Apple Security APIs. Default Intel output is unsigned; explicit-flag
Intel output has an ad-hoc CDHash and its byte-identical retained copy passes
strict static verification. Explicit-flag ARM output also passes the actual
running `SecCode` CDHash requirement. Exact source, programs, commands, hashes
and logs remain in native target `validation/pr3-intel-native-signing-r1261/`.
Intel execution is unavailable on this local host because Rosetta is absent;
this experiment does not claim Intel Rust/Composition execution.

Static workflow validation passes actionlint and exact parsed comparison with
parent `c93a9909b`, removing only the new environment variable. The hosted Intel
result above confirms the complete native Composition gate. The installer/Modal
budget split has its own acceptance receipt. E2E migration and the Chrono audit
remain open and are not resolved by the image-signing change.
