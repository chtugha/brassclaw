# PR 3: thread history request ownership

Status: targeted Node, candidate browser and four ordinary product Chromium
cases passed. PR publication and hosted CI are tracked separately.

## Failures and correction

Published `5bd6f70ad`'s hosted Core job
[151118098129](https://github.com/chtugha/brassclaw/actions/runs/49125443777/job/151118098129)
passed 36 cases and failed two Resource cases. The bulk preparation observed an
assistant row marked finalized before that run's terminal projection, then sent
the next input while the prior run was still active. The server correctly returned
`deferred_busy`; retrying such an accepted input could duplicate it. Preparation
now waits for the exact run's completed projection before submitting another turn.
It reuses the existing SSE completion parser, moved unchanged into shared helpers.

Separately, `useHistory` had one loading flag shared by different thread
selections. A prior thread's request could suppress the new thread's load and
later replace its history. A terminal refresh arriving during a load was also
silently dropped. Each selection now owns its in-flight guard, including a return
from A to B to A. Late responses/errors cannot write into another selection;
cleanup invalidates the old owner, and current terminal refreshes coalesce into
a subsequent latest-window read. Pending messages retain their thread ownership.
The current selection does not render a previous thread's state while loading.

## Targeted evidence

Five actual-hook Node cases pass: delayed old response, A/B/A selection, terminal
refresh during older paging, stale finally/unmount, and explicit retry after a
current failure. Three deterministic cases reproduce against the original hook
from `5bd6f70ad`; no checkout was restored. The complete existing chat Node suite
passes **70 tests**, with no failed, skipped or cancelled cases. The existing
Regression workflow now runs this suite; actionlint passes. Exact source and log
hashes remain in `target/validation/pr3-history-request-ownership-r808`.

R810 exposed a preparation issue: opening a new SSE request for every one of the
31 turns reached the existing 30-per-minute opening budget. The corrected fixture
uses one actual subscription for the sequential preparation. R811 then passes the
history case against the unmodified serialization-patched R795 program: 31 actual
turns, latest 50 rows, explicit older paging and a complete 64-row transcript.
Log SHA-256 `9187b4b0c94c84931452b9d0d0026c2643be3eb1925ed13165f705bc6ab24a4e`.
The runtime concurrency, rate and request admission limits remain unchanged.

R812 passes **four** candidate Chromium cases: that window/paging flow, ten thread
switches with one active EventSource, five visibility cycles without interval
leaks, and an intentionally delayed real original-thread HTTP response across a
switch. Only the exact reviewed `useHistory.js` browser module was supplied by a
Playwright module route; all service, database, worker, transcript and other
browser paths remained actual. No transcript or API response was fabricated.
Log SHA-256 `cf6c048b4d794d4d1f498321f2611b820027d7e592589bf0f70506119a6be959`.
The process groups and postmaster markers were empty after normal cleanup in both
accepted browser packets. This candidate result does not accept a newly built
product, the separate Extension correction, or the remaining CI matrix.

## Newly built ordinary product

R813 cross-compiled the actual standalone CLI and worker with the reviewed history
module and canonical Extension readback. Job `f57d2003-c844-4ce5-9dae-1073704474bd`,
manifest `aa6b79c56f859b210d4c71dc00d1f4b9ef5a835b69ce32849116ee292283460a`.
The CLI has SHA-256
`3af124648ad86b23445207444a091139a8f87b8c3206791566864f529908be3a`.

R815 ran the four history/resource cases against that exact collected program,
its worker, Chromium and dedicated PostgreSQL, with no browser-module replacement.
All four passed, including the deliberately delayed real original-thread response.
The separate Extension lifecycle case failed after removal/reinstall: its API
returned success but PostgreSQL retained the removal tombstone. That independent
persistence defect does not turn the overall packet green. The packet reports
**4 passed, 1 failed**, log SHA-256
`3ad35e57c5c8e6349ec7a9b468c865666b89b43888c6bf0a988dc631dfffeb17`.
Normal cleanup left no invocation process group or postmaster marker. Preserve
`target/validation/pr3-extension-history-product-r815`; the Extension correction
requires its own rebuilt caller acceptance. These results do not close remaining
legacy Auth/engine CI cases or claim general frontend acceptance.
