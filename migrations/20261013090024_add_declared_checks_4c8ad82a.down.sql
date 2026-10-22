-- Down: drop the declared rule constraints for sapiens module
ALTER TABLE IF EXISTS sapiens.workflow_action_executions DROP CONSTRAINT IF EXISTS ck_workflow_action_executions_retry_coun_efc980da__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_action_executions DROP CONSTRAINT IF EXISTS ck_workflow_action_executions_error_messag_f04b140a__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_action_executions DROP CONSTRAINT IF EXISTS ck_workflow_action_executions_duration_m_ab52248f__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_action_executions DROP CONSTRAINT IF EXISTS ck_workflow_action_executions_action_ord_9b71ccd5__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_action_executions DROP CONSTRAINT IF EXISTS ck_workflow_action_executions_workflow_actio_fb119f42__required;
ALTER TABLE IF EXISTS sapiens.workflow_action_executions DROP CONSTRAINT IF EXISTS ck_workflow_action_executions_workflow_execu_0d8f247c__required;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_timeout_minutes__invalid_timeout;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_error_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_timeout_minutes_positive__positive;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_progress_percentage_max__max;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_progress_percentage_min__min;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_total_actions_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_current_action_no_223755d5__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_workflow_definition_i_067f712e__required;
ALTER TABLE IF EXISTS sapiens.workflow_executions DROP CONSTRAINT IF EXISTS ck_workflow_executions_workflow_id_required__required;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_step_order__invalid_action_order;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_action_type__invalid_action_type;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_timeout_minutes_positive__positive;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_step_order_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_action_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_action_name_required__required;
ALTER TABLE IF EXISTS sapiens.workflow_actions DROP CONSTRAINT IF EXISTS ck_workflow_actions_workflow_definition_id_required__required;
ALTER TABLE IF EXISTS sapiens.workflow_definitions DROP CONSTRAINT IF EXISTS ck_workflow_definitions_trigger_type__invalid_trigger_type;
ALTER TABLE IF EXISTS sapiens.workflow_definitions DROP CONSTRAINT IF EXISTS ck_workflow_definitions_max_retries_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_definitions DROP CONSTRAINT IF EXISTS ck_workflow_definitions_timeout_minutes_positive__positive;
ALTER TABLE IF EXISTS sapiens.workflow_definitions DROP CONSTRAINT IF EXISTS ck_workflow_definitions_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_definitions DROP CONSTRAINT IF EXISTS ck_workflow_definitions_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_definitions DROP CONSTRAINT IF EXISTS ck_workflow_definitions_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_workflow_definitions_name_8d39bde6__unique') IS NOT NULL AND to_regclass('sapiens.idx_workflow_definitions_name') IS NULL THEN
        ALTER INDEX sapiens.uq_workflow_definitions_name_8d39bde6__unique RENAME TO idx_workflow_definitions_name;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_workflow_definitions_name__unique') IS NOT NULL AND to_regclass('sapiens.idx_workflow_definitions_name_metadata_deleted_at') IS NULL THEN
        ALTER INDEX sapiens.uq_workflow_definitions_name__unique RENAME TO idx_workflow_definitions_name_metadata_deleted_at;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_retry_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_error_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_duration_ms_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_step_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_step_name_required__required;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_step_number_positive__positive;
ALTER TABLE IF EXISTS sapiens.workflow_steps DROP CONSTRAINT IF EXISTS ck_workflow_steps_workflow_id_required__required;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_workflow_type__invalid_workflow_type;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_error_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_max_retries_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_retry_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_progress_percentage_max__max;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_progress_percentage_min__min;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_total_steps_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_current_step_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_title_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_title_required__required;
ALTER TABLE IF EXISTS sapiens.workflows DROP CONSTRAINT IF EXISTS ck_workflows_initiator_id_required__required;
DROP INDEX IF EXISTS sapiens.uq_user_saml_links_name_id__saml_user_already_linked;
DROP INDEX IF EXISTS sapiens.uq_user_saml_links_provider_id__duplicate_link;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_provider_id__provider_required;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_name_id__saml_user_id_required;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_session_index_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_name_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_name_id_required__required;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_provider_id_required__required;
ALTER TABLE IF EXISTS sapiens.user_saml_links DROP CONSTRAINT IF EXISTS ck_user_saml_links_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_user_saml_links_name_id__unique') IS NOT NULL AND to_regclass('sapiens.idx_user_saml_links_provider_id_name_id') IS NULL THEN
        ALTER INDEX sapiens.uq_user_saml_links_name_id__unique RENAME TO idx_user_saml_links_provider_id_name_id;
    END IF;
END $$;

ALTER TABLE IF EXISTS user_roles DROP CONSTRAINT IF EXISTS ck_user_roles_role_id_required__required;
ALTER TABLE IF EXISTS user_roles DROP CONSTRAINT IF EXISTS ck_user_roles_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('uq_user_roles_role_id__unique') IS NOT NULL AND to_regclass('idx_user_roles_user_id_role_id') IS NULL THEN
        ALTER INDEX uq_user_roles_role_id__unique RENAME TO idx_user_roles_user_id_role_id;
    END IF;
END $$;

