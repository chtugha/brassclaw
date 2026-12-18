# Catalogue publication and private Prefix fixtures

Scoped acceptance on `2ddb895ebe1261401eafcc252c1671c178ad8cad` plus the
reviewed `catalogue_publication_tests.rs` and subplan-27 changes. No production
admission, publication, policy, qualification, limit or deadline changed.

The failed-Prefix helper now registers the actual private completion waiter
before submission. It verifies the real failed completion, settled private Work
bound to the exact definition checksum, the actual private job projection with
no chat identity/success receipt, and one answered JSON-Tool authorization
refusal. It preserves publication invalidation, unrelated approved provider-free
chat execution and revisioned policy restoration. The historical chat-scope API
is no longer applied to a current private original.

The postcommit-discovery fault helper still holds the real admissions-table lock,
verifies the committed activation/invalidation, interrupts only the identified
owned discovery connection, reads pending status while its dependency is blocked,
and reconciles the original activation. Its observer now matches the actual first
completed-command/selection lookup. Waiting for the later invocation walk could
never observe that earlier blocked read. No larger wait or substitute publisher
was introduced.

## Accepted evidence

- R398: relevant five-package all-target strict Clippy, same relevant features
  and profile, `-D warnings`, exit 0 in 12.1755 seconds. Receipt
  `target/validation/b1-catalogue-publication-strict-20261203-r398/result.json`;
  log `1a329d7a17e7b48fd6846403059724952187a672eac16e680b4f5561cba38951`.
- R399: actual Modal Apple libtest build, job
  `6ecab9ba-92e7-4ea8-bbb8-fdcb6f200cd9`, app
  `ap-j6nHiSx4l8dPXsPSSb5bjC`, exit 0 in 627.0829 seconds, collection verified.
  Source manifest
  `0903af7d88dab98407d1772e2b334e638c941cce5428ecb70ebe804a5dce35df`;
  image `im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1,
  target `aarch64-apple-darwin`, SDK 26.5, deployment 14.0.
  Test artifact `6316a436aed6ec80e7430ec28e424ee09ed64ead3b38d8caacc8b64cdb690808`;
  normal worker `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`;
  pgvector `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.
- R400: complete exact
  `native_authored_catalogue_activates_validated_usage_without_revalidation`,
  one passed, zero failed/ignored, 43.6514 seconds. Actual retained worker and
  owned temporary PostgreSQL, full source/artifact verification before and after,
  no remaining postmasters/processes. Receipt
  `target/validation/b1-catalogue-publication-native-20261203-r400/result.json`;
  log `664a07ff365b7755a2a1cf1101e443b5023f0f434f00b284a000e433e972a3c9`.

All three final notifications were actually received and accepted, with sessions
confirmed ended in their recorded Screen socket directory. Rustfmt and whitespace
review passed. This is the full existing case, including activation/restore,
failure/retry, smaller fresh-admission caps, withdrawal retaining the old task,
and one-connection reconciliation; it is not general component Q1 or full CI.

## Earlier failures retained

R391 exposed assert_eq's Debug requirement on opaque PrivateOriginalRef; use the
same exact equality with a fixed message instead of adding private-data Debug.
R392 was stopped during source preparation to avoid compiling that known error.
R394 confirms the original App stopped with zero tasks/containers and no worker
completion: compiler outcome unknown. R395 strict and R396 build pass, then
R393 traverses the private-Prefix assertions and fails later at the stale SQL
observer (54.3504 seconds, clean owned PostgreSQL); log
`aef423c828616e9661841dcc39925435d4eba5c5dc46fa013182e635d85341ad`.
These are not successful full-case receipts.

Necessary R397/R401 cleanup removed only superseded optional compiler metadata
and three obsolete accepted development libtest executable copies. Current
artifacts, normal workers, source/manifests, logs, receipts, committed reports and
permanent locks were retained. No test/qualification evidence was fabricated or
erased. Independent R389 restart-policy and 9000-template failures remain open,
as do the other subplan-27 clusters, B1/B2/B3 and Main/release gates.
