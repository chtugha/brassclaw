# Captured account writes and startup persistence deadlines

Scoped execution, strict lint and independent source/program acceptance are
complete for the source described below. Complete CI for its published successor
remains a separate gate.

Frozen source is `5b1bac599177241ab4c7945167daac6eb8d81f90` plus the current
eleven Composition paths, retained as 10,362 compiler inputs in
`pr3-runtime-fixture-preparation-r1518/source.json` under the canonical target.

Generic writes of an existing account now validate its complete private account,
origin and cleanup envelope before the revision CAS. A captured managed origin
locks its exact installation before the account UPDATE lock. Removal therefore
refuses new credential/state publication. Pure status-only revocation remains
available; changing another public field cannot disguise a mutation as revocation.
The named SQL expression retains private origin/cleanup custody without merging
stale secret fields. An unknown COMMIT acknowledgement remains unavailable under
the existing uncertain-connection owner, without a new revision, retry or inferred
rollback.

Four actual PostgreSQL cases cover refusal during removal, installation-before-
account ordering through a real blocked write, historical absence without
provenance backfill, and a real deferred COMMIT rejection. The last case proves
rollback after server rejection, not a successful commit with a lost network ACK.

The original Linux batch recorded 44 passes and one failed existing redaction
fixture; ten cases were not reached. A continuation ran those ten successfully
and passed strict Linux lint using the same source-verified executable. The
failure is preserved: ordinary writers correctly refuse its deliberately corrupt
stored account, so the fixture cannot restore that row through the production
writer. The correction additionally asserts refusal, redacted diagnostics and
unchanged corrupt bytes, then resets only its exact trusted row/revision by SQL.
The original 54 Auth passes remain applicable to unchanged Auth production and
test inputs. The corrected redaction case is a new execution, not a full55 rerun.

Current published CI `2cce223b9` failed its source-review case during startup,
before the source-swap assertions, with an unclassified observation I/O deadline.
The unchanged actual executable passes the isolated diagnostic; that does not
reclassify the original CI failure or establish its exact timing cause.

The existing source-inspection owner now prepares and fully verifies the retained
native executable before entering its separately acknowledged ResourceStore
persistence window. A private typed value retains the actual registration. Draft
retention, exact native identity, package bytes, operator successors and live Tool
policy remain unchanged. Both formerly unclassified startup batches report a
closed operation/Recipe UUID/settings revision on deadline. No executable checksum
cache, shortened validation, approval grant, replacement VM or timeout increase
is introduced.

The focused Linux selection passed all four actual cases with zero failed or
ignored. It contains the corrected redaction case, the original
failed source-review case, the actual inventory Recipe/parser/journal/override/
policy consumer, and one new actual held-COMMIT-ACK case. The held-ACK case preserves the configured database deadline, closes the
uncertain connection and creates no new component revisions or Tool dispatch.
The emitted library inventory retains all 1,625 prior names and adds only that
one case (1,626). Strict all-target/all-feature Composition Clippy passes on
macOS and Linux, including 36 native artifacts and zero warning/error diagnostics.
Source, executable/archive, process shutdown and final Screen delivery/end were
independently checked.

Generic unselected Owned admission and specialized historical writers during
removal, private Auth-original settlement and public tenant-wide uninstall remain
open. Controlled issuer material is input, not external Google HTTP success. The
original CI failure, browser failures and Chrono audit remain failed until their
own connected acceptance. No full-v3 or complete-CI claim is made.

The actual Linux program SHA-256 is
`4dd47a269951b11c8c29bb0095a2bc7c2a8511a3384df8911c7e962617fc0be6`.
The native strict log SHA-256 is
`020c61fbeb2ae24d42ae615dcbd97fe8f6bc51a5bbf579e45f37a163ce2a7636`.
Receipts are retained under the canonical target in
`validation/pr3-runtime-fixture-linux-r1519/accepted.json` and
`validation/pr3-runtime-fixture-native-r1518/accepted.json`. The source review is
`validation/pr3-runtime-fixture-review-r1522/`.

The first Linux wrapper exits 1 after successful compilation, all four tests
and strict lint: its final comparison accidentally reuses the last oracle-source
hash as the executable hash. Its failed status, original runner and outer result
are preserved. R1526 verifies the unchanged complete source, actual executable,
lossless archive and original execution logs, then closes the missing attestation
without rebuilding or rerunning a test. Both actual final notifications and both
ended Screen sessions were independently checked. This is a validation-runner
correction, not a product test failure or a reclassification of the earlier CI
startup failure. The corrected future runner uses a separate oracle hash name.