DROP INDEX IF EXISTS uq_user_permissions_permission_id__duplicate_grant;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_resource_id__incomplete_resource_scope;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_user_id__self_grant_prohibited;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_reason__reason_required;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_revoked_reason_max_length__max_length;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_resource_type_max_length__max_length;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_resource_id_max_length__max_length;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_reason_max_length__max_length;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_reason_min_length__min_length;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_reason_required__required;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_granted_by_required__required;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_permission_id_required__required;
ALTER TABLE IF EXISTS user_permissions DROP CONSTRAINT IF EXISTS ck_user_permissions_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('uq_user_permissions_permission_id__unique') IS NOT NULL AND to_regclass('idx_user_permissions_user_id_permission_id') IS NULL THEN
        ALTER INDEX uq_user_permissions_permission_id__unique RENAME TO idx_user_permissions_user_id_permission_id;
    END IF;
END $$;

DROP INDEX IF EXISTS sapiens.uq_profiles_user_id__profile_exists;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_gender__invalid_gender;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_profile_picture_url__invalid_url_format;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_phone_number__invalid_phone_format;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_first_name__first_name_required;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_profile_picture_url_url__url;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_profile_picture_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_last_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_middle_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_first_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.profiles DROP CONSTRAINT IF EXISTS ck_profiles_first_name_required__required;
DROP INDEX IF EXISTS uq_users_username__username_already_exists;
DROP INDEX IF EXISTS uq_users_email__email_already_exists;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_username__invalid_username_format;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_failed_login_attempts_non_negative__non_negative;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_email_email__email;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_email_required__required;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_username_pattern__pattern;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_username_max_length__max_length;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_username_min_length__min_length;
ALTER TABLE IF EXISTS users DROP CONSTRAINT IF EXISTS ck_users_username_required__required;
DO $$
BEGIN
    IF to_regclass('uq_users_email_8a8753c7__unique') IS NOT NULL AND to_regclass('idx_users_email') IS NULL THEN
        ALTER INDEX uq_users_email_8a8753c7__unique RENAME TO idx_users_email;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('uq_users_username_4eaf15b9__unique') IS NOT NULL AND to_regclass('idx_users_username') IS NULL THEN
        ALTER INDEX uq_users_username_4eaf15b9__unique RENAME TO idx_users_username;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('uq_users_username__unique') IS NOT NULL AND to_regclass('idx_users_username_metadata_deleted_at') IS NULL THEN
        ALTER INDEX uq_users_username__unique RENAME TO idx_users_username_metadata_deleted_at;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('uq_users_email__unique') IS NOT NULL AND to_regclass('idx_users_email_metadata_deleted_at') IS NULL THEN
        ALTER INDEX uq_users_email__unique RENAME TO idx_users_email_metadata_deleted_at;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_revoked_at__permission_revoked;
ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_reason__reason_required;
ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_expires_at__invalid_expiration;
ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_granted_by_required__required;
ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_permission_id_required__required;
ALTER TABLE IF EXISTS sapiens.temporary_permissions DROP CONSTRAINT IF EXISTS ck_temporary_permissions_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.system_settings DROP CONSTRAINT IF EXISTS ck_system_settings_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.system_settings DROP CONSTRAINT IF EXISTS ck_system_settings_key_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.system_settings DROP CONSTRAINT IF EXISTS ck_system_settings_key_min_length__min_length;
ALTER TABLE IF EXISTS sapiens.system_settings DROP CONSTRAINT IF EXISTS ck_system_settings_key_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_system_settings_key__unique') IS NOT NULL AND to_regclass('sapiens.idx_system_settings_key') IS NULL THEN
        ALTER INDEX sapiens.uq_system_settings_key__unique RENAME TO idx_system_settings_key;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessio_590aa337__invalid_per_device_limit;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessions__max_sessions_exceeded;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessions__invalid_max_sessions;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_current_session_count__e1c2c1a7__non_negative;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessions_per_device_max__max;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessions_per_device_min__min;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessions_max__max;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_max_sessions_min__min;
ALTER TABLE IF EXISTS sapiens.session_limits DROP CONSTRAINT IF EXISTS ck_session_limits_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_session_limits_user_id__unique') IS NOT NULL AND to_regclass('sapiens.idx_session_limits_user_id') IS NULL THEN
        ALTER INDEX sapiens.uq_session_limits_user_id__unique RENAME TO idx_session_limits_user_id;
    END IF;
END $$;

