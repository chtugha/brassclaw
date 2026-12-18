# Pinned build-archive transport — scoped acceptance

The original macOS admission CI job `142560425646` in run `46623828850`
failed while downloading the pinned PostgreSQL 16.4.0 archive: curl returned
56 with HTTP 618. The old five-retry policy does not include that status.
A subsequent real HTTPS request succeeded. The original response headers are
unavailable; expired or cached release credentials are a possible explanation,
not an established diagnosis.

The existing download primitive now applies its five retries to all transfer
errors for its two public, idempotent archive GET callers. It requests cache
revalidation and explicitly restricts redirects to HTTPS. It retains `--output`
so curl discards incomplete output between attempts, TLS verification, visible
errors and both callers' mandatory compiled-in SHA-256 checks. No alternative
server, authentication, unchecked archive, whole-build retry or new build
deadline is introduced. curl 7.71 or later is required and documented.
Permanent errors may use all five retries before failing; they are not accepted
as artifacts. This narrow policy must not be copied to effectful operations.

The behavior follows the official
[curl retry documentation](https://curl.se/docs/manpage.html#--retry-all-errors).
It is safe here because output goes to a file through curl itself and the
requests have no effects. `Cache-Control: no-cache` requests revalidation; it
cannot guarantee how every intermediary handles an external outage.

## Executed evidence

Screen `ci-archive-download-20261201-r36`, 79.158 seconds, exit 0. Final RPC
accepted, message received in the owning chat and Screen socket directory empty.
Local evidence: `target/validation/ci-archive-download-20261201-r36/`.
The runner is retained there; the initial private source is
`/private/tmp/brassclaw-ci-archive-download-20261201-r36.py`.

The runner compiles the **unchanged actual download function** extracted from
`build.rs`, with warnings denied, and calls the real curl executable. A dedicated
temporary HTTPS server uses its own certificate trusted only by the child curl
process; no production TLS setting or process-global environment is changed.

| Actual transport case | Observed result |
| --- | --- |
| HTTP 618 once, then success | Two GETs; exact complete payload |
| Body interrupted before declared length | Two GETs; complete payload without duplicated partial bytes |
| Persistent HTTP 404 | Six GETs, then nonzero exit; no accepted artifact |
| HTTPS redirect to HTTP | Six HTTPS requests; downgrade refused, nonzero exit |
| Real GitHub PostgreSQL macOS ARM archive | Successful download; SHA-256 `0ec91e77eff381e43e3963f012aff3acb9de12ad3739a625e57cce9671b28b0f` matches the existing pin |

`cargo fmt --all -- --check` and actual crate library Clippy with `-D warnings`
passed under the permanent native Cargo lock. The build source was verified
unchanged throughout. Source SHA-256:
`2e4fbe2e94ed478070346aeea88cacbb11f677275f4529c568a328716ee8659f`.

This verifies the transfer repair, not a reconstruction of GitHub's original
outage or successful completion of the full hosted CI matrix. It changes no
PostgreSQL runtime lifecycle, pgvector fallback, schema or component approval.
