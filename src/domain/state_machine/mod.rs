mod data_export_state_machine;
mod email_verification_token_state_machine;
mod impersonation_session_state_machine;
mod ldap_directory_state_machine;
mod mfa_device_state_machine;
mod notification_preference_state_machine;
mod o_auth_provider_state_machine;
mod password_reset_token_state_machine;
mod resource_permission_state_machine;
mod saml_provider_state_machine;
mod security_event_state_machine;
mod session_limit_state_machine;
mod session_state_machine;
mod temporary_permission_state_machine;
mod user_o_auth_link_state_machine;
mod user_permission_state_machine;
mod user_saml_link_state_machine;
mod user_state_machine;

/// Shared error type for all state machines in this module
#[derive(Debug, Clone, thiserror::Error)]
pub enum StateMachineError {
    #[error("Invalid state: {0}")]
    InvalidState(String),

    #[error("Invalid transition: {0}")]
    InvalidTransition(String),

    #[error("Transition '{transition}' not allowed from state '{from}'")]
    TransitionNotAllowed { transition: String, from: String },

    #[error("Role '{role}' not authorized for transition '{transition}'")]
    RoleNotAuthorized { role: String, transition: String },

    #[error("Guard condition failed for transition '{0}'")]
    GuardFailed(String),

    #[error("Cannot transition from final state '{0}'")]
    FinalStateReached(String),
}

pub use data_export_state_machine::{
    DataExportState, DataExportStateMachine, DataExportTransition,
};
pub use email_verification_token_state_machine::{
    EmailVerificationTokenState, EmailVerificationTokenStateMachine,
    EmailVerificationTokenTransition,
};
pub use impersonation_session_state_machine::{
    ImpersonationSessionState, ImpersonationSessionStateMachine, ImpersonationSessionTransition,
};
pub use ldap_directory_state_machine::{
    LDAPDirectoryState, LDAPDirectoryStateMachine, LDAPDirectoryTransition,
};
pub use mfa_device_state_machine::{MFADeviceState, MFADeviceStateMachine, MFADeviceTransition};
pub use notification_preference_state_machine::{
    NotificationPreferenceState, NotificationPreferenceStateMachine,
    NotificationPreferenceTransition,
};
pub use o_auth_provider_state_machine::{
    OAuthProviderState, OAuthProviderStateMachine, OAuthProviderTransition,
};
pub use password_reset_token_state_machine::{
    PasswordResetTokenState, PasswordResetTokenStateMachine, PasswordResetTokenTransition,
};
pub use resource_permission_state_machine::{
    ResourcePermissionState, ResourcePermissionStateMachine, ResourcePermissionTransition,
};
pub use saml_provider_state_machine::{
    SAMLProviderState, SAMLProviderStateMachine, SAMLProviderTransition,
};
pub use security_event_state_machine::{
    SecurityEventState, SecurityEventStateMachine, SecurityEventTransition,
};
pub use session_limit_state_machine::{
    SessionLimitState, SessionLimitStateMachine, SessionLimitTransition,
};
pub use session_state_machine::{SessionState, SessionStateMachine, SessionTransition};
pub use temporary_permission_state_machine::{
    TemporaryPermissionState, TemporaryPermissionStateMachine, TemporaryPermissionTransition,
};
pub use user_o_auth_link_state_machine::{
    UserOAuthLinkState, UserOAuthLinkStateMachine, UserOAuthLinkTransition,
};
pub use user_permission_state_machine::{
    UserPermissionState, UserPermissionStateMachine, UserPermissionTransition,
};
pub use user_saml_link_state_machine::{
    UserSAMLLinkState, UserSAMLLinkStateMachine, UserSAMLLinkTransition,
};
pub use user_state_machine::{UserState, UserStateMachine, UserTransition};