DROP INDEX IF EXISTS sapiens.uq_sessions_token_hash__token_hash_collision;
ALTER TABLE IF EXISTS sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_device_fingerprint_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_token_hash_length__length;
ALTER TABLE IF EXISTS sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_token_hash_required__required;
ALTER TABLE IF EXISTS sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_sessions_token_hash__unique') IS NOT NULL AND to_regclass('sapiens.idx_sessions_token_hash') IS NULL THEN
        ALTER INDEX sapiens.uq_sessions_token_hash__unique RENAME TO idx_sessions_token_hash;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_resolved__resolution_notes_required;
ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_severity__invalid_severity;
ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_event_type__event_type_required;
ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_resolution_notes_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.security_events DROP CONSTRAINT IF EXISTS ck_security_events_ip_address_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_name_id_format__name_id_format_invalid;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_status__certificate_required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_entity_id__entity_id_required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_name__name_required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_name_id_format_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_sls_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_acs_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_acs_url_required__required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_certificate_required__required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_slo_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_sso_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_sso_url_required__required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_entity_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_entity_id_required__required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_display_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_display_name_required__required;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.saml_providers DROP CONSTRAINT IF EXISTS ck_saml_providers_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_saml_providers_name__unique') IS NOT NULL AND to_regclass('sapiens.idx_saml_providers_name') IS NULL THEN
        ALTER INDEX sapiens.uq_saml_providers_name__unique RENAME TO idx_saml_providers_name;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_saml_providers_entity_id__unique') IS NOT NULL AND to_regclass('sapiens.idx_saml_providers_entity_id') IS NULL THEN
        ALTER INDEX sapiens.uq_saml_providers_entity_id__unique RENAME TO idx_saml_providers_entity_id;
    END IF;
END $$;

ALTER TABLE IF EXISTS role_permissions DROP CONSTRAINT IF EXISTS ck_role_permissions_permission_id_required__required;
ALTER TABLE IF EXISTS role_permissions DROP CONSTRAINT IF EXISTS ck_role_permissions_role_id_required__required;
DO $$
BEGIN
    IF to_regclass('uq_role_permissions_permission_id__unique') IS NOT NULL AND to_regclass('idx_role_permissions_role_id_permission_id') IS NULL THEN
        ALTER INDEX uq_role_permissions_permission_id__unique RENAME TO idx_role_permissions_role_id_permission_id;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_renewal_period_days_max__max;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_renewal_period_days_min__min;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_usage_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_priority_max__max;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_priority_min__min;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_assigned_by_required__required;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_role_id_required__required;
ALTER TABLE IF EXISTS sapiens.role_assignments DROP CONSTRAINT IF EXISTS ck_role_assignments_user_id_required__required;
DROP INDEX IF EXISTS uq_roles_name__role_name_exists;
ALTER TABLE IF EXISTS roles DROP CONSTRAINT IF EXISTS ck_roles_name__reserved_role_name;
ALTER TABLE IF EXISTS roles DROP CONSTRAINT IF EXISTS ck_roles_name__role_name_not_uppercase;
ALTER TABLE IF EXISTS roles DROP CONSTRAINT IF EXISTS ck_roles_description_max_length__max_length;
ALTER TABLE IF EXISTS roles DROP CONSTRAINT IF EXISTS ck_roles_name_max_length__max_length;
ALTER TABLE IF EXISTS roles DROP CONSTRAINT IF EXISTS ck_roles_name_required__required;
DO $$
BEGIN
    IF to_regclass('uq_roles_name_8d39bde6__unique') IS NOT NULL AND to_regclass('idx_roles_name') IS NULL THEN
        ALTER INDEX uq_roles_name_8d39bde6__unique RENAME TO idx_roles_name;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('uq_roles_name__unique') IS NOT NULL AND to_regclass('idx_roles_name_metadata_deleted_at') IS NULL THEN
        ALTER INDEX uq_roles_name__unique RENAME TO idx_roles_name_metadata_deleted_at;
    END IF;
END $$;

DROP INDEX IF EXISTS sapiens.uq_resource_permissions_granted_to_role_id__duplicate_grant;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_expires_at__invalid_expiration;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_resource_id__resource_id_required;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_resource_type__resource_type_required;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_granted__ac10a7b7__invalid_grant_target;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_granted_by_required__required;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_resource_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_resource_id_required__required;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_resource_type_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_resource_type_required__required;
ALTER TABLE IF EXISTS sapiens.resource_permissions DROP CONSTRAINT IF EXISTS ck_resource_permissions_permission_id_required__required;
ALTER TABLE IF EXISTS sapiens.permission_conflicts DROP CONSTRAINT IF EXISTS ck_permission_conflicts_conflicting_entity_i_0becf24b__required;
ALTER TABLE IF EXISTS sapiens.permission_conflicts DROP CONSTRAINT IF EXISTS ck_permission_conflicts_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.permission_conflicts DROP CONSTRAINT IF EXISTS ck_permission_conflicts_conflict_type_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.permission_conflicts DROP CONSTRAINT IF EXISTS ck_permission_conflicts_conflict_type_required__required;
DROP INDEX IF EXISTS uq_permissions_name__permission_exists;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_name__invalid_permission_format;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_action_pattern__pattern;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_action_max_length__max_length;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_action_required__required;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_resource_pattern__pattern;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_resource_max_length__max_length;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_resource_required__required;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_description_max_length__max_length;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_name_pattern__pattern;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_name_max_length__max_length;
ALTER TABLE IF EXISTS permissions DROP CONSTRAINT IF EXISTS ck_permissions_name_required__required;
DO $$
BEGIN
    IF to_regclass('uq_permissions_name_8d39bde6__unique') IS NOT NULL AND to_regclass('idx_permissions_name') IS NULL THEN
        ALTER INDEX uq_permissions_name_8d39bde6__unique RENAME TO idx_permissions_name;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('uq_permissions_action__unique') IS NOT NULL AND to_regclass('idx_permissions_resource_action_metadata_deleted_at') IS NULL THEN
        ALTER INDEX uq_permissions_action__unique RENAME TO idx_permissions_resource_action_metadata_deleted_at;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('uq_permissions_name__unique') IS NOT NULL AND to_regclass('idx_permissions_name_metadata_deleted_at') IS NULL THEN
        ALTER INDEX uq_permissions_name__unique RENAME TO idx_permissions_name_metadata_deleted_at;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.password_reset_verification_details DROP CONSTRAINT IF EXISTS ck_password_reset_verification_details_dev_e508aa0b__max_length;
