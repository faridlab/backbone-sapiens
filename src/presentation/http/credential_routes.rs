//! The credential tables' generic routes, kept off the module's default router.
//!
//! A row in `sessions` carries a refresh token that signs in as its user, and a row in
//! `user_permissions`, `mfa_devices`, `o_auth_providers` or `user_o_auth_links` grants rights or
//! takes over an account. [`SapiensModule::routes`] therefore never mounts these five tables. A
//! host that administers them mounts [`SapiensModule::credential_routes`] behind its
//! authentication layer, where every route requires the entity's own permission
//! (`session:read`, `mfa_device:create`, ...); the module-wide `sapiens:<action>` grant does not
//! reach them.
//!
//! The two-factor tables `mfa_backup_codes` and `mfa_sessions` are kept off the default router
//! too: a write there could mark a used backup code unused again or forge a sign-in challenge.
//! Only the two-factor service writes them. [`SapiensModule::credential_routes`] serves them
//! read-only (for support and audit), on `mfa_backup_code:read` and `mfa_session:read` alone.

use axum::Router;
use backbone_core::http::{BackboneCrudHandler, CrudPermissions};

use crate::application::service::{MFABackupCodeService, MFASessionService};
use crate::domain::entity::{MFABackupCode, MFASession};
use crate::presentation::dto::{
    CreateMFABackupCodeDto, CreateMFASessionDto, MFABackupCodeResponseDto, MFASessionResponseDto,
    UpdateMFABackupCodeDto, UpdateMFASessionDto,
};
use crate::presentation::http::{
    create_mfa_device_routes, create_o_auth_provider_routes, create_session_routes,
    create_user_o_auth_link_routes, create_user_permission_routes,
};
use crate::SapiensModule;

/// The base paths of the credential tables, which [`SapiensModule::routes`] does not mount.
pub const CREDENTIAL_BASES: [&str; 5] = [
    "/sessions",
    "/user_permissions",
    "/mfa_devices",
    "/o_auth_providers",
    "/user_o_auth_links",
];

/// The base paths of the two-factor tables, which [`SapiensModule::routes`] does not mount.
/// [`SapiensModule::credential_routes`] serves them read-only.
pub const TWO_FACTOR_BASES: [&str; 2] = ["/mfa_backup_codes", "/mfa_sessions"];

