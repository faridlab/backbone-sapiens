//! The credential tables' generic routes, kept off the module's default router.
//!
//! A row in `sessions` carries a refresh token that signs in as its user, and a row in
//! `user_permissions`, `mfa_devices`, `o_auth_providers` or `user_o_auth_links` grants rights or
//! takes over an account. [`SapiensModule::routes`] therefore never mounts these five tables. A
//! host that administers them mounts [`SapiensModule::credential_routes`] behind its
//! authentication layer, where every route requires the entity's own permission
//! (`session:read`, `mfa_device:create`, ...); the module-wide `sapiens:<action>` grant does not
//! reach them.

use axum::Router;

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

impl SapiensModule {
    /// The generic CRUD routes of the credential tables ([`CREDENTIAL_BASES`]), for a host that
    /// administers them. Not part of [`routes`](Self::routes): mount it explicitly, behind the
    /// authentication layer. A request without an authenticated caller answers 401, and one whose
    /// caller lacks the entity's permission (for example `session:read`) answers 403.
    pub fn credential_routes(&self) -> Router {
        Router::new()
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

    #[tokio::test]
    async fn the_default_router_still_guards_the_other_tables() {
        let router = module().routes();
        assert_eq!(
            anonymous(&router, Method::GET, "/roles").await,
            StatusCode::UNAUTHORIZED
        );
    }
}
