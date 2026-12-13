# PR 3: current browser resource ownership

The core CI job on `bd64e6f596bcf973c89c2ad921625b1e78de5151`
([job 151100471662](https://github.com/chtugha/brassclaw/actions/runs/49119884232/job/151100471662))
completed with 35 passes and 11 failures. All failures were in the historical
resource file, which called removed `addMessage`, `eventSource` and `jobEvents`
globals or selected the removed `#chat-input` control.

`test_dom_resource_limits.py` now exercises three current caller contracts:

- Real submissions produce 62 durable records. Automatic refresh renders the
  latest 50; explicit older paging restores all records. A further full reply
  returns the live view to 50 without truncating content or deleting the older
  records; reload and older paging recover all 64 records.
- Ten real sidebar thread switches retain exactly one open EventSource and only
  the selected transcript, without accumulating intervals. Starting a new chat
  releases the old subscription.
- Five visibility cycles close/reopen the actual stream, preserve the original
  reply and do not accumulate intervals.

The observer wraps standard browser resource APIs without changing requests,
responses or product state. Visibility events are controlled browser inputs.
This does not certify the old job-map implementation or a hard cap on explicitly
requested older history. No CI group was removed or skipped.

## Accepted execution

Screen `pr3-current-browser-resources-20261213-r778` ran the complete file in
Chromium: **3 passed, 0 failed**, 51.831237 seconds. Exact result and source
snapshot: `target/validation/pr3-current-e2e-r778/`. Test log SHA-256:
`81f8c5b6eafb227b560b1d87d1c7e3f20773b528b654b82eba62df60ff1113fb`.

Actual product SHA-256:
`e75b57440995f56b593f7ee0cd07f74aa83b5f94390ce4c79abe35a65e1f029b`;
actual worker SHA-256:
`8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.
Both were checked before and after the run. The dedicated PostgreSQL instance
stopped normally; remaining owned process groups and postmasters were empty.
Final notification was accepted and received in this chat; the exact Screen
socket directory confirmed the session ended.

Earlier R774–R776 failures retain their original results: omitted terminal
`next_cursor`, Markdown layout whitespace, and UI input trimming required test
fixture corrections. These were not production failures and are not counted as
passes. Existing accepted browser evidence remains scoped to its original files.
Dependency security and the other E2E matrix groups remain separate open gates.
