use common::{
    PASSWORD, USERNAME, cookie_csrf_headers_from_res_direct, get_backend_url, get_solved_pow,
    session_headers, session_headers_with,
};
use rauthy_api_types::generic::Language;
use rauthy_api_types::oidc::LoginRequest;
use rauthy_api_types::users::{NewUserRequest, UpdateUserRequest, UserResponse};
use reqwest::Client;
use reqwest::header::HeaderMap;
use std::error::Error;

mod common;

const EMAIL: &str = "login_rejected@localhost.de";
const PWD: &str = "123SuperSafe123";

/// Returns the answer without its timestamp.
async fn login(email: &str, password: Option<&str>) -> (u16, serde_json::Value) {
    let http = Client::new();
    let backend = get_backend_url();

    let res = http
        .post(format!("{backend}/oidc/session"))
        .send()
        .await
        .unwrap();
    let headers = cookie_csrf_headers_from_res_direct(res).await.unwrap();

    let res = http
        .post(format!("{backend}/oidc/authorize"))
        .headers(headers)
        .json(&LoginRequest {
            email: Some(email.to_string()),
            password: password.map(String::from),
            pow: get_solved_pow().await,
            client_id: "rauthy".to_string(),
            redirect_uri: format!("{backend}/oidc/callback"),
            scopes: None,
            state: None,
            nonce: None,
            code_challenge: Some("sZdKo4CN8eJ2lR8Sd-O7yuBiuIMGzoXQ1HKfNzhLNAY".to_string()),
            code_challenge_method: Some("S256".to_string()),
            resource: None,
            resident_key_token: None,
            fwda: None,
        })
        .send()
        .await
        .unwrap();

    let status = res.status().as_u16();
    let mut body = res.json::<serde_json::Value>().await.unwrap_or_default();
    if let Some(obj) = body.as_object_mut() {
        obj.remove("timestamp");
    }
    (status, body)
}

async fn update_user(
    admin: &HeaderMap,
    user: &UserResponse,
    password: Option<String>,
    enabled: bool,
) {
    let res = Client::new()
        .put(format!("{}/users/{}", get_backend_url(), user.id))
        .headers(admin.clone())
        .json(&UpdateUserRequest {
            email: user.email.clone(),
            given_name: user.given_name.clone(),
            family_name: user.family_name.clone(),
            language: Some(Language::En),
            password,
            roles: vec![],
            groups: None,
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

/// A rejected login must never tell, if it is because of an unknown E-Mail, a wrong password, or a
/// disabled user.
#[tokio::test]
async fn test_rejected_logins_are_indistinguishable() -> Result<(), Box<dyn Error>> {
    let (admin, _) = session_headers().await;

    let res = Client::new()
        .post(format!("{}/users", get_backend_url()))
        .headers(admin.clone())
        .json(&NewUserRequest {
            given_name: Some("Login".to_string()),
            family_name: None,
            email: EMAIL.to_string(),
            preferred_username: None,
            language: Language::En,
            roles: vec![],
            groups: None,
            user_expires: None,
            tz: None,
        })
        .send()
        .await?;
    assert_eq!(res.status(), 200);
    let user = res.json::<UserResponse>().await?;

    // make sure the password works, so that being disabled is the only reason below
    update_user(&admin, &user, Some(PWD.to_string()), true).await;
    session_headers_with(EMAIL, PWD).await;
    update_user(&admin, &user, None, false).await;

    let expected = (
        401,
        serde_json::json!({ "error": "Unauthorized", "message": "Invalid user credentials" }),
    );

    // 1st step in the UI without a password
    assert_eq!(login("unknown@localhost.de", None).await, expected);
    assert_eq!(login(USERNAME, None).await, expected);
    assert_eq!(login(EMAIL, None).await, expected);

    // 2nd step - a good login after each failed one resets the counter for this IP
    for (email, password) in [
        ("unknown@localhost.de", PASSWORD),
        (USERNAME, "WrongPassword123"),
        (EMAIL, "WrongPassword123"),
        (EMAIL, PWD),
    ] {
        assert_eq!(login(email, Some(password)).await, expected, "{email}");
        assert_eq!(login(USERNAME, Some(PASSWORD)).await.0, 202);
    }

    let res = Client::new()
        .delete(format!("{}/users/{}", get_backend_url(), user.id))
        .headers(admin)
        .send()
        .await?;
    assert_eq!(res.status(), 204);

    Ok(())
}
