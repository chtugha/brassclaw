# PR #3: current same-user OAuth thread isolation

The existing per-thread Auth case now creates two actual WebChat v2 threads for
the same authenticated user and starts independent original Google SetupOnly
flows through the current protected owner. Each response must contain its own
original flow/invocation/thread binding and authorization URL. Their flow IDs and
PKCE/state URLs must differ.

Reusing either original with the other thread must return HTTP 403 without
disclosing its authorization URL. Exact readback in the correct thread must
still return the unchanged original DTO for both flows. This exercises original
setup ownership, not cross-user scope, Gmail dispatch, chat-gate resolution,
provider callbacks/exchange or browser authorization.

Both this case and the existing original-client restart case reuse a small
function-owned configuration fixture over the existing managed gateway. The
fixture configures only its own process with synthetic host client values;
its parent managed owner retains normal startup/shutdown and PostgreSQL cleanup.
No issuer endpoint override or external authorization request is introduced.

R851 selected exactly these two methods in
`tests/e2e/scenarios/test_v2_gsuite_oauth_flow.py::TestGSuiteOAuthWireShape`:

- `test_oauth_start_route_is_reachable`: reaccept the actual original-client,
  PKCE URL, repeat and process-restart behavior after fixture extraction.
- `test_per_thread_auth_isolation`: verify both independent originals,
  cross-thread rejection and unchanged valid readback.

Result: **two passed, zero failed or skipped**, in 161.17 seconds total with the
unchanged 120-second limit for each case. Log SHA-256:
`ddb505e77b76376ec5a9b2a8899d8fbdf1a95bb836e11bc36497c1a794c453f2`.
R849's earlier single-case result remains historical; it is not counted as a
third distinct case here. Neighboring legacy cases and the Auth matrix remain.

The runner records reviewed head `19d8d48cc` and the older standalone R821
capture separately, with eight intentional source differences and complete
test-source/artifact checks before/after. Product/worker identities are shared
with the [original Google setup receipt](2026-12-13-pr3-current-google-setup-original.md).
The separate observation Rust correction is covered by R844, not claimed
compiled into the reused standalone product.

Both dedicated instances ended through ordinary fixture cleanup. No invocation-
group process or postmaster remained; a separate query found no associated
temporary-root process. The helper returned zero, its final message was accepted
and received, and its Screen socket ended. Exact result, source and logs remain
under `target/validation/pr3-current-google-isolation-r851/`.
