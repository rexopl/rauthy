use crate::common::{get_auth_headers, get_backend_url, get_solved_pow, session_headers_with};
use pretty_assertions::assert_eq;
use rauthy_api_types::clients::{NewClientRequest, UpdateClientRequest};
use rauthy_api_types::generic::Language;
use rauthy_api_types::oidc::{
    DeviceAcceptedRequest, DeviceGrantRequest, DeviceVerifyRequest, GrantType, JwkKeyPairAlg,
    TokenRequest,
};
use rauthy_api_types::users::{NewUserRequest, UpdateUserRequest, UserResponse};
use reqwest::header::HeaderMap;
use serde_json::{Value, json};
use std::error::Error;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time;

mod common;

const CLIENT: &str = "revoke_test";
const PWD: &str = "123SuperSafe123";
const BAD_IP: &str = "203.0.113.7";

/// The links are sent by E-Mail only, so they must come from the database of the test backend.
async fn query(sql: &str, user_id: &str) -> Vec<String> {
    if std::env::var("HIQLITE").as_deref() == Ok("false") {
        let (client, conn) = tokio_postgres::connect(
            "host=localhost user=rauthy password=123SuperSafe dbname=rauthy",
            tokio_postgres::NoTls,
        )
        .await
        .unwrap();
        tokio::spawn(conn);
        let rows = client.query(sql, &[&user_id]).await.unwrap();
        rows.iter().map(|row| row.get(0)).collect()
    } else {
        let conn = rusqlite::Connection::open_with_flags(
            "../../data/state_machine/db/hiqlite.db",
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        conn.busy_timeout(Duration::from_secs(5)).unwrap();
        let mut stmt = conn.prepare(sql).unwrap();
        stmt.query_map([user_id], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<String>, _>>()
            .unwrap()
    }
}

/// All links that still can be used.
async fn open_links(user_id: &str) -> Vec<String> {
    let sql = "SELECT id FROM magic_links WHERE user_id = $1 AND used = false";
    query(sql, user_id).await
}

async fn revoke_codes(user_id: &str) -> Vec<String> {
    query("SELECT code FROM user_revoke WHERE user_id = $1", user_id).await
}

/// A request that has been sent completely except for the second half of its body.
struct PendingRequest {
    stream: TcpStream,
    rest: Vec<u8>,
}

impl PendingRequest {
    async fn finish(mut self) -> u16 {
        self.stream.write_all(&self.rest).await.unwrap();
        let mut res = String::new();
        self.stream.read_to_string(&mut res).await.unwrap();
        let status = res.strip_prefix("HTTP/1.1 ").unwrap();
        status[..3].parse().unwrap()
    }
}

struct Test {
    http: reqwest::Client,
    admin: HeaderMap,
}

impl Test {
    fn url(&self, path: &str) -> String {
        format!("{}{path}", get_backend_url())
    }

    async fn create_client(&self) {
        // may still exist from an earlier run
        let _ = self
            .http
            .post(self.url("/clients"))
            .headers(self.admin.clone())
            .json(&NewClientRequest {
                id: CLIENT.to_string(),
                secret: None,
                name: Some("Czat SantuOS".to_string()),
                confidential: false,
                redirect_uris: vec!["http://localhost/callback".to_string()],
                post_logout_redirect_uris: None,
            })
            .send()
            .await
            .unwrap();
        let res = self
            .http
            .put(self.url(&format!("/clients/{CLIENT}")))
            .headers(self.admin.clone())
            .json(&UpdateClientRequest {
                name: Some("Czat SantuOS".to_string()),
                confidential: false,
                redirect_uris: vec!["http://localhost/callback".to_string()],
                post_logout_redirect_uris: None,
                allowed_origins: None,
                enabled: true,
                flows_enabled: vec![GrantType::DeviceCode, GrantType::RefreshToken],
                access_token_alg: JwkKeyPairAlg::EdDSA,
                id_token_alg: JwkKeyPairAlg::EdDSA,
                auth_code_lifetime: 60,
                access_token_lifetime: 300,
                scopes: vec!["openid".to_string()],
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

    async fn create_user(&self, email: &str) -> String {
        let res = self
            .http
            .post(self.url("/users"))
            .headers(self.admin.clone())
            .json(&NewUserRequest {
                given_name: Some("Revoke".to_string()),
                family_name: None,
                email: email.to_string(),
                preferred_username: None,
                language: Language::Pl,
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

        let res = self
            .http
            .put(self.url(&format!("/users/{}", user.id)))
            .headers(self.admin.clone())
            .json(&UpdateUserRequest {
                email: email.to_string(),
                given_name: user.given_name,
                family_name: None,
                language: Some(Language::Pl),
                password: Some(PWD.to_string()),
                roles: user.roles,
                groups: None,
                enabled: true,
                email_verified: true,
                user_expires: None,
                user_values: None,
            })
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        user.id
    }

    async fn email(&self, user_id: &str) -> String {
        self.http
            .get(self.url(&format!("/users/{user_id}")))
            .headers(self.admin.clone())
            .send()
            .await
            .unwrap()
            .json::<UserResponse>()
            .await
            .unwrap()
            .email
    }

    /// Requests a new address and returns the link to confirm it.
    async fn request_email(&self, session: &HeaderMap, user_id: &str, email: &str) -> String {
        let res = self
            .http
            .put(self.url(&format!("/users/{user_id}/self")))
            .headers(session.clone())
            .json(&json!({ "email": email, "given_name": "Revoke" }))
            .send()
            .await
            .unwrap();
        assert!(res.status().is_success(), "{}", res.status());

        let sql = "SELECT id FROM magic_links WHERE user_id = $1 AND usage LIKE 'email_change$%' \
            AND used = false";
        let ids = query(sql, user_id).await;
        assert_eq!(ids.len(), 1);
        self.url(&format!("/users/{user_id}/email_confirm/{}", ids[0]))
    }

    async fn status(&self, url: &str) -> u16 {
        self.http.get(url).send().await.unwrap().status().as_u16()
    }

    async fn session_status(&self, session: &HeaderMap, user_id: &str) -> u16 {
        self.http
            .get(self.url(&format!("/users/{user_id}/devices")))
            .headers(session.clone())
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    }

    /// The link from the E-Mail about a new login, which is sent in the background.
    async fn revoke_link(&self, user_id: &str) -> String {
        for _ in 0..50 {
            if let Some(code) = revoke_codes(user_id).await.first() {
                return self.url(&format!("/users/{user_id}/revoke/{code}?ip={BAD_IP}"));
            }
            time::sleep(Duration::from_millis(100)).await;
        }
        panic!("no revoke code");
    }

    /// Returns the `user_code`, the `device_code` and the interval for polling.
    async fn request_device(&self) -> (String, String, Duration) {
        let code = self
            .http
            .post(self.url("/oidc/device"))
            .form(&DeviceGrantRequest {
                client_id: CLIENT.to_string(),
                client_secret: None,
                scope: Some("openid".to_string()),
                nonce: None,
            })
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        (
            code["user_code"].as_str().unwrap().to_string(),
            code["device_code"].as_str().unwrap().to_string(),
            Duration::from_secs(code["interval"].as_u64().unwrap()),
        )
    }

    /// Lets the user approve a new device and returns the `device_code`.
    async fn approve_device(&self, session: &HeaderMap) -> String {
        let (user_code, device_code, interval) = self.request_device().await;
        let res = self
            .http
            .post(self.url("/oidc/device/verify"))
            .headers(session.clone())
            .json(&approval(user_code).await)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 202);
        time::sleep(interval).await;
        device_code
    }

    /// Starts a request and waits long enough for the backend to look up the session.
    async fn begin(
        &self,
        method: &str,
        path: &str,
        session: &HeaderMap,
        content_type: &str,
        body: String,
    ) -> PendingRequest {
        let mut head = format!(
            "{method} /auth/v1{path} HTTP/1.1\r\nhost: localhost:8081\r\nconnection: close\r\n\
            content-type: {content_type}\r\ncontent-length: {}\r\n",
            body.len()
        );
        for (name, value) in session {
            head.push_str(&format!("{name}: {}\r\n", value.to_str().unwrap()));
        }
        head.push_str("\r\n");

        let (body, rest) = body.as_bytes().split_at(body.len() / 2);
        let mut stream = TcpStream::connect("localhost:8081").await.unwrap();
        stream.write_all(head.as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        time::sleep(Duration::from_millis(500)).await;
        PendingRequest {
            stream,
            rest: rest.to_vec(),
        }
    }

    async fn delete(&self, path: &str) {
        let res = self
            .http
            .delete(self.url(path))
            .headers(self.admin.clone())
            .send()
            .await
            .unwrap();
        assert!(res.status().is_success(), "{}", res.status());
    }

    async fn device_token(&self, device_code: String) -> (u16, Value) {
        let res = self
            .http
            .post(self.url("/oidc/token"))
            .form(&TokenRequest {
                grant_type: GrantType::DeviceCode,
                device_code: Some(device_code),
                client_id: Some(CLIENT.to_string()),
                ..Default::default()
            })
            .send()
            .await
            .unwrap();
        (res.status().as_u16(), res.json().await.unwrap())
    }

    async fn devices(&self, user_id: &str) -> Vec<Value> {
        self.http
            .get(self.url(&format!("/users/{user_id}/devices")))
            .headers(self.admin.clone())
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    /// The texts of all revoked logins for this user. Events are saved in the background.
    async fn events(&self, user_id: &str) -> Vec<String> {
        time::sleep(Duration::from_secs(1)).await;
        self.http
            .post(self.url("/events"))
            .headers(self.admin.clone())
            .json(&json!({
                "from": chrono::Utc::now().timestamp() - 600,
                "level": "info",
                "typ": "UserLoginRevoke",
            }))
            .send()
            .await
            .unwrap()
            .json::<Vec<Value>>()
            .await
            .unwrap()
            .into_iter()
            .map(|event| event["text"].as_str().unwrap().to_string())
            .filter(|text| text.ends_with(&format!(" [user_id: {user_id}]")))
            .collect()
    }
}

async fn approval(user_code: String) -> DeviceVerifyRequest {
    DeviceVerifyRequest {
        user_code,
        pow: get_solved_pow().await,
        device_accepted: DeviceAcceptedRequest::Accept,
    }
}

/// After a login has been revoked, nothing that was requested with it can be finished anymore.
#[tokio::test]
async fn test_login_revoke() -> Result<(), Box<dyn Error>> {
    let t = Test {
        http: reqwest::Client::new(),
        admin: get_auth_headers().await?,
    };
    t.create_client().await;

    // new addresses each time, so the test can run again with the same database
    let run = std::time::UNIX_EPOCH.elapsed()?.as_millis();
    let [mail1, mail2, mail3, mail4, mail5] =
        [1, 2, 3, 4, 5].map(|i| format!("revoke-{run}-{i}@localhost.de"));
    let user_id = t.create_user(&mail1).await;

    // (1) a new address works once and ends the session
    let session = session_headers_with(&mail1, PWD).await;
    let link = t.request_email(&session, &user_id, &mail2).await;
    assert_eq!(t.email(&user_id).await, mail1);
    assert_eq!(t.status(&link).await, 200);
    assert_eq!(t.email(&user_id).await, mail2);
    assert_eq!(t.status(&link).await, 400);
    assert_eq!(t.session_status(&session, &user_id).await, 401);

    // an address that is taken in the meantime changes nothing
    let session = session_headers_with(&mail2, PWD).await;
    let link = t.request_email(&session, &user_id, &mail3).await;
    let other_id = t.create_user(&mail3).await;
    assert_eq!(t.status(&link).await, 400);
    assert_eq!(t.email(&user_id).await, mail2);
    // the other one is for the very first password, which has been set by an admin
    assert_eq!(open_links(&user_id).await.len(), 2);

    // (2) a new address, a new password and a new device are pending during the revocation
    let link = t.request_email(&session, &user_id, &mail4).await;
    let res = t
        .http
        .post(t.url("/users/request_reset"))
        .json(&json!({ "email": mail2, "pow": get_solved_pow().await }))
        .send()
        .await?;
    assert_eq!(res.status(), 200);
    assert_eq!(open_links(&user_id).await.len(), 3);
    let code = t.approve_device(&session).await;
    let revoke = t.revoke_link(&user_id).await;

    // a wrong code does nothing
    t.status(&revoke.replace("?ip", "x?ip")).await;
    assert_eq!(t.session_status(&session, &user_id).await, 200);
    assert_eq!(open_links(&user_id).await.len(), 3);
    assert_eq!(t.events(&user_id).await.len(), 0);

    t.status(&revoke).await;
    assert_eq!(t.session_status(&session, &user_id).await, 401);
    assert!(revoke_codes(&user_id).await.is_empty());
    assert_eq!(t.status(&link).await, 404);
    assert_eq!(t.email(&user_id).await, mail2);
    assert!(open_links(&user_id).await.is_empty());
    let (status, body) = t.device_token(code).await;
    assert_eq!(
        (status, body["error"].as_str()),
        (400, Some("access_denied"))
    );
    assert!(t.devices(&user_id).await.is_empty());

    // the address comes first and the id last, other services rely on it
    let events = t.events(&user_id).await;
    assert_eq!(events.len(), 1);
    let start = format!("User `{mail2}` revoked illegal login from {BAD_IP} (");
    assert!(events[0].starts_with(&start), "{}", events[0]);

    // (3) it makes no difference if a request has been started before the revocation already
    let session = session_headers_with(&mail2, PWD).await;
    let path = format!("/users/{user_id}/self");
    let path_name = format!("{path}/preferred_username");
    let path_picture = format!("/users/{user_id}/picture");
    let json = "application/json";
    let multipart = "multipart/form-data; boundary=xxx";
    let email = json!({ "email": mail4, "given_name": "Revoke" }).to_string();
    let password = json!({
        "given_name": "Revoke", "password_current": PWD, "password_new": "321SuperSafe321"
    });
    let name = json!({ "preferred_username": "revoked" });
    let picture = format!(
        "--xxx\r\ncontent-disposition: form-data; name=\"x\"; filename=\"x.svg\"\r\n\
        content-type: image/svg+xml\r\n\r\n\
        <svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>\r\n--xxx--\r\n",
        " ".repeat(1000)
    );

    let pending = [
        t.begin("PUT", &path, &session, json, email.clone()).await,
        t.begin("PUT", &path_picture, &session, multipart, picture.clone())
            .await,
    ];
    let mut status = Vec::new();
    for request in pending {
        status.push(request.finish().await);
    }
    assert_eq!(status, [202, 200]);
    assert_eq!(open_links(&user_id).await.len(), 1);

    let (user_code, device_code, interval) = t.request_device().await;
    let device = serde_json::to_string(&approval(user_code).await)?;
    let pending = [
        t.begin("PUT", &path, &session, json, email).await,
        t.begin("POST", "/oidc/device/verify", &session, json, device)
            .await,
        t.begin("PUT", &path, &session, json, password.to_string())
            .await,
        t.begin("PUT", &path_name, &session, json, name.to_string())
            .await,
        t.begin("PUT", &path_picture, &session, multipart, picture)
            .await,
    ];
    t.status(&t.revoke_link(&user_id).await).await;
    assert!(revoke_codes(&user_id).await.is_empty());
    status.clear();
    for request in pending {
        status.push(request.finish().await);
    }
    assert_eq!(status, [401, 401, 401, 401, 401]);
    assert!(open_links(&user_id).await.is_empty());
    time::sleep(interval).await;
    assert_eq!(t.device_token(device_code).await.0, 400);
    assert!(t.devices(&user_id).await.is_empty());
    assert_eq!(t.session_status(&session, &user_id).await, 401);

    // (4) the links of other users are untouched and everything works again with a new login
    assert_eq!(t.email(&other_id).await, mail3);
    let session = session_headers_with(&mail2, PWD).await;
    let code = t.approve_device(&session).await;
    assert_eq!(t.device_token(code).await.0, 200);
    let devices = t.devices(&user_id).await;
    assert_eq!(devices.len(), 1);
    let name = devices[0]["name"].as_str().unwrap();
    assert!(name.starts_with("Czat SantuOS ("), "{name}");
    let link = t.request_email(&session, &user_id, &mail5).await;
    assert_eq!(t.status(&link).await, 200);
    assert_eq!(t.email(&user_id).await, mail5);

    // (5) the address never changes after the revocation has been completed
    let mut email = mail5.clone();
    for (i, delay) in [0, 1, 2, 3, 5, 8, 12, 20].into_iter().enumerate() {
        let session = session_headers_with(&email, PWD).await;
        let new = format!("revoke-{run}-race-{i}@localhost.de");
        let link = t.request_email(&session, &user_id, &new).await;
        let revoke = t.revoke_link(&user_id).await;
        let (status, after_revoke) = tokio::join!(
            async {
                time::sleep(Duration::from_millis(delay)).await;
                t.status(&link).await
            },
            async {
                t.status(&revoke).await;
                t.email(&user_id).await
            }
        );
        assert!(revoke_codes(&user_id).await.is_empty());
        assert!(open_links(&user_id).await.is_empty());
        let now = t.email(&user_id).await;
        assert_eq!(now, after_revoke);
        assert_eq!(now, if status == 200 { new } else { email });
        email = now;
    }

    t.delete(&format!("/users/{user_id}")).await;
    t.delete(&format!("/users/{other_id}")).await;
    t.delete(&format!("/clients/{CLIENT}")).await;
    Ok(())
}
