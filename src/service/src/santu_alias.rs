//! SantuOS: easy login aliases for child accounts (#1301).
//!
//! A child may type `milosz.482739@kids.id.santuos.com` instead of the technical `<uuid>@...`
//! login. The alias is not stored in Rauthy: it is resolved by the SantuOS family service over the
//! private network, which returns the Rauthy user id of the active child. The feature is OFF unless
//! `SANTU_ALIAS_RESOLVER_URL` and a key (`SANTU_ALIAS_RESOLVER_KEY` or `..._KEY_FILE`) are set, and
//! every failure (timeout, bad status, unknown alias) behaves exactly like an unknown user, so the
//! normal login delay and anti-enumeration paths apply.
use std::sync::OnceLock;
use std::time::Duration;
use tracing::warn;

const DEFAULT_DOMAIN: &str = "kids.id.santuos.com";
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(2);

struct Resolver {
    url: String,
    key: String,
    domain: String,
}

static RESOLVER: OnceLock<Option<Resolver>> = OnceLock::new();
// Own client: the global one is HTTPS-only, while the resolver is plain HTTP on the private network.
static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();

fn client() -> Option<&'static reqwest::Client> {
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(RESOLVE_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .build()
                .map_err(|err| warn!("alias resolver client cannot be built: {err}"))
                .ok()
        })
        .as_ref()
}

fn resolver() -> Option<&'static Resolver> {
    RESOLVER
        .get_or_init(|| {
            let url = std::env::var("SANTU_ALIAS_RESOLVER_URL")
                .ok()
                .filter(|v| !v.is_empty())?;
            let key = match std::env::var("SANTU_ALIAS_RESOLVER_KEY") {
                Ok(k) if !k.is_empty() => k,
                _ => {
                    let path = std::env::var("SANTU_ALIAS_RESOLVER_KEY_FILE").ok()?;
                    std::fs::read_to_string(path).ok()?.trim().to_string()
                }
            };
            if key.is_empty() {
                return None;
            }
            let domain = std::env::var("SANTU_ALIAS_DOMAIN")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| DEFAULT_DOMAIN.to_string())
                .to_ascii_lowercase();
            Some(Resolver { url, key, domain })
        })
        .as_ref()
}

/// The alias part of a login when it has the shape `<name>.<6-9 digits>@<alias domain>`, else None.
/// Only the shape is checked here; normalization (Polish letters, case) belongs to the resolver.
pub fn alias_from_login(login: &str, domain: &str) -> Option<String> {
    let (local, host) = login.trim().rsplit_once('@')?;
    if !host.eq_ignore_ascii_case(domain) || local.len() > 64 {
        return None;
    }
    let (name, digits) = local.rsplit_once('.')?;
    let digits_ok = (6..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    (digits_ok && !name.is_empty()).then(|| local.to_string())
}

/// Rauthy user id of the child behind an alias login, or None (not an alias, feature off, unknown or
/// retired alias, resolver unavailable).
pub async fn resolve_user_id(login: &str) -> Option<String> {
    let resolver = resolver()?;
    let alias = alias_from_login(login, &resolver.domain)?;
    let client = client()?;
    let response = client
        .post(&resolver.url)
        .header("X-Internal-Key", &resolver.key)
        .json(&serde_json::json!({ "alias": alias }))
        .send()
        .await;
    match response {
        Ok(res) if res.status().is_success() => {
            let body: serde_json::Value = res.json().await.ok()?;
            body.get("user_id")?.as_str().map(str::to_string)
        }
        Ok(res) if res.status() == reqwest::StatusCode::NOT_FOUND => None,
        Ok(res) => {
            warn!("alias resolver answered with status {}", res.status());
            None
        }
        Err(err) => {
            warn!("alias resolver unavailable: {err}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: &str = "kids.id.santuos.com";

    #[test]
    fn recognizes_the_alias_shape() {
        assert_eq!(
            alias_from_login("milosz.482739@kids.id.santuos.com", D).as_deref(),
            Some("milosz.482739")
        );
        assert_eq!(
            alias_from_login(" Miłosz.482739@KIDS.id.santuos.com ", D).as_deref(),
            Some("Miłosz.482739")
        );
        assert_eq!(
            alias_from_login("kot.1234567890@kids.id.santuos.com", D),
            None,
            "too many digits"
        );
    }

    #[test]
    fn leaves_everything_else_to_the_normal_lookup() {
        for login in [
            "3f2a9c1e-7d4b-4a52-9d1e-0a1b2c3d4e5f@kids.id.santuos.com",
            "milosz.482739@example.com",
            "milosz@kids.id.santuos.com",
            "milosz.12@kids.id.santuos.com",
            ".482739@kids.id.santuos.com",
            "milosz.48273x@kids.id.santuos.com",
            "milosz.482739",
            "",
        ] {
            assert_eq!(alias_from_login(login, D), None, "{login}");
        }
        let long = format!("{}.482739@{D}", "a".repeat(80));
        assert_eq!(alias_from_login(&long, D), None);
    }
}