impl SapiensModule {
    /// The generic CRUD routes of the credential tables ([`CREDENTIAL_BASES`]), for a host that
    /// administers them. Not part of [`routes`](Self::routes): mount it explicitly, behind the
    /// authentication layer. A request without an authenticated caller answers 401, and one whose
    /// caller lacks the entity's permission (for example `session:read`) answers 403.
    ///
    /// The two-factor tables ([`TWO_FACTOR_BASES`]) are served read-only, on `mfa_backup_code:read`
    /// and `mfa_session:read`: no route here writes them.
    pub fn credential_routes(&self) -> Router {
        Router::new()
            .merge(BackboneCrudHandler::<
                MFABackupCodeService,
                MFABackupCode,
                CreateMFABackupCodeDto,
                UpdateMFABackupCodeDto,
                MFABackupCodeResponseDto,
            >::read_routes_guarded(
                self.mfa_backup_code_service.clone(),
                TWO_FACTOR_BASES[0],
                CrudPermissions::new("mfa_backup_code"),
            ))
            .merge(BackboneCrudHandler::<
                MFASessionService,
                MFASession,
                CreateMFASessionDto,
                UpdateMFASessionDto,
                MFASessionResponseDto,
            >::read_routes_guarded(
                self.mfa_session_service.clone(),
                TWO_FACTOR_BASES[1],
                CrudPermissions::new("mfa_session"),
            ))
            .merge(create_session_routes(self.session_service.clone()))
            .merge(create_user_permission_routes(
                self.user_permission_service.clone(),
            ))
            .merge(create_mfa_device_routes(self.mfa_device_service.clone()))
            .merge(create_o_auth_provider_routes(
                self.o_auth_provider_service.clone(),
            ))
            .merge(create_user_o_auth_link_routes(
                self.user_o_auth_link_service.clone(),
            ))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::body::Body;
    use axum::http::{header, Method, Request, StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use backbone_auth::middleware::AuthContext;
    use uuid::Uuid;

    use super::*;

    /// A module over a pool that never connects: a request that reaches a handler fails on the
    /// database, so only a route that refuses before its handler answers 401 or 404.
    fn module() -> SapiensModule {
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(200))
            .connect_lazy("postgres://nobody@127.0.0.1:1/unreachable")
            .expect("a lazy pool parses its URL");
        SapiensModule::builder()
            .with_database(pool)
            .build()
            .expect("the module builds over a lazy pool")
    }

    async fn anonymous(router: &Router, method: Method, path: &str) -> StatusCode {
        send(router, method, path, None).await
    }

    async fn send(
        router: &Router,
        method: Method,
        path: &str,
        caller: Option<AuthContext>,
    ) -> StatusCode {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .expect("a well-formed request");
        if let Some(caller) = caller {
            request.extensions_mut().insert(caller);
        }
        router
            .clone()
            .oneshot(request)
            .await
            .expect("the router answers")
            .status()
    }

    #[tokio::test]
    async fn the_default_router_serves_no_credential_table_to_an_anonymous_caller() {
        let router = module().routes();
        for base in CREDENTIAL_BASES {
            for method in [Method::GET, Method::POST] {
                let status = anonymous(&router, method.clone(), base).await;
                assert!(
                    status == StatusCode::NOT_FOUND || status == StatusCode::UNAUTHORIZED,
                    "anonymous {method} {base} answered {status}; it must answer 404 or 401"
                );
            }
        }
    }

    #[tokio::test]
    async fn each_credential_router_refuses_an_anonymous_caller() {
        let module = module();
        let routers = [
            (
                "/sessions",
                create_session_routes(module.session_service.clone()),
            ),
            (
                "/user_permissions",
                create_user_permission_routes(module.user_permission_service.clone()),
            ),
            (
                "/mfa_devices",
                create_mfa_device_routes(module.mfa_device_service.clone()),
            ),
            (
                "/o_auth_providers",
                create_o_auth_provider_routes(module.o_auth_provider_service.clone()),
            ),
            (
                "/user_o_auth_links",
                create_user_o_auth_link_routes(module.user_o_auth_link_service.clone()),
            ),
        ];
        for (base, router) in &routers {
            for method in [Method::GET, Method::POST] {
                let status = anonymous(router, method.clone(), base).await;
                assert_eq!(
                    status,
                    StatusCode::UNAUTHORIZED,
                    "anonymous {method} {base} must be refused before its handler"
                );
            }
        }
    }

    #[tokio::test]
    async fn the_opt_in_credential_router_requires_each_entity_permission() {
        let router = module().credential_routes();
        let mut broad = AuthContext::new(Uuid::new_v4().to_string());
        broad.permissions = vec!["sapiens:read".into(), "sapiens:create".into()];
        for base in CREDENTIAL_BASES {
            for method in [Method::GET, Method::POST] {
                assert_eq!(
                    anonymous(&router, method.clone(), base).await,
                    StatusCode::UNAUTHORIZED,
                    "anonymous {method} {base}"
                );
                assert_eq!(
                    send(&router, method.clone(), base, Some(broad.clone())).await,
                    StatusCode::FORBIDDEN,
                    "{method} {base} with only the module-wide grant"
                );
            }
        }
    }

    /// A caller holding every grant the two-factor tables' generic routes could ask for.
    fn all_powerful() -> AuthContext {
        let mut caller = AuthContext::new(Uuid::new_v4().to_string());
        caller.permissions = ["sapiens", "mfa_backup_code", "mfa_session"]
            .iter()
            .flat_map(|scope| {
                ["read", "create", "update", "delete"]
                    .iter()
                    .map(move |action| format!("{scope}:{action}"))
            })
            .collect();
        caller
    }

    fn row_path(base: &str) -> String {
        format!("{base}/{}", Uuid::new_v4())
    }

    #[tokio::test]
    async fn the_default_router_serves_no_two_factor_table_even_to_a_full_grant() {
        let router = module().routes();
        let caller = all_powerful();
        for base in TWO_FACTOR_BASES {
            let row = row_path(base);
            let cases = [
                (Method::GET, base.to_string()),
                (Method::POST, base.to_string()),
                (Method::GET, row.clone()),
                (Method::PUT, row.clone()),
                (Method::PATCH, row.clone()),
                (Method::DELETE, row.clone()),
                (Method::POST, format!("{row}/restore")),
            ];
            for (method, path) in cases {
                assert_eq!(
                    send(&router, method.clone(), &path, Some(caller.clone())).await,
                    StatusCode::NOT_FOUND,
                    "{method} {path} must not be mounted by routes()"
                );
            }
        }
    }

    #[tokio::test]
    async fn the_credential_router_reads_the_two_factor_tables_on_their_own_permission_only() {
        let router = module().credential_routes();
        let mut broad = AuthContext::new(Uuid::new_v4().to_string());
        broad.permissions = vec!["sapiens:read".into()];
        for base in TWO_FACTOR_BASES {
            assert_eq!(
                anonymous(&router, Method::GET, base).await,
                StatusCode::UNAUTHORIZED,
                "anonymous GET {base}"
            );
            assert_eq!(
                send(&router, Method::GET, base, Some(broad.clone())).await,
                StatusCode::FORBIDDEN,
                "GET {base} with only the module-wide grant"
            );
        }
    }

    #[tokio::test]
    async fn the_credential_router_offers_no_write_on_the_two_factor_tables() {
        let router = module().credential_routes();
        let caller = all_powerful();
        for base in TWO_FACTOR_BASES {
            let row = row_path(base);
            let cases = [
                (Method::POST, base.to_string()),
                (Method::POST, format!("{base}/bulk")),
                (Method::POST, format!("{base}/upsert")),
                (Method::PUT, row.clone()),
                (Method::PATCH, row.clone()),
                (Method::DELETE, row.clone()),
                (Method::POST, format!("{row}/restore")),
                (Method::DELETE, format!("{base}/empty")),
            ];
            for (method, path) in cases {
                let status = send(&router, method.clone(), &path, Some(caller.clone())).await;
                assert!(
                    status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED,
                    "{method} {path} answered {status}; the two-factor tables are read-only here"
                );
            }
        }
    }

    #[tokio::test]
    async fn the_default_router_still_guards_the_other_tables() {
        let router = module().routes();
        assert_eq!(
            anonymous(&router, Method::GET, "/roles").await,
            StatusCode::UNAUTHORIZED
        );
    }
    /// Every generic query names an `id` column, and `profiles` is keyed by `user_id`.
    #[tokio::test]
    async fn the_default_router_does_not_serve_profiles() {
        let router = module().routes();
        let mut caller = AuthContext::new(Uuid::new_v4().to_string());
        caller.permissions = vec!["profile:read".into(), "profile:create".into()];
        for (method, path) in [
            (Method::GET, "/profiles".to_string()),
            (Method::GET, row_path("/profiles")),
            (Method::POST, "/profiles".to_string()),
        ] {
            assert_eq!(
                send(&router, method.clone(), &path, Some(caller.clone())).await,
                StatusCode::NOT_FOUND,
                "{method} {path}"
            );
        }
    }
}