ALTER TABLE IF EXISTS sapiens.password_reset_verification_details DROP CONSTRAINT IF EXISTS ck_password_reset_verification_details_ver_efabcdfd__max_length;
ALTER TABLE IF EXISTS sapiens.password_reset_verification_details DROP CONSTRAINT IF EXISTS ck_password_reset_verification_details_v_c33ef478__non_negative;
DROP INDEX IF EXISTS sapiens.uq_password_reset_tokens_token_hash__token_hash_collision;
ALTER TABLE IF EXISTS sapiens.password_reset_tokens DROP CONSTRAINT IF EXISTS ck_password_reset_tokens_token_hash_length__length;
ALTER TABLE IF EXISTS sapiens.password_reset_tokens DROP CONSTRAINT IF EXISTS ck_password_reset_tokens_token_hash_required__required;
ALTER TABLE IF EXISTS sapiens.password_reset_tokens DROP CONSTRAINT IF EXISTS ck_password_reset_tokens_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_password_reset_tokens_token_hash__unique') IS NOT NULL AND to_regclass('sapiens.idx_password_reset_tokens_token_hash') IS NULL THEN
        ALTER INDEX sapiens.uq_password_reset_tokens_token_hash__unique RENAME TO idx_password_reset_tokens_token_hash;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.password_reset_security DROP CONSTRAINT IF EXISTS ck_password_reset_security_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.password_reset_security DROP CONSTRAINT IF EXISTS ck_password_reset_security_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.password_reset_security DROP CONSTRAINT IF EXISTS ck_password_reset_security_attempts_remaining_min__min;
ALTER TABLE IF EXISTS sapiens.password_reset_security DROP CONSTRAINT IF EXISTS ck_password_reset_security_max_attempts_max__max;
ALTER TABLE IF EXISTS sapiens.password_reset_security DROP CONSTRAINT IF EXISTS ck_password_reset_security_max_attempts_min__min;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_ip_address_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_device_fingerprint_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_attempts_remaining_min__min;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_max_attempts_max__max;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_max_attempts_min__min;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_email_email__email;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_email_required__required;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_token_hash_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_token_hash_required__required;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_token_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_token_required__required;
ALTER TABLE IF EXISTS sapiens.password_resets DROP CONSTRAINT IF EXISTS ck_password_resets_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_password_resets_token_hash__unique') IS NOT NULL AND to_regclass('sapiens.idx_password_resets_token_hash') IS NULL THEN
        ALTER INDEX sapiens.uq_password_resets_token_hash__unique RENAME TO idx_password_resets_token_hash;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_password_resets_token__unique') IS NOT NULL AND to_regclass('sapiens.idx_password_resets_token') IS NULL THEN
        ALTER INDEX sapiens.uq_password_resets_token__unique RENAME TO idx_password_resets_token;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.password_requirements DROP CONSTRAINT IF EXISTS ck_password_requirements_min_entropy_bits_max__max;
ALTER TABLE IF EXISTS sapiens.password_requirements DROP CONSTRAINT IF EXISTS ck_password_requirements_min_entropy_bits_min__min;
ALTER TABLE IF EXISTS sapiens.password_requirements DROP CONSTRAINT IF EXISTS ck_password_requirements_max_length_max__max;
ALTER TABLE IF EXISTS sapiens.password_requirements DROP CONSTRAINT IF EXISTS ck_password_requirements_max_length_min__min;
ALTER TABLE IF EXISTS sapiens.password_requirements DROP CONSTRAINT IF EXISTS ck_password_requirements_min_length_max__max;
ALTER TABLE IF EXISTS sapiens.password_requirements DROP CONSTRAINT IF EXISTS ck_password_requirements_min_length_min__min;
ALTER TABLE IF EXISTS sapiens.password_policies DROP CONSTRAINT IF EXISTS ck_password_policies_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_policies DROP CONSTRAINT IF EXISTS ck_password_policies_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_password_policies_org_unit_id__unique') IS NOT NULL AND to_regclass('sapiens.idx_password_policies_org_unit_id') IS NULL THEN
        ALTER INDEX sapiens.uq_password_policies_org_unit_id__unique RENAME TO idx_password_policies_org_unit_id;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.password_history_settings DROP CONSTRAINT IF EXISTS ck_password_history_settings_history_count_max__max;
