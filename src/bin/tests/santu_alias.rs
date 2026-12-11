//! SantuOS (#1301): login with an alias (`<name>.<digits>@kids.id.santuos.com`) resolved by the
//! family service. Needs the test backend started with
//! `SANTU_ALIAS_RESOLVER_URL=http://127.0.0.1:9099/resolve SANTU_ALIAS_RESOLVER_KEY=test-key`, so it
//! is ignored by default; run it with `cargo test --test santu_alias -- --ignored`.
use crate::common::{PASSWORD, USERNAME, get_auth_headers, get_backend_url, get_solved_pow};
use actix_web::{App, HttpRequest, HttpResponse, HttpServer, web};
use rauthy_api_types::oidc::LoginRequest;
use rauthy_api_types::users::UserResponseSimple;
use rauthy_common::utils::base64_url_encode;
use std::error::Error;
use std::sync::{Arc, Mutex};
use std::thread;

mod common;

const ALIAS: &str = "kot.123456";
const ALIAS_LOGIN: &str = "kot.123456@kids.id.santuos.com";

#[derive(Clone)]
struct Stub {
    user_id: String,
    calls: Arc<Mutex<Vec<(String, String)>>>,
}

async fn resolve(req: HttpRequest, stub: web::Data<Stub>, body: web::Json<serde_json::Value>) -> HttpResponse {
    let key = req
        .headers()
        .get("X-Internal-Key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let alias = body["alias"].as_str().unwrap_or_default().to_string();
    stub.calls.lock().unwrap().push((key.clone(), alias.clone()));
    if key == "test-key" && alias == ALIAS {
        HttpResponse::Ok().json(serde_json::json!({ "ok": true, "user_id": stub.user_id }))
    } else {
        HttpResponse::NotFound().json(serde_json::json!({ "ok": false, "code": "not_found" }))
    }
}

fn serve_stub(stub: Stub) {
    thread::spawn(move || {
        let system = actix_web::rt::System::new();
        system.block_on(async {
            HttpServer::new(move || {
                App::new()
                    .app_data(web::Data::new(stub.clone()))
                    .route("/resolve", web::post().to(resolve))
            })
            .bind(("127.0.0.1", 9099))
            .expect("bind 9099")
            .run()
            .await
            .unwrap();
        });
    });
}

/// Returns the status of the first login step (202 = logged in).
async fn login_status(email: &str, password: &str) -> u16 {
    let backend_url = get_backend_url();
    let client = reqwest::Client::new();
    let redirect_uri = format!("{backend_url}/oidc/callback");
    let challenge_plain = "oDXug9zfYqfz8ejcqMpALRPXfW8QhbKV2AVuScAt8xrLKDAmaRYQ4yRi2uqcH9ys";
    let challenge_s256 = base64_url_encode(rauthy_common::sha256!(challenge_plain.as_bytes()));
    let url_auth = format!(
        "{backend_url}/oidc/authorize?client_id=rauthy&redirect_uri={redirect_uri}\
         &response_type=code&code_challenge={challenge_s256}&code_challenge_method=S256"
    );
    let res = client
        .post(format!("{backend_url}/oidc/session"))
        .send()
        .await
        .unwrap();
    let headers = common::cookie_csrf_headers_from_res_direct(res).await.unwrap();
    let req = LoginRequest {
        email: Some(email.to_string()),
        password: Some(password.to_string()),
        pow: get_solved_pow().await,
        client_id: "rauthy".to_string(),
        redirect_uri,
        scopes: None,
        state: None,
        nonce: Some("MySuperNonce".to_string()),
        code_challenge: Some(challenge_s256),
        code_challenge_method: Some("S256".to_string()),
        resource: None,
        resident_key_token: None,
        fwda: None,
    };
    client
        .post(&url_auth)
        .headers(headers)
        .json(&req)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
#[ignore]
async fn alias_login_goes_through_the_resolver() -> Result<(), Box<dyn Error>> {
    let auth_headers = get_auth_headers().await?;
    let users = reqwest::Client::new()
        .get(format!("{}/users", get_backend_url()))
        .headers(auth_headers)
        .send()
        .await?
        .json::<Vec<UserResponseSimple>>()
        .await?;
    let admin_id = users.iter().find(|u| u.email == USERNAME).expect("init admin").id.clone();

    let stub = Stub { user_id: admin_id, calls: Arc::new(Mutex::new(Vec::new())) };
    serve_stub(stub.clone());
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // the alias logs in as the user the resolver names
    assert_eq!(login_status(ALIAS_LOGIN, PASSWORD).await, 202);
    // a wrong password for a good alias is refused like any other wrong password
    assert_eq!(login_status(ALIAS_LOGIN, "definitely-wrong-password").await, 401);
    // unknown alias, the resolver answers 404: refused, never a login
    assert_eq!(login_status("kot.999999@kids.id.santuos.com", PASSWORD).await, 401);
    // not alias-shaped (UUID-like technical login for a missing user): resolver is not asked
    let before = stub.calls.lock().unwrap().len();
    assert_eq!(login_status("3f2a9c1e-7d4b-4a52-9d1e-0a1b2c3d4e5f@kids.id.santuos.com", PASSWORD).await, 401);
    assert_eq!(stub.calls.lock().unwrap().len(), before);
    // the normal e-mail login keeps working
    assert_eq!(login_status(USERNAME, PASSWORD).await, 202);

    let calls = stub.calls.lock().unwrap().clone();
    assert!(calls.iter().all(|(key, _)| key == "test-key"), "internal key is always sent");
    assert!(calls.iter().any(|(_, alias)| alias == ALIAS));
    Ok(())
}
