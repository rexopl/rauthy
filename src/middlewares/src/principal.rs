use crate::error_page::ErrorPage;
use actix_web::{
    Error, HttpMessage, ResponseError,
    body::EitherBody,
    dev::{Service, ServiceRequest, ServiceResponse, Transform, forward_ready},
    http,
};
use chrono::Utc;
use futures::future::LocalBoxFuture;
use rauthy_common::constants::{COOKIE_SESSION, TOKEN_API_KEY};
use rauthy_common::utils::real_ip_from_svc_req;
use rauthy_data::api_cookie::ApiCookie;
use rauthy_data::entity::api_keys::{ApiKey, ApiKeyEntity};
use rauthy_data::entity::principal::Principal;
use rauthy_data::entity::sessions::Session;
use rauthy_data::rauthy_config::RauthyConfig;
use rauthy_error::{ErrorResponse, ErrorResponseType};
use std::future::{Ready, ready};
use std::rc::Rc;
use tracing::{debug, error, trace};

pub struct RauthyPrincipalMiddleware;

// `S` - type of the next service
// `B` - type of response's body
impl<S, B> Transform<S, ServiceRequest> for RauthyPrincipalMiddleware
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<EitherBody<B>>;
    type Error = Error;
    type Transform = PrincipalMiddleware<S>;
    type InitError = ();
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        ready(Ok(PrincipalMiddleware {
            service: Rc::new(service),
        }))
    }
}

pub struct PrincipalMiddleware<S> {
    service: Rc<S>,
}

impl<S, B> Service<ServiceRequest> for PrincipalMiddleware<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<EitherBody<B>>;
    type Error = Error;
    type Future = LocalBoxFuture<'static, Result<Self::Response, Self::Error>>;

    forward_ready!(service);

    fn call(&self, req: ServiceRequest) -> Self::Future {
        let service = Rc::clone(&self.service);

        Box::pin(async move {
            // Must be decided first, the request is gone afterwards.
            let error_page = ErrorPage::for_request(req.request());

            if !(req.path().starts_with("/auth/v1/_app/")
                || req.path() == "/auth/v1/"
                || is_asset(req.method(), req.path()))
            {
                let mut principal = Principal {
                    session: None,
                    api_key: get_api_key_from_headers(&req).await?,
                    roles: vec![],
                };

                match get_session_from_cookie(&req).await {
                    Ok(Some(s)) => {
                        principal.roles = s.roles_as_vec().unwrap_or_default();
                        principal.session = Some(s);
                    }
                    Ok(None) => {}
                    Err(err) => {
                        return match error_page {
                            Some(page) if err.status_code().is_server_error() => {
                                let resp = page.build(err.status_code(), &err).await;
                                Ok(req.into_response(resp).map_into_right_body())
                            }
                            _ => Err(err.into()),
                        };
                    }
                }

                req.extensions_mut().insert(principal);
            }

            let res = service.call(req).await?;

            // The same for a handler that failed. Only errors, not every response with such a status,
            // because some handlers build a complete one on their own.
            if let Some(page) = error_page
                && res.status().is_server_error()
                && let Some(err) = res.response().error()
            {
                let resp = page.build(res.status(), err).await;
                return Ok(res.into_response(resp).map_into_right_body());
            }
            Ok(res.map_into_left_body())
        })
    }
}

/// The fonts and icons must not depend on the database, because the error page needs them as well.
///
/// Only a plain file name directly in this folder. Everything else, like `..`, another folder or
/// anything encoded, is handled like any other path.
#[inline(always)]
fn is_asset(method: &http::Method, path: &str) -> bool {
    (method == http::Method::GET || method == http::Method::HEAD)
        && path.strip_prefix("/auth/v1/assets/").is_some_and(|name| {
            name.starts_with(|c: char| c.is_ascii_alphanumeric())
                && !name.contains("..")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        })
}

#[inline(always)]
async fn get_api_key_from_headers(req: &ServiceRequest) -> Result<Option<ApiKey>, ErrorResponse> {
    let headers = req.headers();
    let auth_header = if let Some(Ok(header)) = headers.get("Authorization").map(|h| h.to_str()) {
        header
    } else {
        return Ok(None);
    };
    let (k, v) = if let Some(res) = auth_header.split_once(' ') {
        res
    } else {
        return Err(ErrorResponse::new(
            ErrorResponseType::BadRequest,
            "Malformed 'Authorization' header",
        ));
    };
    let api_key_value = if k.ne(TOKEN_API_KEY) || k.is_empty() {
        None
    } else {
        Some(v)
    };

    if let Some(api_key_value) = api_key_value
        && let Ok(key) = ApiKeyEntity::api_key_from_token_validated(api_key_value).await
    {
        Ok(Some(key))
    } else {
        Ok(None)
    }
}