ALTER TABLE IF EXISTS sapiens.password_history_settings DROP CONSTRAINT IF EXISTS ck_password_history_settings_history_count_min__min;
ALTER TABLE IF EXISTS sapiens.password_history DROP CONSTRAINT IF EXISTS ck_password_history_password_hash_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_history DROP CONSTRAINT IF EXISTS ck_password_history_password_hash_required__required;
ALTER TABLE IF EXISTS sapiens.password_history DROP CONSTRAINT IF EXISTS ck_password_history_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.password_expiration_settings DROP CONSTRAINT IF EXISTS ck_password_expiration_settings_grace_logins_max__max;
ALTER TABLE IF EXISTS sapiens.password_expiration_settings DROP CONSTRAINT IF EXISTS ck_password_expiration_settings_grace_logins_min__min;
ALTER TABLE IF EXISTS sapiens.password_expiration_settings DROP CONSTRAINT IF EXISTS ck_password_expiration_settings_warning_days_max__max;
ALTER TABLE IF EXISTS sapiens.password_expiration_settings DROP CONSTRAINT IF EXISTS ck_password_expiration_settings_warning_days_min__min;
ALTER TABLE IF EXISTS sapiens.password_expiration_settings DROP CONSTRAINT IF EXISTS ck_password_expiration_settings_max_age_days_max__max;
ALTER TABLE IF EXISTS sapiens.password_expiration_settings DROP CONSTRAINT IF EXISTS ck_password_expiration_settings_max_age_days_min__min;
ALTER TABLE IF EXISTS sapiens.password_creation_contexts DROP CONSTRAINT IF EXISTS ck_password_creation_contexts_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_creation_contexts DROP CONSTRAINT IF EXISTS ck_password_creation_contexts_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.password_creation_contexts DROP CONSTRAINT IF EXISTS ck_password_creation_contexts_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.organization_users DROP CONSTRAINT IF EXISTS ck_organization_users_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.organization_roles DROP CONSTRAINT IF EXISTS ck_organization_roles_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.organization_roles DROP CONSTRAINT IF EXISTS ck_organization_roles_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.organization_roles DROP CONSTRAINT IF EXISTS ck_organization_roles_name_required__required;
ALTER TABLE IF EXISTS sapiens.organization_permissions DROP CONSTRAINT IF EXISTS ck_organization_permissions_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.organization_permissions DROP CONSTRAINT IF EXISTS ck_organization_permissions_granted_by_required__required;
ALTER TABLE IF EXISTS sapiens.organization_permissions DROP CONSTRAINT IF EXISTS ck_organization_permissions_resource_type__c999a3ad__max_length;
ALTER TABLE IF EXISTS sapiens.organization_permissions DROP CONSTRAINT IF EXISTS ck_organization_permissions_permission_nam_22ae4153__max_length;
ALTER TABLE IF EXISTS sapiens.organization_permissions DROP CONSTRAINT IF EXISTS ck_organization_permissions_permission_id_required__required;
DROP INDEX IF EXISTS sapiens.uq_user_oauth_links_oaut_f1810a85__provider_user_already_linked;
DROP INDEX IF EXISTS sapiens.uq_user_oauth_links_oauth_provider_id__provider_already_linked;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_email__invalid_provider_email;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_user_id__missing_provider_user_id;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_username_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_email_email__email;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_email_required__required;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_user_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_provider_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_oauth_provider_id_required__required;
ALTER TABLE IF EXISTS sapiens.user_oauth_links DROP CONSTRAINT IF EXISTS ck_user_oauth_links_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_user_oauth_links_oauth_provider_id__unique') IS NOT NULL AND to_regclass('sapiens.idx_user_oauth_links_provider_user_id_oauth_provider_i_5bc855b0') IS NULL THEN
        ALTER INDEX sapiens.uq_user_oauth_links_oauth_provider_id__unique RENAME TO idx_user_oauth_links_provider_user_id_oauth_provider_i_5bc855b0;
    END IF;
END $$;

DROP INDEX IF EXISTS sapiens.uq_oauth_providers_provider_name__provider_already_exists;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_scopes__empty_scopes;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_redirect_uri__invalid_redirect_uri;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_client_id__incomplete_configuration;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_user_info_url_url__url;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_user_info_url_required__required;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_token_url_url__url;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_token_url_required__required;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_authorization_url_url__url;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_authorization_url_required__required;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_redirect_uri_url__url;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_redirect_uri_required__required;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_client_secret_required__required;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_client_id_required__required;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_display_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.oauth_providers DROP CONSTRAINT IF EXISTS ck_oauth_providers_display_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_oauth_providers_provider_name_028e4df2__unique') IS NOT NULL AND to_regclass('sapiens.idx_oauth_providers_provider_name') IS NULL THEN
        ALTER INDEX sapiens.uq_oauth_providers_provider_name_028e4df2__unique RENAME TO idx_oauth_providers_provider_name;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_oauth_providers_provider_name__unique') IS NOT NULL AND to_regclass('sapiens.idx_oauth_providers_provider_name_metadata_deleted_at') IS NULL THEN
        ALTER INDEX sapiens.uq_oauth_providers_provider_name__unique RENAME TO idx_oauth_providers_provider_name_metadata_deleted_at;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_pref_429ca2b3__invalid_digest_frequency;
ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_preferences_quiet__d7e855ae__max_length;
ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_preferences_quiet__16dcadf0__max_length;
ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_preferences_quiet__3c14f5eb__max_length;
ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_preferences_notifi_35997216__max_length;
ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_preferences_notifica_7348f5a6__required;
ALTER TABLE IF EXISTS sapiens.sapiens_notification_preferences DROP CONSTRAINT IF EXISTS ck_sapiens_notification_preferences_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_sapiens_notification_preferences_user_id__unique') IS NOT NULL AND to_regclass('sapiens.idx_sapiens_notification_preferences_user_id') IS NULL THEN
        ALTER INDEX sapiens.uq_sapiens_notification_preferences_user_id__unique RENAME TO idx_sapiens_notification_preferences_user_id;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_sapiens_notification_preferences_notification_type__unique') IS NOT NULL AND to_regclass('sapiens.idx_sapiens_notification_preferences_user_id_notification_type') IS NULL THEN
        ALTER INDEX sapiens.uq_sapiens_notification_preferences_notification_type__unique RENAME TO idx_sapiens_notification_preferences_user_id_notification_type;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.notification_logs DROP CONSTRAINT IF EXISTS ck_notification_logs_external_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notification_logs DROP CONSTRAINT IF EXISTS ck_notification_logs_error_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notification_logs DROP CONSTRAINT IF EXISTS ck_notification_logs_recipient_type_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notification_logs DROP CONSTRAINT IF EXISTS ck_notification_logs_recipient_type_required__required;
