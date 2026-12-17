# Historical OAuth callback removal boundary

Historical native OAuth flows without `selected_installation` previously passed
through the installation helper without a removal lock. This change uses their
captured typed usage and ExtensionOwned update-binding owner only as negative
removal keys. It neither adopts the current installation nor creates provenance,
account permission or a new cleanup service. Known-generation behavior is retained.

Fresh callback admission and fresh account publication acquire those keys before
Auth flow/account locks and compare the captured immutable usage, update binding
and account snapshot again under the flow lock. An intervening metadata change
cannot substitute another usage after the original removal boundary was selected.
Original readback remains first; returned provider outcomes remain recorded before
fresh publication can be refused, without repeating the issuer exchange.

Validation source: local `5d55890ab90cc7148132209bbff78182e43b871e` plus the four
reviewed callback implementation/test paths, retained in preparation R1597.

- Native R1603 completes strict Composition Clippy for all targets/features:
  36 actual artifacts, no warnings/errors. Formatting passed in the interrupted
  same-source R1598 run and was reused. That first run stopped at the disk guard;
  it was not a compiler or behavioral pass.
- Linux R1608 independently passes all 19 selected actual PostgreSQL cases and
  strict Composition Clippy for all targets/features, with no warnings/errors.
  R1599 stopped at the resource guard before any behavioral case; it is not a
  compiler or test pass. R1608 continued identical source after bounded cleanup
  of own closed caches, preserving the executable and 256 split-debug files.
- The selected behavioral batch has 19 real PostgreSQL cases: 16 existing
  callback/Google/DCR caller cases and three additions. These cover removal
  refusing new dispatch while retaining late results and original readback,
  publication retaining its negative lock through the actual account commit,
  and coherent usage changes during a real lock wait failing without publication.
- The unchanged panic scanner finds no violations in the four changed paths;
  unchanged architecture/Extensions prerequisites are reused. All 1,637 preceding
  library names are preserved; actual discovery is 1,640, including exactly the
  three added regressions.

This scope does not complete first-private Google/DCR preparation, DCR registration
publication, private Auth-original settlement, tenant-wide public uninstall or the
complete GitHub CI matrix. Controlled returned issuer inputs do not establish
successful external Google HTTP dispatch. Earlier immutable receipts retain their
original scope.

The actual Linux Composition executable SHA-256 is
`9d8925e6477b0b9b2effaf73c64f9c3a28a1ab3e2277d069cd524a3f76e98f33`.
The independent receipts are `pr3-unselected-oauth-linux-continue-r1608/accepted.json`
and `pr3-unselected-oauth-native-continue-r1603/accepted.json` under the canonical
validation target. Both final notifications were actually received, accepted and
their Screen sessions ended. Own PostgreSQL/test processes ended before temporary
resource cleanup. Native check output SHA-256 is
`d06732613bd3b024d37c93772d3729a6d7e564a65f2476db8885acc451b74f7d`.
