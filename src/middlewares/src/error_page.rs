use actix_web::http::header::{Accept, Header, Quality};
use actix_web::http::{Method, StatusCode};
use actix_web::{HttpRequest, HttpResponse};
use chrono::Utc;
use rauthy_data::entity::theme::ThemeCssFull;
use rauthy_data::html::templates::{Error1Html, Error2Html, Error3Html, ErrorHtml};
use rauthy_data::language::Language;
use std::fmt::Debug;
use tracing::error;

/// The UI recognizes an unknown address by this text, because other pages can be a 404 as well, like
/// a login with an unknown client: `ERROR_TEXT_NOT_FOUND` in `frontend/src/utils/constants.ts`
const TEXT_NOT_FOUND: &str = "This page does not exist";

/// The HTML page for somebody who opens a page in a browser while the server has a problem, or an
/// address that does not exist. Everyone else gets the error as JSON, or the empty 404.
pub struct ErrorPage {
    depth: usize,
    lang: Language,
}

impl ErrorPage {
    /// `None` if an error for this request must stay JSON.
    pub fn for_request(req: &HttpRequest) -> Option<Self> {
        if !is_navigation(req) {
            return None;
        }
        Some(Self {
            depth: page_depth(req.path())?,
            lang: Language::try_from(req).unwrap_or_default(),
        })
    }

    /// The 404 for an address without a handler. `None` if it must stay empty, like for a missing
    /// file.
    ///
    /// Most of these requests are scans, so this must not cost a request to the database.
    pub fn not_found(req: &HttpRequest) -> Option<HttpResponse> {
        if is_file(req.path()) {
            return None;
        }
        // Any new timestamp makes the browser load the current theme.
        let page = Self::for_request(req)?.render(
            Utc::now().timestamp(),
            StatusCode::NOT_FOUND,
            TEXT_NOT_FOUND,
        );
        Some(page)
    }

    /// The details are only for the logs.
    pub async fn build(&self, status: StatusCode, err: &impl Debug) -> HttpResponse {
        error!(?err, "Error opening a page");

        // the lookup probably fails for the same reason
        let theme_ts = ThemeCssFull::find_theme_ts_rauthy()
            .await
            .unwrap_or_else(|_| Utc::now().timestamp());
        self.render(
            theme_ts,
            status,
            "The page can currently not be opened, please try again later",
        )
    }

    fn render(&self, theme_ts: i64, status: StatusCode, text: &'static str) -> HttpResponse {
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
pub fn is_navigation(req: &HttpRequest) -> bool {
    req.method() == Method::GET
        && Accept::parse(req).is_ok_and(|accept| {
            accept
                .iter()
                .any(|a| a.item.essence_str() == "text/html" && a.quality > Quality::ZERO)
        })
}

/// The files of the frontend, and everything else that is named like a file, for example `.env`.
fn is_file(path: &str) -> bool {
    path.starts_with("/auth/v1/_app/")
        || path.starts_with("/auth/v1/assets/")
        // not for a dot at the end, which is easily copied together with a link
        || path
            .rsplit('/')
            .next()
            .is_some_and(|name| name.trim_end_matches('.').contains('.'))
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

    fn request(method: Method, path: &str, accept: Option<&str>) -> HttpRequest {
        let mut req = TestRequest::default().method(method).uri(path);
        if let Some(accept) = accept {
            req = req.insert_header(("accept", accept));
        }
        req.to_http_request()
    }

    fn depth(method: Method, path: &str, accept: Option<&str>) -> Option<usize> {
        ErrorPage::for_request(&request(method, path, accept)).map(|page| page.depth)
    }

    // There is no database in this test, so it would panic if one was used.
    #[test]
    fn test_not_found() {
        let not_found = |method, path, accept| {
            ErrorPage::not_found(&request(method, path, accept)).map(|resp| resp.status())
        };

        for path in [
            "/auth/v1/nope",
            "/auth/v1/account/",
            "/auth/v1/account.",
            "/auth/v1/users/nope",
            "/auth/v1/a/b/c/d",
        ] {
            assert_eq!(
                not_found(Method::GET, path, Some(CHROME)),
                Some(StatusCode::NOT_FOUND),
                "{path}"
            );
            for accept in [None, Some("*/*"), Some("application/json")] {
                assert_eq!(not_found(Method::GET, path, accept), None, "{path}");
            }
            assert_eq!(not_found(Method::HEAD, path, Some(CHROME)), None);
        }

        for path in [
            "/auth/v1/nope.js",
            "/auth/v1/nope.css",
            "/auth/v1/wp/index.php",
            "/auth/v1/.env",
            "/auth/v1/_app/immutable/nope",
            "/auth/v1/assets/nope",
            "/auth/v1/clients/id/forward_auth/nope",
            "/auth/v1/a/b/c/d/e",
            "/auth/nope",
        ] {
            assert_eq!(not_found(Method::GET, path, Some(CHROME)), None, "{path}");
        }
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
