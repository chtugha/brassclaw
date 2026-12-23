# Original trigger schedule vectors

These data were produced by the actual cron 0.13.0 / Chrono 0.4.45 implementation
on 2026-12-22, using the existing Trigger comparison corpus: 539 grammar/ordinal
observations, 3,643 next-slot observations over fractions, leap seconds, leap
years and finite year bounds, and four parser errors. Permanent successor tests
compare these original outputs without retaining either old dependency.

`generate_legacy_cron_vectors.rs` is the reviewed one-shot oracle source, retained
as noncompiled provenance. It is not a Cargo target and does not provide runtime
calendar or scheduling support. Its second one-shot case also captured the
14,250 strict RFC3339 observations in the Host API fixtures (192 accepted).

Actual programmes, exact full source inputs, profile, original outputs and hashes
are retained in the canonical native target under
`validation/pr3-temporal-cron-originals-r2328` and
`validation/pr3-temporal-strict-originals-r2329`. Both selected original cases
passed with no failure/ignore and their actual final messages were received;
their owned processes and Screen sessions ended. These are original observations,
not acceptance of the maintained Trigger successor or old-worker restoration.
