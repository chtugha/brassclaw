# PR #3: current PostgreSQL Extension activation readback

`PgExtensionInstallationStore::set_activation_state` writes the dedicated SQL
column, while its three readers previously decoded the older activation copy
inside `config`. An activated installation could therefore project as installed
and lose its active publication when the startup restoration owner reopened it.

All three readers now combine the current activation column with the existing
typed payload decoder. This also handles already persisted stale copies without
rewriting installation originals. The activation writer requires one affected
row: missing, foreign-tenant and soft-deleted installations cannot report a
successful state change. No schema, dependency, manifest or activation-policy
change is involved.

The new native regression uses the actual lifecycle facade to install and
activate the canonical Gmail package in its own temporary PostgreSQL instance.
It verifies that the SQL column is enabled while the original JSON copy remains
installed, then opens another store and checks get/list/enabled readers and the
facade projection. Fresh production restoration owners publish the enabled
package and keep the disabled package unpublished. Original manifest, health and
credential-binding metadata remain intact. Foreign, missing and removed state
writes must fail.

## Accepted execution

- R852 ran all **11 Extension library tests**, with no failures or ignores.
  Its wrapper returned one because it incorrectly expected the earlier complete
  package count of 116 from a library-only selection. `unit-result.json` preserves
  that failure and the successful actual execution; those tests were not repeated.
- R854 ran the remaining **105 integration tests** across the existing four
  targets, with no failures or ignores, then strict all-target Clippy for
  Extensions and Composition with `postgres,skills-db,test-support` (184.47s).
  Integration log SHA-256:
  `ea47a595be3265bba148d740421f83bfe8d575aefa523dabb879a0525127364e`;
  strict log:
  `4f2aaeec07cc6354f28bc8b6206b5ef1a45ef6318f4bbc54c2ab3b08fbc9218a`.
- R853 built the actual Composition library test program with Rust 1.98.1,
  test profile, `aarch64-apple-darwin` and those features in Modal. Job
  `aec20cb2-3a64-4b6f-a6d5-44c36c58a035`; source manifest
  `f4f0d743da3229fc6931813de4456a958cd7357a3bbc4fb2b2f7d2368e5ae243`.
  The verified collected Mach-O program is 437008048 bytes, SHA-256
  `ef7cd502b33f900742ad5a85547ed80d9e178cec34e22eb81a5d164541da9c6d`.
- R855 executed that program locally, selecting exactly the new activation
  regression and the existing native reinstall/identity/transaction regression.
  **Each passed once, with zero failures or ignores**, in 3.20s and 2.04s.
  Their log SHA-256 values are
  `b0f775be56dfdb614af6c145261a8f067b12584dbc6cc33165ab987472faad9e`
  and `e84ce4f45f393ac9adea37e0a2afa2ac878655e8fbdadf9c6f0d6d31d4749b60`.

Compilation and execution retain reviewed head `fb8ecf4b0` plus the actual two
Rust edits, with frozen source membership/bytes/modes and executable identities
verified before and after. The receipt is unembedded narrative added afterwards.
Unchanged architecture edges reuse the prior 33-case evidence. The two native
cases do not execute Monty, contact Gmail, restart the whole gateway process or
establish automatic credential cleanup on uninstall.

The native runner recorded no remaining postmasters, invocation-group children
or temporary-root processes after orderly cleanup; a separate process query was
empty. R853, R854 and R855 returned zero, their final notifications were accepted
and received, and their Screen sockets ended. Exact outputs, source attribution
and retained programs are under `target/validation/pr3-activation-readback-*` and
the original Modal job directory. R856 retired only audited closed compiler
analysis caches to meet the unchanged native fixture reserve; executable and
worker controls were retained.
