# B1 supporting private-original digest cost repair

Status: implementation in progress; child of subplan 27's captured-policy CI
correction. Existing owners are the PostgreSQL private-Work integrity guards and
Composition's original authoring/capture path. No new workflow or authority.

1. Retain the actual failure and cost evidence. R208's unchanged L01 HTTP case
   fails before commit. R209's read-only samples identify the actual
   `PRIVATE_DEFINITION_INSERT` (statement MD5
   `ccecb8e5516ea796138fff3cebe55ba7`). R210's real PostgreSQL proof measures
   hashing its 10 MB UTF-8 input inside a 32-element aggregate at 1055 ms versus
   34 ms when hashing once. Null/empty/ASCII/UTF-8/escaped inputs agree. Preserve
   the original authoring deadline, policy caps, full input and real HTTP caller.
2. Audit the latest definitions, not overwritten historical migrations. At the
   reviewed V222 head, the live functions are protect_private_work_origin (V211),
   verify_private_preparation_original (V218), verify_private_terminal_original
   (V209), and verify_original_pure_case_failure (V211). They contain seven
   repeated digest-array expressions. Retain all other clauses, including V218's
   exact original-phase selection, root preparation, immutable identity and
   terminal effect/receipt custody checks.
3. Allocate V223 after rechecking the migration head. Add one immutable
   PL/pgSQL bytea-to-SHA256-JSON-array helper that computes the digest once.
   Do not use STRICT: the old null input yields 32 JSON null elements, not SQL
   NULL. Keep byte order and the SHA-256 width exactly unchanged. Use PL/pgSQL
   so SQL inlining cannot distribute the digest back into 32 evaluations.
   Replace only those seven expressions in CREATE OR REPLACE definitions.
   Never edit an applied migration or rewrite stored rows, formats or receipts.
4. Review the complete resulting function bodies against their live predecessors,
   allowing only the declared hash-expression replacements. Check tracked fresh
   migration and upgrade from V222, actual helper null/binary/UTF-8 equivalence,
   and preserved function attributes/trigger bindings. Existing original and
   forgery tests must continue to reach the genuine constraints.
5. Compile the actual affected migration consumers and run applicable strict
   lint. Use one immutable native test artifact, then run unchanged L01 plus
   focused private preparation/original/ACK/terminal/failure acceptance. Independent
   compilation and checks may run in separate Screen/Modal sessions. Count real
   selected tests and verify orderly owned PostgreSQL cleanup; no hidden retry,
   larger deadline, bypassed check or inferred success.
6. Document actual source/artifact identities and outcomes. Only after acceptance
   update the changelog and subplan 27, commit/push the scoped change and continue
   its remaining CI clusters. This optimization grants no approval and closes
   neither complete Q1 nor any Bob plan.
