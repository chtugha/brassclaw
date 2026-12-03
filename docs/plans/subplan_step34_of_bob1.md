# B1 supporting genuine Pure technical-failure SQL guard

Status: implementation in progress; nested prerequisite of subplans 31/33's
native acceptance, in subplan 27's existing Pure-case evidence owner.

1. R216 reproduces the exact earlier hosted memory-failure RowCount failure.
   R227/R230 retain its own PostgreSQL observations and server context. The
   actual failure INSERT repeatedly fails inside verify_original_pure_case_failure
   at `(f->'originals'-ARRAY[...])`: PostgreSQL attempts to parse the literal
   originals as JSON, returning invalid input syntax instead of retaining the
   genuine VM failure. Missing-table diagnostics before migration belong only to
   the read-only observer. Do not mask this with a wait or a synthetic failure.
2. Audit latest live guard definitions for the same unparenthesized JSON
   extraction/subtraction precedence. Add the next migration after actual V223;
   do not edit V211 or the already captured V223. Parenthesize extraction before
   removing allowed keys, preserving all exact native/case/invocation/context,
   receipt hashing, closed-field and immutable-evidence checks. No data rewrite.
3. Use a genuine failed original invocation to prove successful persistence and
   exact historical readback, preserved live root and no replay/approval.
   Challenge that real record with crossed identity, extra originals stage and
   altered native-receipt checksum. Require actual CHECK_VIOLATION plus the
   intended guard message, not duplicate-PK or malformed-JSON failure. Confirm
   original bytes/checksum and invocation counts remain unchanged.
4. Validate the actual migration bundle and affected code with strict lint and
   compiled native acceptance. Existing proper upgrade/claim/ACK/cold tests retain
   applicable scope; full L01 and Source handoff acceptance remain separate.
   Record original failures and orderly owned cleanup. No forced PG shutdown,
   skipped negative case, changed memory quota, deadline or approval grant.
5. Also close the encountered test-only Q1 preparation helper's uncertain-client
   custody through the existing TransactionClient before final integration; do
   not enable production Q1 submission. Its original API/COMMIT requirements stay.
   Update exact receipts/changelog/ledger only after the connected checks pass,
   then resume subplan 27 and B1. All Bob plans remain open.
