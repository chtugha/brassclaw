# Intel native Composition image identity

The original `e6ca3f3f9` CI attempt is complete. All eight Composition partitions
pass: 1,854 distinct scheduled names, 1,847 passed, zero failed and seven existing
ignored cases. The full matrix has 76 checks: 63 successful, eight failed, four
skipped and one canceled. The Tests workflow concludes canceled; the other
completed workflow outcomes remain separately recorded. These counts do not
claim full CI success.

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
parent `c93a9909b`, removing only the new environment variable. Hosted Intel
execution remains required to confirm the diagnosis and the complete native
Composition gate. The installer/Modal budget split, E2E migration and Chrono
audit remain separate issues; none is declared resolved by this change.
