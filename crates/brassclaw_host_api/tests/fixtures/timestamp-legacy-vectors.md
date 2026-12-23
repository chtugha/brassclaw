# Original host timestamp vectors

These JSON fixtures contain actual old-implementation outputs, not expected
values synthesized from the maintained successor. The retained development
oracle and SQL provenance are documented by the
[PG fixture owner](../../../brassclaw_pg/tests/fixtures/timestamp-legacy-vectors.md).

| Data | Rows | SHA-256 |
| --- | ---: | --- |
| timestamp-legacy-wire.json | 14,250 | `feb79363ebc7f1e5bf2de374c4da8b67cf5cbad96df569267db853859fa794d0` |
| timestamp-legacy-arithmetic.json | 315 add/subtract pairs | `88051e77256606fe704196ec35aea665f695f7be5b9c44f4452061bad47a71a0` |
| timestamp-legacy-durations.json | 225 | `f3a6ed990ef83a749e4e9fb3ef61f931ceafdc842d8a76119c6345565f3a4340` |

Wire rows contain an input and either its original serialized JSON string or
null for refusal. Arithmetic/duration nanoseconds are decimal strings, keeping
their full i128 precision without passing through JSON floating point. The
315 arithmetic rows establish 630 original checked operations. Wire acceptance
is 3,116 of the 14,250 inputs; no default, clamp or alternate instant replaces a
refusal. The production Timestamp now uses the maintained UTC calendar and a
thin historical wire/leap adapter. These fixtures grant no runtime authority or
component activation and do not qualify worker/continuation restoration.

The strict RFC3339 corpus is separate from Serde's relaxed historical grammar.
Its 14,250 input/output observations were captured from the actual original
strict parser on 2026-12-22 (192 accepted), by the noncompiled oracle retained
under `brassclaw_triggers/tests/fixtures/generate_legacy_cron_vectors.rs`.
The canonical target `validation/pr3-temporal-strict-originals-r2329` retains
its actual source, programme archive and output hash. It does not imply the
shared strict successor has already passed these cases.