ALTER TABLE IF EXISTS sapiens.notification_templates DROP CONSTRAINT IF EXISTS ck_notification_templates_language_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notification_templates DROP CONSTRAINT IF EXISTS ck_notification_templates_message_template_required__required;
ALTER TABLE IF EXISTS sapiens.notification_templates DROP CONSTRAINT IF EXISTS ck_notification_templates_subject_template_38cbbe56__max_length;
ALTER TABLE IF EXISTS sapiens.notification_templates DROP CONSTRAINT IF EXISTS ck_notification_templates_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notification_templates DROP CONSTRAINT IF EXISTS ck_notification_templates_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_notification_templates_name_8d39bde6__unique') IS NOT NULL AND to_regclass('sapiens.idx_notification_templates_name') IS NULL THEN
        ALTER INDEX sapiens.uq_notification_templates_name_8d39bde6__unique RENAME TO idx_notification_templates_name;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_notification_templates_name__unique') IS NOT NULL AND to_regclass('sapiens.idx_notification_templates_name_metadata_deleted_at') IS NULL THEN
        ALTER INDEX sapiens.uq_notification_templates_name__unique RENAME TO idx_notification_templates_name_metadata_deleted_at;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_priority__invalid_priority;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_channel__invalid_channel;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_category_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_action_text_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_action_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_message_required__required;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_title_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_title_required__required;
ALTER TABLE IF EXISTS sapiens.notifications DROP CONSTRAINT IF EXISTS ck_notifications_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_data_retention_hours_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_data_retention_hours_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_performance_score_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_performance_score_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_extension_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_idle_timeout_minutes_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_idle_timeout_minutes_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_max_duration_minutes_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_max_duration_minutes_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_city_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_region_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_country_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_fingerprint_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_ip_address_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_ip_address_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_termination_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_max_attempts_allowed_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_max_attempts_allowed_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_verification_attempts_no_290506ce__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_ip_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_ip_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_additional_factors_required_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_session_hash_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_session_hash_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_session_token_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_session_token_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_id_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_mfa_sessions_session_hash__unique') IS NOT NULL AND to_regclass('sapiens.idx_mfa_sessions_session_hash') IS NULL THEN
        ALTER INDEX sapiens.uq_mfa_sessions_session_hash__unique RENAME TO idx_mfa_sessions_session_hash;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_mfa_sessions_session_token__unique') IS NOT NULL AND to_regclass('sapiens.idx_mfa_sessions_session_token') IS NULL THEN
        ALTER INDEX sapiens.uq_mfa_sessions_session_token__unique RENAME TO idx_mfa_sessions_session_token;
    END IF;
END $$;