#[inline(always)]
async fn get_session_from_cookie(req: &ServiceRequest) -> Result<Option<Session>, ErrorResponse> {
    let session_id = match ApiCookie::from_svc_req(req, COOKIE_SESSION) {
        None => {
            return Ok(None);
        }
        Some(session_id) => session_id,
    };

    match Session::find(session_id).await {
        Ok(mut session) => {
            let remote_ip = if RauthyConfig::get().vars.access.session_validate_ip {
                real_ip_from_svc_req(req).ok()
            } else {
                None
            };

            if session.is_valid(
                RauthyConfig::get().vars.lifetimes.session_timeout.as_secs() as i64,
                remote_ip,
                req.path(),
            ) {
                let now = Utc::now().timestamp();
                // only update the last_seen, if it is older than 10 seconds
                if session.last_seen < now - 10 {
                    session.touch_last_seen().await?;
                }

                if req.method() == http::Method::GET
                    // || req.method() == http::Method::HEAD
                    || is_path_csrf_exception(req.path())
                    || session.validate_csrf(req.request()).is_ok()
                {
                    Ok(Some(session))
                } else {
                    Ok(None)
                }
            } else {
                trace!("Access to {} with invalid Session", req.path());
                Ok(None)
            }
        }
        Err(err) if err.is_database_failure() => {
            // We don't know if there is a session, so this must not look like a missing one.
            // The details are only for the logs.
            error!(?err, "Error looking up the session from the cookie");
            Err(ErrorResponse::new(
                ErrorResponseType::Database,
                "The session can currently not be checked, please try again later",
            ))
        }
        Err(err) => {
            debug!(?err, "ERROR: Could not lookup the session from the cookie",);
            Ok(None)
        }
    }
}

// !!! CAUTION !!!
// CSRF MUST BE CHECKED FOR THESE EXCEPTIONS MANUALLY !
#[inline(always)]
fn is_path_csrf_exception(path: &str) -> bool {
    path.ends_with("/webauthn/register/start") || path.ends_with("/webauthn/register/finish")
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::test::{TestRequest, init_service};
    use actix_web::{App, HttpResponse, web};

    /// Whether the middleware looks at the API key and the session of this request. An invalid header
    /// is enough to find out, because it is rejected before anything is looked up in the database.
    async fn is_checked(req: TestRequest) -> bool {
        let app = init_service(
            App::new()
                .wrap(RauthyPrincipalMiddleware)
                .default_service(web::to(HttpResponse::Ok)),
        )
        .await;
        let req = req.insert_header(("authorization", "malformed"));
        match app.call(req.to_request()).await {
            Ok(res) => {
                assert_eq!(res.status(), http::StatusCode::OK);
                false
            }
            Err(err) => {
                assert_eq!(err.error_response().status(), http::StatusCode::BAD_REQUEST);
                true
            }
        }
    }

    #[actix_web::test]
    async fn test_assets_not_checked() {
        for name in [
            "HostGrotesk-latin.woff2",
            "HostGrotesk-latin-ext.woff2",
            "favicon.svg",
            "rauthy_dark_small.png",
            "favicon.svg?v=1",
        ] {
            let uri = format!("/auth/v1/assets/{name}");
            assert!(!is_checked(TestRequest::get().uri(&uri)).await, "{uri}");
            let req = TestRequest::default().method(http::Method::HEAD).uri(&uri);
            assert!(!is_checked(req).await, "{uri}");

            for req in [
                TestRequest::post(),
                TestRequest::put(),
                TestRequest::patch(),
                TestRequest::delete(),
            ] {
                assert!(is_checked(req.uri(&uri)).await, "{uri}");
            }
        }
    }

    #[actix_web::test]
    async fn test_everything_else_checked() {
        for uri in [
            "/auth/v1/account",
            "/auth/v1/users",
            // not the folder itself
            "/auth/v1/assets",
            "/auth/v1/assets/",
            // leaving the folder
            "/auth/v1/assets/../users",
            "/auth/v1/assets/..",
            "/auth/v1/assets/./favicon.svg",
            "/auth/v1/assets/..%2fusers",
            "/auth/v1/assets/%2e%2e/users",
            "/auth/v1/assets/%2e%2e%2fusers",
            "/auth/v1/assets/%252e%252e%252fusers",
            "/auth/v1/assets/..\\users",
            "/auth/v1/assets/..%5cusers",
            "/auth/v1/assets/favicon.svg/../../users",
            "/auth/v1/assets/favicon.svg/",
            "/auth/v1/assets/users/id",
            "/auth/v1/assets//users",
            "/auth/v1/assets/favicon.svg;/../users",
            "/auth/v1/assets/favicon.svg%00",
            "/auth/v1/assets/favicon.svg%3f",
            "/auth/v1/assets/favicon%20.svg",
            // similar names
            "/auth/v1/assetsx/favicon.svg",
            "/auth/v1/assets-old/favicon.svg",
            "/auth/v1/assets.svg",
            "/auth/v1/Assets/favicon.svg",
            "/auth/v1/%61ssets",
            "/auth/v1/assets%2ffavicon.svg",
            "/auth/v1//assets/favicon.svg",
            "//auth/v1/assets/favicon.svg",
            "/auth/v1/users/assets/favicon.svg",
            "/auth/v1/users/../assets/favicon.svg",
            "/auth/v2/assets/favicon.svg",
            "/assets/favicon.svg",
            "/auth/v1/users?x=/auth/v1/assets/favicon.svg",
        ] {
            assert!(is_checked(TestRequest::get().uri(uri)).await, "{uri}");
        }
    }
}
