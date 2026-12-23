# Legacy timestamp import: preserve the original SQL offset wire

Status: the scoped native correction passed on 2026-12-23. The result belongs to
the reviewed uncommitted migration tree above context `0a2db49b20d6888159d6066cca47a7d7e4103f8a`,
not hosted CI for that commit. [Exact receipts](2026-12-23-pr3-temporal-import-offset.json)
identify the source, actual executable, archived bytes, features and profile.

The first connected PostgreSQL failure used
`1969-12-31T23:59:60.123456789123+01:00`. Converting the parsed instant to a UTC
string changed PostgreSQL acceptance. Equal instants therefore did not establish
compatibility of the legacy import's SQL wire value.

The existing migration adapter now preserves the original formatted RFC3339
offset. The shared `Timestamp` reader still validates the grammar and calendar;
its formatter retains the historical leap marker and fractional precision.
Checked fixed-offset field reconstruction supplies the original local fields for
formatting. Numeric-millisecond and naive timestamp inputs keep their existing
routes. No PostgreSQL comparison or refusal requirement was relaxed.

The actual Composition unit programme passed both selected tests: all 1,319
immutable old acceptance/refusal and exact-output observations, and 116 paired
actual PostgreSQL outcomes. There were zero failures, ignored cases or missing
fixtures. The dedicated temporary PostgreSQL instance stopped and process end
was confirmed. Composition also passed all-target/all-feature Clippy with
`-D warnings`.

The three unrelated Prefix/deployment cases that passed in r2513 remain their
own evidence. Its Workflow build was stopped for capacity before execution;
Workflow, Architecture, product tests, original-application recovery and final
required CI are separate gates. This result grants no main-merge waiver.