DROP INDEX IF EXISTS sapiens.uq_mfa_devices_device_name__duplicate_device_name;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_secret__secret_required;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_device_name__device_name_required;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_backup_codes_data__backup_codes_not_stored;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_lock_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_failed_verifications_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_successful_verifications__10cf186d__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_usage_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_verification_attempts_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_enrollment_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_enrollment_ip_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_enrollment_ip_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_trusted_duration_hours_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_trusted_duration_hours_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_app_version_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_operating_system_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_model_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_manufacturer_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_device_fingerprint_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_push_token_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_hardware_key_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_secret_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_totp_secret_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_email_address_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_phone_number_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_device_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_devices DROP CONSTRAINT IF EXISTS ck_mfa_devices_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_data_retention_days_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_data_retention_days_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_grace_period_hours_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_grace_period_hours_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_revocation_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_consumption_attempts_db6eeb4e__non_negative;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_usage_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_usage_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_used_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_used_ip_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_algorithm_version_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_generation_ip_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_generation_ip_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_index_max__max;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_index_min__min;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_hash_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_hash_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_batch_id_required__required;
ALTER TABLE IF EXISTS sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_sync_inter_c7a8da1c__sync_interval_too_long;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_sync_interv_0afc7dfc__invalid_sync_interval;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_use_ssl__encryption_required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_port__invalid_port;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_name__name_required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_sync_interval_minutes_min__min;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_search_base_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_search_base_required__required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_bind_password_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_bind_password_required__required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_bind_dn_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_bind_dn_required__required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_port_max__max;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_port_min__min;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_host_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_host_required__required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_display_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_display_name_required__required;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.ldap_directories DROP CONSTRAINT IF EXISTS ck_ldap_directories_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_ldap_directories_name__unique') IS NOT NULL AND to_regclass('sapiens.idx_ldap_directories_name') IS NULL THEN
        ALTER INDEX sapiens.uq_ldap_directories_name__unique RENAME TO idx_ldap_directories_name;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_ciphertext_required__required;
ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_key_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_key_id_required__required;
ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_account_ref_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_account_ref_required__required;
ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_provider_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.integration_credentials DROP CONSTRAINT IF EXISTS ck_integration_credentials_provider_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_integration_credentials_purpose__unique') IS NOT NULL AND to_regclass('sapiens.idx_integration_credentials_provider_account_ref_purpose') IS NULL THEN
        ALTER INDEX sapiens.uq_integration_credentials_purpose__unique RENAME TO idx_integration_credentials_provider_account_ref_purpose;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_max_durati_7d0ef55e__invalid_duration;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_reason__reason_required;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_session_c3bc0c51__self_impersonation_forbidden;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_termination_reas_d7322f31__max_length;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_actions_perfor_d4874296__non_negative;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_reason_required__required;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_max_duration_minutes_max__max;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_max_duration_minutes_min__min;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_session_id_required__required;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_target_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.impersonation_sessions DROP CONSTRAINT IF EXISTS ck_impersonation_sessions_admin_id_required__required;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_token_type__invalid_token_type;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_token__invalid_token;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_email__invalid_email;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_max_attempts_positive__positive;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_attempts_no_8b268db7__non_negative;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_old_email_email__email;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_email_email__email;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_email_required__required;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_token_length__length;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_token_required__required;
ALTER TABLE IF EXISTS sapiens.email_verification_tokens DROP CONSTRAINT IF EXISTS ck_email_verification_tokens_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_email_verification_tokens_token__unique') IS NOT NULL AND to_regclass('sapiens.idx_email_verification_tokens_token') IS NULL THEN
        ALTER INDEX sapiens.uq_email_verification_tokens_token__unique RENAME TO idx_email_verification_tokens_token;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_email_verification_tokens_token_type__unique') IS NOT NULL AND to_regclass('sapiens.idx_email_verification_tokens_user_id_token_type') IS NULL THEN
        ALTER INDEX sapiens.uq_email_verification_tokens_token_type__unique RENAME TO idx_email_verification_tokens_user_id_token_type;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.effective_permission_cache DROP CONSTRAINT IF EXISTS ck_effective_permission_cache_permission_k_dda4e6d9__max_length;
ALTER TABLE IF EXISTS sapiens.effective_permission_cache DROP CONSTRAINT IF EXISTS ck_effective_permission_cache_permission_key_required__required;
ALTER TABLE IF EXISTS sapiens.effective_permission_cache DROP CONSTRAINT IF EXISTS ck_effective_permission_cache_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_effective_permission_cache_permission_key__unique') IS NOT NULL AND to_regclass('sapiens.idx_effective_permission_cache_user_id_permission_key') IS NULL THEN
        ALTER INDEX sapiens.uq_effective_permission_cache_permission_key__unique RENAME TO idx_effective_permission_cache_user_id_permission_key;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.direct_permission_grants DROP CONSTRAINT IF EXISTS ck_direct_permission_grants_revocation_rea_534cb97a__max_length;
ALTER TABLE IF EXISTS sapiens.direct_permission_grants DROP CONSTRAINT IF EXISTS ck_direct_permission_grants_usage_count__8f543008__non_negative;
ALTER TABLE IF EXISTS sapiens.direct_permission_grants DROP CONSTRAINT IF EXISTS ck_direct_permission_grants_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.direct_permission_grants DROP CONSTRAINT IF EXISTS ck_direct_permission_grants_granted_by_required__required;
ALTER TABLE IF EXISTS sapiens.direct_permission_grants DROP CONSTRAINT IF EXISTS ck_direct_permission_grants_permission_id_required__required;
ALTER TABLE IF EXISTS sapiens.direct_permission_grants DROP CONSTRAINT IF EXISTS ck_direct_permission_grants_user_id_required__required;
DROP INDEX IF EXISTS sapiens.uq_device_trusts_device_name__duplicate_device_name;
DROP INDEX IF EXISTS sapiens.uq_device_trusts_device_fingerprint__duplicate_device;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_device_type__invalid_device_type;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_trust_level__invalid_trust_level;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_risk_score__invalid_risk_score;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_risk_score_max__max;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_risk_score_min__min;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_usage_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_device_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_device_name_required__required;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_device_fingerprint_length__length;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_device_fingerprint_required__required;
ALTER TABLE IF EXISTS sapiens.device_trusts DROP CONSTRAINT IF EXISTS ck_device_trusts_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_device_trusts_device_fingerprint_f69b7270__unique') IS NOT NULL AND to_regclass('sapiens.idx_device_trusts_device_fingerprint') IS NULL THEN
        ALTER INDEX sapiens.uq_device_trusts_device_fingerprint_f69b7270__unique RENAME TO idx_device_trusts_device_fingerprint;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_device_trusts_device_name__unique') IS NOT NULL AND to_regclass('sapiens.idx_device_trusts_user_id_device_name_metadata_deleted_at') IS NULL THEN
        ALTER INDEX sapiens.uq_device_trusts_device_name__unique RENAME TO idx_device_trusts_user_id_device_name_metadata_deleted_at;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_device_trusts_device_fingerprint__unique') IS NOT NULL AND to_regclass('sapiens.idx_device_trusts_device_fingerprint_metadata_deleted_at') IS NULL THEN
        ALTER INDEX sapiens.uq_device_trusts_device_fingerprint__unique RENAME TO idx_device_trusts_device_fingerprint_metadata_deleted_at;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_format__invalid_format;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_requested_by__justification_required;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_justification_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_record_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_file_url_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_file_path_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_requested_by_required__required;
