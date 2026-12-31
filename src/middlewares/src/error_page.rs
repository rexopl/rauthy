use actix_web::HttpResponse;
use actix_web::dev::ServiceRequest;
use actix_web::http::header::{Accept, Header, Quality};
use actix_web::http::{Method, StatusCode};
use chrono::Utc;
use rauthy_data::entity::theme::ThemeCssFull;
use rauthy_data::html::templates::{Error1Html, Error2Html, Error3Html, ErrorHtml};
use rauthy_data::language::Language;
use std::fmt::Debug;
use tracing::error;

/// The HTML page for somebody who opens a page in a browser while the server has a problem. Everyone
/// else gets the error as JSON.
pub struct ErrorPage {
    depth: usize,
    lang: Language,
}

impl ErrorPage {
    /// `None` if an error for this request must stay JSON.
    pub fn for_request(req: &ServiceRequest) -> Option<Self> {
        if !is_navigation(req) {
            return None;
        }
        Some(Self {
            depth: page_depth(req.path())?,
            lang: Language::try_from(req.request()).unwrap_or_default(),
        })
    }

    /// The details are only for the logs.
    pub async fn build(&self, status: StatusCode, err: &impl Debug) -> HttpResponse {
        error!(?err, "Error opening a page");

        // the lookup probably fails for the same reason
        let theme_ts = ThemeCssFull::find_theme_ts_rauthy()
            .await
            .unwrap_or_else(|_| Utc::now().timestamp());
        let text = "The page can currently not be opened, please try again later";

        let body = match self.depth {
            0 => ErrorHtml::build(&self.lang, theme_ts, status, text),
            1 => Error1Html::build(&self.lang, theme_ts, status, text),
            2 => Error2Html::build(&self.lang, theme_ts, status, text),
            _ => Error3Html::build(&self.lang, theme_ts, status, text),
        };
        ErrorHtml::response(body, status)
    }
}

/// A browser asks for `text/html` when it opens a page, but not for `fetch()`, images or styles.
fn is_navigation(req: &ServiceRequest) -> bool {
    req.method() == Method::GET
        && Accept::parse(req).is_ok_and(|accept| {
            accept
                .iter()
                .any(|a| a.item.essence_str() == "text/html" && a.quality > Quality::ZERO)
        })
}

/// How many levels the path is below `/auth/v1/`. The links inside the templates are relative, and
/// there is one template for each level. `None` if there is none for this path.
fn page_depth(path: &str) -> Option<usize> {
    let path = path.strip_prefix("/auth/v1/")?;

    // A reverse proxy forwards the headers of the browser to these, and may show the answer under
    // the address of another application, where the page could not load anything.
    if path.starts_with("auth_check") || path.split('/').any(|s| s == "forward_auth") {
        return None;
    }

    let depth = path.matches('/').count();
    (depth <= 3).then_some(depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::test::TestRequest;

    const CHROME: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,\
        image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7";

    fn depth(method: Method, path: &str, accept: Option<&str>) -> Option<usize> {
        let mut req = TestRequest::default().method(method).uri(path);
        if let Some(accept) = accept {
            req = req.insert_header(("accept", accept));
        }
        ErrorPage::for_request(&req.to_srv_request()).map(|page| page.depth)
    }

    #[test]
    fn test_page_for_navigation() {
        for (path, expected) in [
            ("/auth/v1/", 0),
            ("/auth/v1/account", 0),
            ("/auth/v1/admin", 0),
            ("/auth/v1/device?code=a/b/c", 0),
            ("/auth/v1/oidc/logout", 1),
            ("/auth/v1/oidc/authorize?client_id=rauthy", 1),
            ("/auth/v1/admin/config/argon2", 2),
            ("/auth/v1/users/id/reset/code", 3),
        ] {
            for accept in [
                CHROME,
                "text/html",
                "text/html;charset=utf-8",
                "*/*, text/html",
            ] {
                assert_eq!(
                    depth(Method::GET, path, Some(accept)),
                    Some(expected),
                    "{path}"
                );
            }
        }
    }

    #[test]
    fn test_json_for_everything_else() {
        let path = "/auth/v1/account";
        for accept in [
            None,
            Some(""),
            Some("*/*"),
            Some("application/json"),
            Some("text/css,*/*;q=0.1"),
            Some("image/avif,image/webp,*/*;q=0.8"),
            Some("text/html;q=0, application/json"),
            Some("text/event-stream"),
            Some("not a mime type"),
        ] {
            assert_eq!(depth(Method::GET, path, accept), None, "{accept:?}");
        }
        for method in [Method::POST, Method::PUT, Method::DELETE, Method::HEAD] {
            assert_eq!(depth(method, path, Some(CHROME)), None);
        }
    }

    #[test]
    fn test_json_without_a_fitting_template() {
        for path in [
            "/",
            "/auth/v1",
            "/auth/id/profile",
            "/.well-known/openid-configuration",
            "/auth/v1/a/b/c/d/e",
            // answered through a reverse proxy
            "/auth/v1/auth_check",
            "/auth/v1/auth_check_admin",
            "/auth/v1/oidc/forward_auth",
            "/auth/v1/clients/id/forward_auth",
            "/auth/v1/clients/id/forward_auth/callback",
        ] {
            assert_eq!(depth(Method::GET, path, Some(CHROME)), None, "{path}");
        }
    }
}
