# Original timestamp vectors

These are frozen outputs of the actual Chrono 0.4.45 / postgres-types 0.2.14
implementation, compared against the maintained production Host API Timestamp
and this crate's PgTimestamp adapter on 2026-12-22. They are data, not a second
runtime codec. `generate_legacy_timestamp_vectors.rs` retains the exact reviewed
development oracle source; it is deliberately not a Cargo test target. Running
that historical generator requires its explicitly qualified development graph,
including Chrono. Ordinary application/test dependencies do not gain that
dependency from this reference file.

The original qualified arithmetic and SQL prerequisites were reused from private
commits `3406d87b1abba1dcfee437f2ebf7aefad1e46455` and
`14a6d877a530fe243960e85d12dd50b488fbbedf`. The actual promoted production-boundary
comparison program SHA-256 is
`adc8c657a09203453886d9de529cde0f86b1cb19b98ca2f280aabc9cabf276c7`.
It executed six cases with zero failures/ignores, including 150 SQL binary
comparisons, 13 range vectors, ten malformed lengths, four wrong SQL types,
twelve real PostgreSQL write/readbacks and two actual server range refusals.
The maximum-year leap value can encode while its normalized value cannot decode
in the historical range; that original refusal remains explicit.

| Data | Rows | SHA-256 |
| --- | ---: | --- |
| timestamp-legacy-binary.json | 150 | `a88af53ef363b9df590459bcbdb671fa12906a261358a903ef44a3aca1b53798` |
| timestamp-legacy-range.json | 13 | `964bb3be6ee067e079cfb1646559a029b303e30293b2938335553522cec23d27` |

The companion Host API fixtures retain 14,250 wire acceptance/output observations,
315 pairs of checked add/subtract operations and 225 signed-duration results.
Exact source/artifact identities, compiler profile, original failed supervision
records and independent acceptance are retained in native target
`validation/pr3-timestamp-strict-r2324/accepted.json`. This qualifies the shared
boundary on Darwin, not every application DAO/clock, Linux runtime, worker dump,
old-task continuation or the dependency-health gate.
