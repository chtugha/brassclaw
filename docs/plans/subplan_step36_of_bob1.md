# B1 private-definition constraint parsing

Status: implementation in progress; nested prerequisite of subplan 35's large
joint HTTP acceptance. Existing private-original persistence owner only.

1. R240 proves both large/node-heavy single subjects now succeed, while the
   joint subject still times out. R242's actual transaction reaches the private
   definition INSERT. Its four independent envelope CHECK constraints parse the
   complete large definition repeatedly: object, format, work UUID and original
   /2 size policy (five casts within that size expression alone).
2. Replace exactly those four envelope constraints in the next additive migration
   after V224 with one invoker-rights immutable non-inlineable PL/pgSQL predicate.
   Parse once; preserve object, both original format meanings, exact work ID and
   original /2 acknowledged policy/byte ceiling. Keep the independent full SHA
   constraint, all immutable triggers, domain guards, FKs and formats unchanged.
   Assert the four predecessor constraint identities before removal. Validate all
   existing rows through the new CHECK; no data/history rewrite or larger budget.
3. Use genuine V224 tracked-schema upgrade/replay to verify historical definitions,
   request/graph/claim/receipt custody and unchanged guard/trigger identities.
   Compare the new predicate with the old conjunction for null/legacy/current,
   malformed formats/IDs and captured-bound failures, including real stored
   definitions. Challenge actual rows with recomputed outer hashes so the exact
   other guards remain exercised, not just an early digest failure.
4. Review the connected Rust/SQL and existing captured policy owner before one
   necessary build. Run affected strict lint and actual large joint HTTP, original
   metadata/conflict/ACK/cancellation/native failure acceptance. Preserve any
   remaining failure and diagnose it; do not extend the unchanged 2000 ms budget.
5. Also finish the adjacent failure-fixture corrections from R235/R236/R243:
   keep the compute-failed original's one-second capture, restore the prior
   acknowledged budget only before the independent positive case, and target
   the escaped PortAnswer rather than the earlier raw observation INSERT.
   No manufactured completion, missing case, forced shutdown or larger watchdog.
6. Record exact scope/receipts, resume subplans 35/33/31/27, then the open Bob
   work. These technical repairs establish no full Q1 or authored approval.
