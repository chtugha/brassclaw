// Domain validation helpers are re-exported from `brassclaw_auth::domain` to
// avoid maintaining duplicate implementations.  All callers within this module
// continue to use `super::domain::{...}` imports unchanged.
pub(super) use brassclaw_auth::domain::{
    account_is_authorized_for_requester, recovery_projection_from_choice,
    recovery_projection_from_unconfigured_choices, update_account_from_request,
    validate_account_update_target, validate_credential_status_transition,
    validate_flow_update_binding, validate_manual_token_flow, validate_manual_token_update_binding,
    validate_new_credential_account, validate_selection_flow,
};
