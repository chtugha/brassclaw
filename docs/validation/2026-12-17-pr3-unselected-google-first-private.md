# Native Google first-private preparation without installation provenance

The Native no-usage Google setup fallback previously wrote authenticated private
setup data before separately persisting its Auth flow. The existing native
Auth/Secret transaction now owns both writes. The installed setup method delegates
to the same owner with its exact selected manifest; the unselected method supplies
None and never adopts today's installation. External/filesystem/custom trait ports
retain their separate supported behavior.

For unselected native preparation, a pure pending flow carries the captured typed
usage and/or ExtensionOwned update-binding owner as negative removal keys. Acquire
those keys before the first flow/account/secret locks and retain them through the
actual COMMIT. Preserve exact bound account snapshot verification, first-writer
convergence and authenticated original readback before current checks. No new
component, primitive, persistence table, approval or public permission field is
introduced.

The actual Native public-facade fallback reaches this owner. An absent requester
does not gain access to ExtensionOwned accounts: the existing account lookup
continues to reject that case. Its new facade regression therefore uses a genuine
UserReusable account and proves atomicity through a forced final-flow SQL failure.
The trusted lower-owner binding-only regression separately proves removal fencing
for an Owned account without a declared usage. Negative keys grant no permission.

Source: `c3bd622741144424dd1089df705f87651eaad083` plus four reviewed Rust paths,
retained in preparation R1621. A fifth synchronized path is the independently
qualified thread Python fixture already committed at c3; it is not new Rust work.

- Native R1622 independently passes strict all-target/all-feature Composition
  Clippy, with 36 actual artifacts and no warnings/errors, plus workspace formatting.
  Output SHA-256:
  `1d1829f934632da5651c55ce8ea6c5b1ad98f0e9c808cfce0486a1a43ebd6d18`.
- Linux R1623 independently passes all 23 actual PostgreSQL cases, including
  four new first-private/facade cases and the applicable 19 prior callers, then
  strict all-target/all-feature Composition Clippy without warnings/errors.
  Actual library discovery is 1,644, preserving every preceding 1,640 name.
- The new behavior checks cover actual private/flow rollback and competing
  first-writer convergence; original recovery and refusal of new preparation after
  removal; the negative boundary held through the first actual flow COMMIT;
  binding-only Owned rejection; and the actual Native facade's joint first-write
  path for a reusable account, including preserved unrelated use after removal.
- The unchanged production panic checker finds no violations in the complete
  four changed Rust paths. Its unchanged eleven self-tests and unaffected
  architecture/Extensions prerequisites are reused.

Before compilation, Native R1619 retires only three inactive metadata units and
independently preserves 900 emitted artifacts. Linux R1618 preserves and verifies
3,731 split-debug originals plus 2,001 emitted artifacts while retiring exact own
closed caches, but fails its final planned-reserve postcondition because allocated
hardlinks do not equal released storage. R1620 independently verifies that evidence
and retires eighteen additional metadata-only units, establishing actual margin
above 9 GiB before R1623. No executable, original debug evidence or foreign process
is removed. These reserve jobs are not compiler/behavioral acceptance.

First-private Google completion alone does not complete DCR first-private or
registration publication, private Auth-original settlement, public tenant-wide
uninstall or the complete CI matrix. Controlled fixture material and a direct
facade call do not claim successful external issuer HTTP or a public browser run.

The actual Linux programme SHA-256 is
`b73d88bb7b5a6408495e2165a0f42ea8e63a8bdc3b26c98d271676e3e2006af1`.
Independent receipts: `pr3-unselected-google-first-linux-r1623/accepted.json` and
`pr3-unselected-google-first-native-r1622/accepted.json` under the canonical target.
The programme and 256 split-debug originals were retained and independently
verified; own PostgreSQL/test processes ended before temporary resource cleanup.
Both final notifications were actually received, accepted and their Screens ended.