ALTER TABLE IF EXISTS sapiens.data_exports DROP CONSTRAINT IF EXISTS ck_data_exports_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_processing_dur_e510fe4c__non_negative;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_warning_message__6051e08b__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_error_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_record_type_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_record_type_required__required;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_row_number_positive__positive;
ALTER TABLE IF EXISTS sapiens.bulk_operation_results DROP CONSTRAINT IF EXISTS ck_bulk_operation_results_bulk_operation_id_required__required;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_max_retries_positive__positive;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_retry_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_error_message_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_progress_percentage_max__max;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_progress_percentage_min__min;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_error_file_path_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_output_file_path_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_input_file_path_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_skipped_records_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_failed_records_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_successful_records_no_41198696__non_negative;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_processed_records_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.bulk_operations DROP CONSTRAINT IF EXISTS ck_bulk_operations_total_records_positive__positive;
DROP INDEX IF EXISTS sapiens.uq_backup_codes_code_hash__duplicate_code_hash;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_code_index__invalid_code_index;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_used_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_code_index_max__max;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_code_index_min__min;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_code_hash_length__length;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_code_hash_required__required;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_batch_id_length__length;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_batch_id_required__required;
ALTER TABLE IF EXISTS sapiens.backup_codes DROP CONSTRAINT IF EXISTS ck_backup_codes_user_id_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_backup_codes_code_hash__unique') IS NOT NULL AND to_regclass('sapiens.idx_backup_codes_code_hash_metadata_deleted_at') IS NULL THEN
        ALTER INDEX sapiens.uq_backup_codes_code_hash__unique RENAME TO idx_backup_codes_code_hash_metadata_deleted_at;
    END IF;
END $$;

DO $$
BEGIN
    IF to_regclass('sapiens.uq_backup_codes_code_index__unique') IS NOT NULL AND to_regclass('sapiens.idx_backup_codes_user_id_batch_id_code_index') IS NULL THEN
        ALTER INDEX sapiens.uq_backup_codes_code_index__unique RENAME TO idx_backup_codes_user_id_batch_id_code_index;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_retention_period_days_min__min;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_reason_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_reason_required__required;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_anonymized_by_required__required;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_original_username_5c3ac629__max_length;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_original_username_required__required;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_original_email_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_original_email_required__required;
ALTER TABLE IF EXISTS sapiens.anonymization_records DROP CONSTRAINT IF EXISTS ck_anonymization_records_user_id_required__required;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_download_count_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_file_size_non_negative__non_negative;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_file_path_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_generated_by_required__required;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_description_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_report_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_reports DROP CONSTRAINT IF EXISTS ck_analytics_reports_report_name_required__required;
ALTER TABLE IF EXISTS sapiens.analytics_metrics DROP CONSTRAINT IF EXISTS ck_analytics_metrics_metric_type__invalid_metric_type;
ALTER TABLE IF EXISTS sapiens.analytics_metrics DROP CONSTRAINT IF EXISTS ck_analytics_metrics_unit_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_metrics DROP CONSTRAINT IF EXISTS ck_analytics_metrics_metric_name_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_metrics DROP CONSTRAINT IF EXISTS ck_analytics_metrics_metric_name_required__required;
DO $$
BEGIN
    IF to_regclass('sapiens.uq_analytics_metrics_aggregation_level__unique') IS NOT NULL AND to_regclass('sapiens.idx_analytics_metrics_metric_name_dimensions_period_st_08ee2be3') IS NULL THEN
        ALTER INDEX sapiens.uq_analytics_metrics_aggregation_level__unique RENAME TO idx_analytics_metrics_metric_name_dimensions_period_st_08ee2be3;
    END IF;
END $$;

ALTER TABLE IF EXISTS sapiens.analytics_events DROP CONSTRAINT IF EXISTS ck_analytics_events_event_type__invalid_event_type;
ALTER TABLE IF EXISTS sapiens.analytics_events DROP CONSTRAINT IF EXISTS ck_analytics_events_user_agent_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_events DROP CONSTRAINT IF EXISTS ck_analytics_events_resource_id_max_length__max_length;
ALTER TABLE IF EXISTS sapiens.analytics_events DROP CONSTRAINT IF EXISTS ck_analytics_events_resource_type_max_length__max_length;
