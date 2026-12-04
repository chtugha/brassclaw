# B1 support50 — private delivery prerequisite before native execution

Status: scoped correction accepted (R477/R478/R479). Parent27; follows support49.

The R452 same-ID/restoration fixture constructs a custom GlobalMontyDriver
without the admission pool that the production runtime already attaches.
Settlement correctly refuses the missing durable delivery owner, but only after
execution. Keep that defensive settlement check and fix the connected path.

1. Check pool availability inside drive_original_private's published result
   future, before private_host or drive_host. Keep the registered producer and
   normal result publication so a subscribed waiter receives the exact failure.
   Do not add a VM, retry, admission, timer or replacement settlement owner.
2. Extend the existing real same-ID capture/restoration native case. With its
   actual claimed original, require both drive and waiter to reject the absent
   pool. Verify claimed/one claim attempt/one admission/zero terminal and zero
   persisted Tool invocations; no SQL completion substitutes for a native ACK.
3. Explicitly acknowledge that stopped pre-dispatch producer after its waiter
   leaves. Attach the actual fixture pool through the existing builder, then
   execute the same retained claim under the original full success/restoration
   and Worker fallback assertions. This supervised configuration correction is
   permitted only after proven zero effects; no unknown task is retried and no
   claim or attempt count is reset.
4. Inspect the producer/waiter disposal and factory/settlement boundaries before
   compiling. Run strict all-target lint alongside the actual Modal test build;
   run the complete original native case with its ordinary worker and dedicated
   temporary PostgreSQL, authenticated source/artifacts and orderly cleanup.
5. Record exact outcomes and commit the scoped correction. Continue explicit
   development qualification and held-ACK shutdown fixtures, then profile20,
   phase19 and the remaining B1/B2/B3 work. Full CI/Main/Bob remain open.

Accepted: strict all-target lint and actual Modal build/verified collection pass.
The complete original same-ID/restoration case passes, including the real
missing-pool failure/waiter, zero effects, same-claim configuration repair,
original bytes/native delivery and Worker fallback. Dedicated PostgreSQL ends
cleanly, finals are received/accepted and Screens end. See
[the scoped receipt](../validation/2026-12-04-private-delivery-prerequisite.md).
