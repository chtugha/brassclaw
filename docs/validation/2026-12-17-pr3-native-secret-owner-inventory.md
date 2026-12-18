# Native secret owner metadata inventory

The existing PostgreSQL SecretStore now retains encrypted owner metadata beside
each newly written secret, in the same transaction. This gives the authenticated
tenant lifecycle owner a bounded metadata inventory without issuing secret leases
or exposing raw material through a runtime listing Tool. No new table, migration,
workflow service, component, approval or public permission field is introduced.

The separate index purpose binds its physical store, index identity, exact target
and encrypted generation. The reader authenticates both index and target before
projecting custody metadata or filtering another logical tenant. Full original
scope is retained. Ordinary values prove only stable ownership/reference; their
indexed invocation does not establish an Auth original. Missing, stale, copied or
malformed indexes and unprovable historical rows remain opaque and unresolved.

Known owners can backfill only an already authenticated exact reference under
the existing secret locks. Backfill neither rewrites target bytes nor grants
runtime access. New ordinary/CAS/expiry writes, immutable custody, closure,
retirement and legacy upgrade maintain the index transactionally. A zero-row
closure UPDATE or legacy DELETE cannot be reported as a successful transition.
Index rows remain encrypted state for existing master-key replacement checks.

Pages inspect at most 100 actual target rows in a read-only repeatable-read
snapshot with stable key ordering. Their cursor is not a cross-page snapshot or
concurrency fence. An exhausted inventory is not `AuthOriginalsSettled`. The
existing Auth owners must retain and reconcile issuer effects, original closure,
late responses and unknown outcomes before public removal can finish.

The source is `c2a4ae668e4b0edbd590280228614def4f0045cc` plus seven
reviewed paths. Preparation R1660 retains 10,368 exact source entries. The
production panic check covers both complete changed production Rust paths,
reusing its eleven unchanged self-tests. Workspace formatting and 33 actual
architecture cases pass. Native R1662 and Linux R1663 strict all-target/all-feature
Secrets and Composition Clippy produce 41 affected artifacts on each host with
zero warnings/errors. Native strict log SHA-256:
`294fb380371d1df4bdec002e25ae468aa3655cd1e115f7dc2a495334666aec44`.

Seven new actual PostgreSQL regressions cover independent first writers; logical
tenant and stable-owner isolation; metadata-only access without leases; exact
unindexed/stale backfill; copied indexes and cross-physical-store ciphertext;
100-row pagination with malformed orphans; transactional original/retained/
ordinary/closure/retirement rollback; and genuine legacy capture/upgrade. R1658
already passed two unchanged cases. Its legacy fixture then failed because it
used an old unscoped key with `local_default` agent/project axes. The corrected
fixture explicitly removes those two axes for that historical row; production
scope checks stay intact. R1663 independently reuses only the two actual passes
whose complete helper/case source is unchanged and executes the other five.

R1663 executes 125 affected existing Composition callers successfully. R1667
reuses that exact programme, without recompilation, for six additional distinct
native gate/provider/lease/model/deployment callers: 131 distinct callers in all.
Discovery preserves the exact preceding 1,652 library names. The existing full
component-deployment case also checks immutable reference retention/reseeding
against the literal changed Secrets guide and contract. These two references
retain their existing development-only disposition; no installed uptake is
claimed. The temporary runtime source view is removed after process exit rather
than archived as another working tree.

Linux programme SHA-256: `853fa86f9e9fae8f55c9ff6bf7203bc9eee359e8301fa34447f018b7307e1023`.
Its actual split-debug files and executable are retained and independently
verified. Resource preparation retires only exact closed owned compiler caches
after preserving affected debug evidence and all emitted artifacts; the normal
codegen debug files remain. Dedicated PostgreSQL/test processes end before their
temporary resources are removed. Final notifications are actually received and
accepted, and the associated Screens have ended.

Independent receipts under the canonical Cargo target:
`pr3-owner-index-native-r1662/accepted.json`,
`pr3-owner-index-linux-continue-r1663/accepted.json` and
`pr3-owner-index-callers-r1667/accepted.json`.

This is native storage and affected-caller acceptance. The public uninstall hook
for all ExtensionOwned accounts in the authenticated tenant, private Auth-original
settlement and exact browser-retained removal selection remain connected work.
Shared/UserReusable/System credentials remain protected. Controlled issuer
fixtures do not establish live external Google dispatch or Chromium acceptance.
The complete published-c3 CI result is recorded separately; this local packet
does not claim the next published-head CI has passed.
