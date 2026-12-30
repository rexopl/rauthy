use common::{CLIENT_ID, CLIENT_SECRET, get_backend_url, session_headers_for_client};
use rauthy_api_types::oidc::{GrantType, TokenRequest};
use rauthy_service::token_set::TokenSet;
use reqwest::header::HeaderMap;
use reqwest::{Client, Response};
use std::error::Error;

mod common;

async fn login() -> (HeaderMap, TokenSet) {
    session_headers_for_client(
        CLIENT_ID,
        Some(CLIENT_SECRET),
        "http://localhost:3000/oidc/callback",
    )
    .await
}

async fn session_info(http: &Client, headers: &HeaderMap) -> Response {
    http.get(format!("{}/oidc/sessioninfo", get_backend_url()))
        .headers(headers.clone())
        .send()
        .await
        .unwrap()
}

async fn introspect(http: &Client, token: &str) -> Response {
    http.post(format!("{}/oidc/introspect", get_backend_url()))
        .basic_auth(CLIENT_ID, Some(CLIENT_SECRET))
        .form(&[("token", token)])
        .send()
        .await
        .unwrap()
}

async fn refresh(http: &Client, tokens: &TokenSet) -> Response {
    http.post(format!("{}/oidc/token", get_backend_url()))
        .form(&TokenRequest {
            grant_type: GrantType::RefreshToken,
            client_id: Some(CLIENT_ID.to_string()),
            client_secret: Some(CLIENT_SECRET.to_string()),
            refresh_token: tokens.refresh_token.clone(),
            ..Default::default()
        })
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn test_delete_all_sessions() -> Result<(), Box<dyn Error>> {
    let http = Client::new();
    let url = format!("{}/sessions", get_backend_url());

    let (headers_1, tokens_1) = login().await;
    let (headers_2, tokens_2) = login().await;

    // make sure everything works before
    for headers in [&headers_1, &headers_2] {
        assert_eq!(session_info(&http, headers).await.status(), 200);
    }
    let res = refresh(&http, &tokens_1).await;
    assert_eq!(res.status(), 200);
    let tokens_1: TokenSet = res.json().await?;
    for tokens in [&tokens_1, &tokens_2] {
        let res = introspect(&http, &tokens.access_token).await;
        assert_eq!(res.status(), 200);
        assert_eq!(res.json::<serde_json::Value>().await?["active"], true);
    }

    // no session -> no access
    let res = http.delete(&url).send().await?;
    assert_eq!(res.status(), 401);
    assert_eq!(session_info(&http, &headers_2).await.status(), 200);

    let res = http.delete(&url).headers(headers_1.clone()).send().await?;
    assert_eq!(res.status(), 200);

    // sessions, refresh tokens and issued tokens must all be gone now
    for headers in [&headers_1, &headers_2] {
        assert_eq!(session_info(&http, headers).await.status(), 401);
    }
    for tokens in [&tokens_1, &tokens_2] {
        assert_eq!(refresh(&http, tokens).await.status(), 404);
        assert_eq!(
            introspect(&http, &tokens.access_token).await.status(),
            401,
            "an issued token must be revoked"
        );
    }

    // a new login must work as usual
    let (headers, tokens) = login().await;
    assert_eq!(session_info(&http, &headers).await.status(), 200);
    assert_eq!(introspect(&http, &tokens.access_token).await.status(), 200);
    assert_eq!(refresh(&http, &tokens).await.status(), 200);

    Ok(())
}
