// This directory's extension (hand-written; ADR-0031). The generated mod.rs pulls it in with
// include!, so its lines resolve against this directory.

// The DTO files metaphor.codegen.yaml declares user_owned: the generated index declares and
// re-exports nothing for them, so their declarations live here.

pub mod analytics_metric_dto;
pub mod notification_template_dto;
pub mod organization_permission_dto;
pub mod organization_role_dto;
pub mod password_policy_dto;
pub mod session_dto;
pub mod user_permission_dto;
pub mod workflow_definition_dto;

pub use analytics_metric_dto::{
    AnalyticsMetricListResponseDto, AnalyticsMetricResponseDto, AnalyticsMetricSummaryDto,
    CreateAnalyticsMetricDto, PatchAnalyticsMetricDto, UpdateAnalyticsMetricDto,
};
pub use notification_template_dto::{
    CreateNotificationTemplateDto, NotificationTemplateListResponseDto,
    NotificationTemplateResponseDto, NotificationTemplateSummaryDto, PatchNotificationTemplateDto,
    UpdateNotificationTemplateDto,
};
pub use organization_permission_dto::{
    CreateOrganizationPermissionDto, OrganizationPermissionListResponseDto,
    OrganizationPermissionResponseDto, OrganizationPermissionSummaryDto,
    PatchOrganizationPermissionDto, UpdateOrganizationPermissionDto,
};
pub use organization_role_dto::{
    CreateOrganizationRoleDto, OrganizationRoleListResponseDto, OrganizationRoleResponseDto,
    OrganizationRoleSummaryDto, PatchOrganizationRoleDto, UpdateOrganizationRoleDto,
};
pub use password_policy_dto::{
    CreatePasswordPolicyDto, PasswordPolicyListResponseDto, PasswordPolicyResponseDto,
    PasswordPolicySummaryDto, PatchPasswordPolicyDto, UpdatePasswordPolicyDto,
};
pub use session_dto::{
    CreateSessionDto, PatchSessionDto, SessionListResponseDto, SessionResponseDto,
    SessionSummaryDto, UpdateSessionDto,
};
pub use user_permission_dto::{
    CreateUserPermissionDto, PatchUserPermissionDto, UpdateUserPermissionDto,
    UserPermissionListResponseDto, UserPermissionResponseDto, UserPermissionSummaryDto,
};
pub use workflow_definition_dto::{
    CreateWorkflowDefinitionDto, PatchWorkflowDefinitionDto, UpdateWorkflowDefinitionDto,
    WorkflowDefinitionListResponseDto, WorkflowDefinitionResponseDto, WorkflowDefinitionSummaryDto,
};
