# PR #3: current Recipe lifecycle acceptance

The Engine tool-lifecycle module used the removed CodeAct startup and raw
Echo/Time provider surface. Its six cases now exercise the existing qualified
literal-reply workflow and current WebChat v2 history. No component, primitive,
permission or provider exposure was added. The existing text-only case remains.

The five migrated cases verify typed literal data (including quotes, Unicode,
newlines and source-like text), the actual nonempty provider advertisement's
absence of unqualified Echo/Time aliases, independent concurrent threads,
retained original reply references across ordered runs, and three completed
Recipe/model/Recipe turns. Literal matches must not call the model; the mixed
sequence must call it exactly once. New workflow cases require both the exact
finalized reply and a correlated completed SSE projection. Each uses the existing
managed gateway fixture independently, preserving production SSE opening limits
and the unchanged 120-second CI case deadline.

R875 executed the complete module: **6 passed, no failures or skips, 208.47
seconds**. Its log SHA-256 is
`fccca79f8a91bd308692c0405b19d34eff9f5cf780bac9d35e7f782fbf83e1cd`.
The reviewed source is `727cc9d168e5b27c8018ce1a78d48e0c667add80` plus
the module edit (SHA-256
`2e0d2e0f4b96d4b01a4def15378ece9077faebad069b8551be6be4fc8f65cd94`).
It reuses fresh R873 Modal product job
`b713a9c4-e83b-447f-801d-ddd8b94ffe8b`, executable SHA-256
`fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`.
All compiled inputs match that captured product. The receipt records the three
exact noncompiled differences: README, the accepted activation-restart case's
corrected assertion, and this lifecycle module.

Source membership, bytes, modes and artifact identities matched before and after
execution. Orderly fixture shutdown left no invocation-group process or
postmaster. Exit code was zero with no signal/error; the final notification was
accepted and received, and the Screen socket ended. The complete runner and
receipt are retained under `target/validation/pr3-current-recipe-lifecycle-r875`.

This establishes current workflow execution and transcript custody, not raw
Echo/Time functionality, the retired parallel Tool loop, per-step traces or the
complete Engine group. The failed positive raw-primitive probe R860 remains a
failed historical packet; the negative advertisement case does not replace it.
