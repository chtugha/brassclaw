# B1 acceptance infrastructure — page active-turn item observations

Status: required Screen notification repair; implementation/acceptance pending.
The r5 product build succeeded. Its helper cannot observe the long active turn:
the full newest-turn response exceeds the existing 16-MiB WebSocket bound.
The recorded state is `observation_error`, before any send boundary. Never
replay an uncertain message or call a failed observation successful delivery.

1. Preserve the existing uncommitted Screen upgrade. Inspect its actual code,
   tests and current local daemon schema; do not restore the retired protocol,
   Node runtime or a queue. The generated current schemas support
   `thread/turns/list` with `itemsView=notLoaded` and `thread/items/list` filtered
   by exact turn ID with opaque pagination cursors.
2. Verify those actual read-only methods on this current loaded chat. Record
   only identity/status/count/cursor-presence facts, not message/tool payloads,
   credentials or other chats' contents. No steer/start/canary message.
3. Read newest-turn metadata without its aggregate item bodies. For an active
   turn inspect every required item page, validating exact turn membership,
   item lifecycle, completion metadata and cursor progress. A known busy item
   permits deferral immediately; an idle conclusion requires complete paging.
   Never interpret a display summary, absent page or unknown status as idle.
4. Preserve the existing event-activity check, quiet interval, second observation
   and expectedTurnId send fence. Paging is bounded by the original RPC deadline;
   invalid/repeated cursors, missing/oversized data and changed runtime state are
   observation failures. Keep finite frame bounds, no payload truncation, blind
   send retry, new queue or tool interruption. Preserve pending original messages.
5. Extend the existing protocol/lifecycle tests with multi-page busy items, full
   empty/complete pages, cross-turn/duplicate/malformed metadata and cursor loops.
   Review all prerequisites of the uncommitted upgrade before including them in
   any commit; otherwise preserve the unrelated changes separately.
6. Use fresh real native test sessions for the already built r5 product. Check
   command result, notifier acceptance, actual chat receipt and Screen exit
   separately. Let the old bounded observation-only helper terminate normally;
   do not replay its message or interrupt another process. Then resume subplan
   12's two native failures and the remaining Bob work.

## Scoped protocol result, 2026-12-01

The local schema and actual loaded-chat probe confirmed metadata-only turn reads
plus exact-turn item pagination. All 18 Screen lifecycle/protocol cases passed;
fresh r5a/r6/r7/r8 final notifications were accepted, actually received and their
sessions ended. The old oversized-full-turn message was never replayed. The
finite frame/RPC boundaries, quiet interval and expectedTurnId fence remain.
The development-policy owner now describes this actual paging path. The earlier
uncommitted prerequisite protocol upgrade is preserved; complete staged-diff
review and packaging applicability remain required before its integration.
