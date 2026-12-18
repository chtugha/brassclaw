# B1 checked subject reuse inside one authoring transaction

Status: implementation in progress; prerequisite of subplan 33's large joint
Skill/code acceptance. No changed deadline, capacity or review authority.

1. R237 reaches both original single-class submissions, then the joint subject
   deadline. The actual producer has already staged/verified its entire graph,
   but Source's input reader and selection verifier each restore that same large
   subject again. Reuse the owner's checked result only inside that transaction.
2. Introduce a nonconstructible, nonmutable checked submission carrying a borrow
   of its exact transaction. Issue it only after existing retention/read integrity,
   request link, graph and CAS checks. Reject use with any other transaction.
   Consuming it returns the ordinary immutable data without carrying authority.
3. Keep existing APIs and historical full readers. Add the checked queue handoff
   for the actual authoring caller; queue capture/bindings remain mandatory. Build
   the complete validator input through the same bounds/base/partner logic, and
   validate the selected programme against that exact original. Verify actual
   stored selection bytes, qualified prerequisites, definition and Ready seal.
   No public caller-supplied trusted flag or freely constructible subject shortcut.
4. Read the bounded original policy carrier with one materialized JSON parse,
   preserving /1-/4 format, malformed/present-field and original policy checks.
   Never replace the complete historical strict/hash/identity verification.
5. Review all callers/features/lifetimes before compiling. Run affected strict
   lint, real large joint HTTP acceptance and original/conflict/ACK/cancellation
   regressions with the corresponding immutable artifact. Add wrong-transaction
   rejection to the existing genuine original metadata acceptance. Record scopes;
   no full Q1, authored approval, platform or Bob completion claim.
6. Resume subplans 33/27 and then B1's remaining connected catalogue review.
