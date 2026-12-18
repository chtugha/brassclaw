# PR #3: complete Composition inventory on separate sequential runners

The [serialized full Composition job on 398eb70b3](https://github.com/chtugha/brassclaw/actions/runs/49156522734/job/151215695395)
compiled successfully, then reached the hosted six-hour job limit. It continued
advancing through installation fault cases until cancellation; this was not a
six-hour stall in one test. No complete suite result exists. The decoded log is
retained at `target/validation/pr3-ci-398-completed-logs/composition.log`, SHA-256
`51ecd7089c1a283fe1a158c16bd176372772ecc4bab45a8b887df5f074b2465a`.
It records nine failed cases: escaped original authoring; Catalogue activation;
three private-delivery/readback cases; private same-ID capture; Source evidence
capacity; and two snapshot-policy cases. Intentional fault-injection panics whose
cases pass are not counted as failures. The Screen watch exited 1, without signal
or error; its notification was accepted and received and its socket ended before
the next push.

The package matrix now gives Composition four separate runners. All other
packages retain one runner and their existing check names. Each Composition
runner asks Cargo to list the entire package with the existing feature owner,
`--locked` and `--all-targets`. Sorted exact libtest names are assigned by index
modulo four. The execution uses the same Cargo targets/features and exact
positive filters. Every discovered name belongs to one partition; identical
names across targets stay together and execute in each original target.
Existing ignored cases remain ignored. Empty or failed discovery is an error;
an empty partition never invokes an unfiltered suite. No per-case deadline,
assertion, fixture, ignored marker or production resource policy changes.

Each runner remains sequential, including inherited `RUST_TEST_THREADS=1` for
child test processes. Matrix fail-fast is disabled so one failed partition does
not cancel the remaining required results. Compilation still uses the provider
limit; no new watchdog or per-target execution budget is introduced. This fixes
the total scheduling shape, not the nine observed behavior failures.

Four scheduler regressions compile and execute an actual small Rust libtest:
complete/disjoint inventory, substring-safe exact selection, preservation of
ignored cases and failure status 101, invalid/empty discovery, and an empty
partition that must not execute the suite. All four Python checks pass; the
fixture's deliberate Rust failure is required evidence of error propagation.
A separate actual Cargo all-target miniature package also passes its first
partition and propagates the required failure as 101 in its second partition.
It uses the canonical native target under the existing Cargo lock, with no
network dependencies; its processes end before temporary source cleanup.
The actual retained R853 Composition test inventory also partitions without loss
or overlap; listing is not execution or acceptance of those cases. Its feature
scope differs from the full hosted package, so its count does not replace the
hosted inventory.

The complete scope-classifier regression and actionlint pass. The matrix
expression was checked to create four Composition entries and exactly one entry
for each other package. Actual hosted results for the changed scheduling remain
required; no full Composition or full-PR green claim follows from these checks.

## Independent package-feed failure on the next head

The [root partition 1 job on f74f26f4a](https://github.com/chtugha/brassclaw/actions/runs/49195800144/job/151341435496)
failed before Rust installation/tests: the unrelated Microsoft Noble package
feed returned HTTP 403 to `apt-get update`. Matrix fail-fast then cancelled the
other root partitions. This is separate from the nine Composition case failures.
The log is retained at `target/validation/pr3-ci-f74-root-package-feed.log`.

The six existing libxml2-only installation steps now query dpkg first. An already
installed package needs no apt refresh; an absent package still requires the
unchanged strict update/install operations. No signature check, repository
configuration, installation failure or required library is bypassed. The actual
test host's dpkg query reports `install ok installed`; actionlint and whitespace
checks pass. Hosted execution remains the acceptance of the changed CI branch.
