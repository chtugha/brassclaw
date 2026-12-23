# PR #3: retained relaxed Timestamp JSON inputs

The exported Timestamp's Serde reader currently delegates to the relaxed
`DateTime::from_str` parser. Replacing it with an ordinary strict RFC 3339
parser would reject historical inputs or change their canonical bytes.

Two additional tests at the existing host-API contract owner freeze eleven
original/canonical pairs and eight rejected strings. Accepted examples cover
unpadded fields, lowercase separators/UTC, inter-component and trailing
whitespace, colonless/spaced offsets, negative zero offset, the existing
23:59 offset boundary, discarded fractional digits beyond nanoseconds, and an
offset leap second. Each result must round-trip through the canonical JSON
bytes. Rejections cover unsigned extended years, unsupported zone names,
invalid offsets/seconds, offset seconds, trailing text and missing seconds.
These are observed examples of existing behavior, not a complete grammar proof
or a new permissive parser policy.

R861 ran the actual `brassclaw_host_api --test timestamp_wire_contract` program:
**four passed, zero failed or ignored**, including the two original contract
cases, in 3.60 seconds. Test log SHA-256:
`d20f3d5dfaa194a9d6b6b10a19241abfb1aecdfa0d30db1c56c9e7e3f821aa20`.
Affected-package all-target strict Clippy passed in 1.06 seconds; log SHA-256:
`8d4bfdcd086ec12253590f9bf034c9fd3281a53c0da3690dc1b7c3ec845888d2`.

Reviewed source was `e86023930` plus this contract-test edit. Complete relevant
source membership/bytes/modes and HEAD matched before/after. The retained native
test program is 1257400 bytes, SHA-256
`143f069a3a72515d2940db4edd292aa1faa51ae9b72dbba03852cc985d1223e5`.
The runner, source manifest, executable and results remain under
`target/validation/pr3-temporal-relaxed-input-r861/`. The helper returned zero,
its final notification was accepted and received, and its Screen socket ended.

No production parser, representation, dependency, worker or architecture edge
changed. This extends the [earlier temporal baseline](2026-11-29-temporal-wire-baseline.md);
it does not close Chrono/Chrono-TZ advisories, calendar/DST migration or original
worker restoration. Those remain the connected dependency-health/B2 work.
