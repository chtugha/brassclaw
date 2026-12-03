# Host HTTP original custody — error-contract regression

Hosted architecture job `142723531840` selected 47 HTTP contract cases: 46
passed and the sanitizer-failure custody case failed because its expected
public token was an internal reason string. Actual `sanitize_runtime_response`
returns `RuntimeHttpEgressError::Response` with internal
`response_leak_blocked`; the existing public Host API deliberately maps that
variant to stable `response_error`.

The test now checks both contracts, exact request/response byte accounting,
one transport dispatch and complete retained original response bytes. No
sanitizer, secret boundary, public error API or dispatch path was weakened.

Screen `ci-http-custody-20261201-r41` passed in 52.853 seconds. Its final
notification was accepted and received, and its socket directory is empty.
The actual native command `cargo test --locked -p brassclaw_host_runtime
--test runtime_http_egress_contract` ran **47 passed, zero failed/ignored**;
command duration including compilation was 36.284 seconds. All-target affected
crate Clippy with `-D warnings` passed in 10.590 seconds; formatting passed.
Evidence is `target/validation/ci-http-custody-20261201-r41/`, including
the frozen input manifest and runner. Test log SHA-256:
`55e19f4bdc7414fcf68730e6d2bf01a018fe93662841dc4c9618cab0e25677ee`;
strict log SHA-256:
`91b68a6d93491b4c16e8eaac5f19692bee0700fa95639bb2259f898057559dab`.

The E2E build command also uses the existing lockfile explicitly (`--locked`);
actionlint passed. Its current Linux startup failure is a separate real native
dependency problem. The original verified 16.4 GNU archive requires, but does
not bundle, `libxml2.so.2`. The current supplier's 16.16 package lists bundled
runtime libraries. [Subplan 22](../plans/subplan_step22_of_bob1.md) owns the
connected package/pin/cache/pgvector/upgrade repair and native acceptance.
The exploratory older-runner change was never published and is absent from
this commit; E2E remains on `ubuntu-latest`. No full hosted CI or portable-package
success is claimed. Chrono's separate maintenance gate remains open.
