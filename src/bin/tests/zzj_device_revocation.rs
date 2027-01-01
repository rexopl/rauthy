use crate::common::{
    decode_claims, get_auth_headers, get_backend_url, get_solved_pow, session_headers_for_client,
    session_headers_with,
};
use pretty_assertions::assert_eq;
use rauthy_api_types::clients::{NewClientRequest, UpdateClientRequest};
use rauthy_api_types::generic::Language;
use rauthy_api_types::oidc::{
    DeviceAcceptedRequest, DeviceGrantRequest, DeviceVerifyRequest, GrantType, JwkKeyPairAlg,
    TokenRequest,
};
use rauthy_api_types::users::{NewUserRequest, UpdateUserRequest, UserResponse};
use rauthy_service::token_set::TokenSet;
use reqwest::header::HeaderMap;
use std::error::Error;
use std::time::Duration;

mod common;

const ID: &str = "device_test";
const REDIRECT_URI: &str = "http://localhost/callback";
const EMAIL: &str = "device-user@localhost.de";
const PWD: &str = "123SuperSafe123";

async fn create_client(http: &reqwest::Client, admin: &HeaderMap) {
    let url = format!("{}/clients", get_backend_url());
    let res = http
        .post(&url)
        .headers(admin.clone())
        .json(&NewClientRequest {
            id: ID.to_string(),
            secret: None,
            name: Some("Device Test".to_string()),
            confidential: false,
            redirect_uris: vec![REDIRECT_URI.to_string()],
            post_logout_redirect_uris: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);

    let res = http
        .put(format!("{url}/{ID}"))
        .headers(admin.clone())
        .json(&UpdateClientRequest {
            name: Some("Device Test".to_string()),
            confidential: false,
            redirect_uris: vec![REDIRECT_URI.to_string()],
            post_logout_redirect_uris: None,
            allowed_origins: None,
            enabled: true,
            flows_enabled: vec![
                GrantType::AuthorizationCode,
                GrantType::DeviceCode,
                GrantType::RefreshToken,
            ],
            access_token_alg: JwkKeyPairAlg::EdDSA,
            id_token_alg: JwkKeyPairAlg::EdDSA,
            auth_code_lifetime: 60,
            access_token_lifetime: 300,
            scopes: vec!["openid".to_string(), "email".to_string()],
            default_scopes: vec!["openid".to_string()],
            challenges: Some(vec!["S256".to_string()]),
            force_mfa: false,
            client_uri: None,
            contacts: None,
            backchannel_logout_uri: None,
            restrict_group_prefix: None,
            claims: None,
            claims_at_root: false,
            allowed_resources: None,
            default_aud: None,
            scim: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
}

#[derive(Debug, serde::Deserialize)]
struct Device {
    id: String,
    access_exp: i64,
    refresh_exp: Option<i64>,
}

/// Creates a user with a password and returns it together with its session headers.
async fn create_user(http: &reqwest::Client, admin: &HeaderMap) -> (UserResponse, HeaderMap) {
    let res = http
        .post(format!("{}/users", get_backend_url()))
        .headers(admin.clone())
        .json(&NewUserRequest {
            given_name: Some("Device".to_string()),
            family_name: None,
            email: EMAIL.to_string(),
            preferred_username: None,
            language: Language::En,
            roles: vec!["user".to_string()],
            groups: None,
            user_expires: None,
            tz: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let user = res.json::<UserResponse>().await.unwrap();
    update_user(http, admin, &user, Some(PWD), true).await;

    (user, session_headers_with(EMAIL, PWD).await)
}

async fn update_user(
    http: &reqwest::Client,
    admin: &HeaderMap,
    user: &UserResponse,
    password: Option<&str>,
    enabled: bool,
) {
    let res = http
        .put(format!("{}/users/{}", get_backend_url(), user.id))
        .headers(admin.clone())
        .json(&UpdateUserRequest {
            email: user.email.clone(),
            given_name: user.given_name.clone(),
            family_name: user.family_name.clone(),
            language: Some(Language::En),
            password: password.map(String::from),
            roles: user.roles.clone(),
            groups: user.groups.clone(),
            enabled,
            email_verified: true,
            user_expires: None,
            user_values: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
}

/// Links a new device via the `device_code` flow for the user that owns the given session.
async fn link_device(http: &reqwest::Client, session: &HeaderMap) -> TokenSet {
    let backend_url = get_backend_url();

    let res = http
        .post(format!("{backend_url}/oidc/device"))
        .form(&DeviceGrantRequest {
            client_id: ID.to_string(),
            client_secret: None,
            scope: Some("openid email".to_string()),
            nonce: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let code = res.json::<serde_json::Value>().await.unwrap();

    let res = http
        .post(format!("{backend_url}/oidc/device/verify"))
        .headers(session.clone())
        .json(&DeviceVerifyRequest {
            user_code: code["user_code"].as_str().unwrap().to_string(),
            pow: get_solved_pow().await,
            device_accepted: DeviceAcceptedRequest::Accept,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 202);

    tokio::time::sleep(Duration::from_secs(code["interval"].as_u64().unwrap())).await;
    let res = http
        .post(format!("{backend_url}/oidc/token"))
        .form(&TokenRequest {
            grant_type: GrantType::DeviceCode,
            device_code: Some(code["device_code"].as_str().unwrap().to_string()),
            client_id: Some(ID.to_string()),
            ..Default::default()
        })
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    res.json().await.unwrap()
}

async fn try_refresh(http: &reqwest::Client, ts: &TokenSet) -> reqwest::Response {
    http.post(format!("{}/oidc/token", get_backend_url()))
        .form(&TokenRequest {
            grant_type: GrantType::RefreshToken,
            client_id: Some(ID.to_string()),
            refresh_token: ts.refresh_token.clone(),
            ..Default::default()
        })
        .send()
        .await
        .unwrap()
}

async fn refresh(http: &reqwest::Client, ts: &TokenSet) -> TokenSet {
    let res = try_refresh(http, ts).await;
    assert_eq!(res.status(), 200);
    res.json().await.unwrap()
}

async fn userinfo_status(http: &reqwest::Client, ts: &TokenSet) -> u16 {
    http.get(format!("{}/oidc/userinfo", get_backend_url()))
        .bearer_auth(&ts.access_token)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

async fn find_device(
    http: &reqwest::Client,
    session: &HeaderMap,
    user_id: &str,
    device_id: &str,
) -> Device {
    http.get(format!("{}/users/{user_id}/devices", get_backend_url()))
        .headers(session.clone())
        .send()
        .await
        .unwrap()
        .json::<Vec<Device>>()
        .await
        .unwrap()
        .into_iter()
        .find(|d| d.id == device_id)
        .expect("the device to exist")
}

async fn delete_device(
    http: &reqwest::Client,
    session: &HeaderMap,
    user_id: &str,
    device_id: &str,
) -> u16 {
    http.delete(format!("{}/users/{user_id}/devices", get_backend_url()))
        .headers(session.clone())
        .json(&serde_json::json!({ "device_id": device_id }))
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

fn device_id(ts: &TokenSet) -> String {
    decode_claims(&ts.access_token)["did"]
        .as_str()
        .expect("the `did` claim to exist in a device token")
        .to_string()
}

/// All claims, except for the ones that must be different for each token.
fn stable_claims(token: &str) -> serde_json::Value {
    let mut claims = decode_claims(token);
    let map = claims.as_object_mut().unwrap();
    for key in ["iat", "nbf", "exp", "jti", "at_hash"] {
        map.remove(key);
    }
    claims
}

fn lifetime(token: &str) -> i64 {
    let claims = decode_claims(token);
    claims["exp"].as_i64().unwrap() - claims["iat"].as_i64().unwrap()
}

/// A device must stay a device after token refreshes, and revoking it must cut off exactly this
/// one device, no matter how often it has refreshed its tokens before.
#[tokio::test]
async fn test_device_revocation() -> Result<(), Box<dyn Error>> {
    let http = reqwest::Client::new();
    let admin = get_auth_headers().await?;
    create_client(&http, &admin).await;

    // a normal browser login of the same user and client, which must never be touched
    let (session, browser) = session_headers_for_client(ID, None, REDIRECT_URI).await;
    let claims = decode_claims(&browser.access_token);
    let user_id = claims["sub"].as_str().unwrap();
    assert!(claims.get("did").is_none());

    // (1) the refreshed tokens still belong to the device
    let first = link_device(&http, &session).await;
    let did = device_id(&first);
    let before = find_device(&http, &session, user_id, &did).await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    let second = refresh(&http, &first).await;
    let third = refresh(&http, &second).await;
    let (rt_first, rt_third) = (
        first.refresh_token.as_ref().unwrap(),
        third.refresh_token.as_ref().unwrap(),
    );
    assert_eq!(device_id(&third), did);
    assert_eq!(
        stable_claims(&first.access_token),
        stable_claims(&third.access_token)
    );
    assert_eq!(
        stable_claims(first.id_token.as_ref().unwrap()),
        stable_claims(third.id_token.as_ref().unwrap())
    );
    assert_eq!(stable_claims(rt_first), stable_claims(rt_third));
    assert_eq!(lifetime(&first.access_token), lifetime(&third.access_token));
    assert_eq!(lifetime(rt_first), lifetime(rt_third));
    // a refresh token can be used only once
    assert_eq!(try_refresh(&http, &first).await.status(), 404);

    // the expirations follow the current tokens
    let after = find_device(&http, &session, user_id, &did).await;
    assert!(after.access_exp > before.access_exp);
    assert!(after.refresh_exp > before.refresh_exp);
    assert!(after.refresh_exp.unwrap() >= decode_claims(rt_third)["exp"].as_i64().unwrap());

    // (2) revoking one device does not affect another one or the browser
    let other = refresh(&http, &link_device(&http, &session).await).await;
    assert!(device_id(&other) != did);
    assert_eq!(userinfo_status(&http, &third).await, 200);

    // nobody else can revoke it
    let (user, user_session) = create_user(&http, &admin).await;
    for uid in [user_id, user.id.as_str()] {
        let status = delete_device(&http, &user_session, uid, &did).await;
        assert!(status == 401 || status == 403);
    }
    assert_eq!(userinfo_status(&http, &third).await, 200);

    assert_eq!(delete_device(&http, &session, user_id, &did).await, 200);
    for ts in [&first, &second, &third] {
        assert_eq!(userinfo_status(&http, ts).await, 401);
        assert_eq!(try_refresh(&http, ts).await.status(), 404);
    }
    let revoked = find_device(&http, &session, user_id, &did).await;
    assert_eq!(revoked.refresh_exp, None);

    assert_eq!(userinfo_status(&http, &other).await, 200);
    refresh(&http, &other).await;
    assert_eq!(userinfo_status(&http, &browser).await, 200);
    let browser = refresh(&http, &browser).await;
    assert!(decode_claims(&browser.access_token).get("did").is_none());

    // (3) a revocation during a refresh always wins
    for delay in [0, 2, 4, 8, 12, 20] {
        let ts = link_device(&http, &session).await;
        let ts = refresh(&http, &ts).await;
        let did = device_id(&ts);
        let (res, status) = tokio::join!(try_refresh(&http, &ts), async {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            delete_device(&http, &session, user_id, &did).await
        });
        assert_eq!(status, 200);
        assert_eq!(try_refresh(&http, &ts).await.status(), 404);
        if res.status() == 200 {
            let ts = res.json::<TokenSet>().await?;
            assert_eq!(userinfo_status(&http, &ts).await, 401);
            assert_eq!(try_refresh(&http, &ts).await.status(), 404);
        } else {
            assert_eq!(res.status(), 404);
        }
        let revoked = find_device(&http, &session, user_id, &did).await;
        assert_eq!(revoked.refresh_exp, None);
    }

    // (4) a new password and a forced logout do not affect devices with the default config, but
    // disabling the user does, even if the user is being enabled again afterwards
    let ts = refresh(&http, &link_device(&http, &user_session).await).await;
    let did = device_id(&ts);
    update_user(&http, &admin, &user, Some("123SuperSafe1234"), true).await;
    let ts = refresh(&http, &ts).await;
    let res = http
        .delete(format!("{}/sessions/{}", get_backend_url(), user.id))
        .headers(admin.clone())
        .send()
        .await?;
    assert_eq!(res.status(), 200);
    let ts = refresh(&http, &ts).await;

    update_user(&http, &admin, &user, None, false).await;
    update_user(&http, &admin, &user, None, true).await;
    assert_eq!(try_refresh(&http, &ts).await.status(), 404);
    let revoked = find_device(&http, &admin, &user.id, &did).await;
    assert_eq!(revoked.refresh_exp, None);

    // (5) a token can be used only once, even in parallel, and only the winner gets new ones
    for _ in 0..5 {
        let ts = link_device(&http, &session).await;
        let did = device_id(&ts);
        let winner = one_winner(&http, &ts).await;
        assert_eq!(device_id(&winner), did);
        assert_eq!(userinfo_status(&http, &winner).await, 200);
        assert_eq!(try_refresh(&http, &ts).await.status(), 404);

        let device = find_device(&http, &session, user_id, &did).await;
        let exp = decode_claims(winner.refresh_token.as_ref().unwrap())["exp"].clone();
        assert!(device.refresh_exp.unwrap() >= exp.as_i64().unwrap());
        refresh(&http, &winner).await;
    }

    // (6) a device that gives back one of its tokens is disconnected and the list must say so
    for use_refresh_token in [true, false] {
        let first = link_device(&http, &session).await;
        let ts = refresh(&http, &first).await;
        let did = device_id(&ts);
        let (token, hint) = if use_refresh_token {
            (ts.refresh_token.as_ref().unwrap(), "refresh_token")
        } else {
            (&ts.access_token, "access_token")
        };
        let res = http
            .post(format!("{}/oidc/token/revoke", get_backend_url()))
            .form(&[
                ("token", token.as_str()),
                ("token_type_hint", hint),
                ("client_id", ID),
            ])
            .send()
            .await?;
        assert_eq!(res.status(), 200);

        let revoked = find_device(&http, &session, user_id, &did).await;
        assert_eq!(revoked.refresh_exp, None);
        assert_eq!(try_refresh(&http, &ts).await.status(), 404);
        for ts in [&first, &ts] {
            assert_eq!(userinfo_status(&http, ts).await, 401);
        }
    }
    assert_eq!(userinfo_status(&http, &browser).await, 200);

    Ok(())
}

/// Uses the same refresh token many times at once.
async fn one_winner(http: &reqwest::Client, ts: &TokenSet) -> TokenSet {
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let (http, ts) = (http.clone(), ts.clone());
        tasks.spawn(async move { try_refresh(&http, &ts).await });
    }
    let mut winner = None;
    for res in tasks.join_all().await {
        if res.status() == 200 {
            assert!(winner.is_none(), "the token was used twice");
            winner = Some(res.json::<TokenSet>().await.unwrap());
        } else {
            assert_eq!(res.status(), 404);
        }
    }
    winner.expect("one refresh to succeed")
}
