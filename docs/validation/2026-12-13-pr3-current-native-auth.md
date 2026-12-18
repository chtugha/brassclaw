# PR 3: current native Auth prerequisite checks

These four checks establish current Auth backend behavior on the patched serialization graph. They do not migrate or replace the failed legacy browser/HTTP matrix.

R816 reuses the exactly verified R807 libtest/worker and captured relevant source described in [the Extension receipt](2026-12-13-pr3-extension-manifest-readback.md). Each case owns a dedicated temporary PostgreSQL instance, encrypted test secrets and normal cleanup. All four pass with one executed test, zero failures and zero ignored per selector.

- `pg_auth_product_services::manual::tests::native_google_private_client_and_pkce_survive_restart_callback_and_refresh`: log SHA-256 `21792e6dda06f4cb3ec8ae2d1c80cda992be37ce0aef3a5c28cbca70df318f36`.
- `oauth_dcr::tests::native_rotated_refresh_binding_retains_exact_original_registration`: log SHA-256 `7414a7929419adeadec4c80bb82829f9f37304c0bf94876a5d07cd71750c8c2f`.
- `credential_cleanup_custody_tests::native_lifecycle_commits_account_and_exact_secret_closures_together_with_ack_readback`: log SHA-256 `17f8b173c0dbaab68a584784a88cbad118f3c246e87a824411505e8d086c2693`.
- `credential_cleanup_custody_tests::native_lifecycle_rejected_secret_close_rolls_back_account_and_keeps_original_handles`: log SHA-256 `0f213582fb8cd02d683e708cb328974efc614265a0f075552b82f27f1e8dc8e2`.

The Google case reconstructs services, retains the original private client and PKCE, runs the actual public callback router in process, refreshes the same account and cleans up its owned credentials. Issuer replies are controlled and continuation dispatch is a test no-op; this is not a live Google or whole ordinary Recipe claim. The MCP case preserves exact original DCR client binding through refresh-token rotation and rejects a different user. It does not execute the retired hosted proxy.

The cleanup cases use the actual Auth/PostgreSQL/secret owners: account state and exact secret closures remain atomic across lost COMMIT acknowledgement, and a rejected closure rolls back account revocation and preserves the original handles. This does not claim the Extension remove caller is automatically connected to that cleanup owner. User-reusable manual credentials remain distinct from Extension-owned accounts.

All case process groups, worker lists and postmaster markers were empty after normal cleanup. Screen exit code was zero; the final notification was accepted and received, and its socket ended. Exact commands, artifacts, source exclusions and results remain under `target/validation/pr3-auth-current-native-r816`.
