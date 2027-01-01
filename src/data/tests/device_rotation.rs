//! Completes token rotations of a device. Starts its own Hiqlite node in a temporary directory, no
//! running backend is needed.

use common::start_db;
use hiqlite::macros::params;
use rauthy_data::database::DB;
use rauthy_data::entity::devices::{DeviceEntity, UsedRefreshToken};
use rauthy_data::entity::issued_tokens::IssuedToken;
use rauthy_data::entity::refresh_tokens::RefreshToken;
use rauthy_data::entity::refresh_tokens_devices::RefreshTokenDevice;
use rauthy_data::entity::users::User;
use std::error::Error;

mod common;

const DEVICE: &str = "device";

/// Refresh token ids must be longer than what is printed for debugging.
fn id(name: &str) -> String {
    format!("token-{name}")
}

async fn save_token(name: &str, user_id: &str, jti: Option<String>) {
    RefreshTokenDevice::create(id(name), DEVICE.into(), user_id.into(), 0, 1000, None, jti)
        .await
        .unwrap();
}

async fn exists(name: &str) -> bool {
    RefreshTokenDevice::find_opt(&id(name))
        .await
        .unwrap()
        .is_some()
}

async fn finish(used: UsedRefreshToken<'_>, exp: i64) -> bool {
    DeviceEntity::finish_rotation(DEVICE, used, exp, exp + 10)
        .await
        .unwrap()
}

async fn exps() -> (i64, Option<i64>) {
    let device = DeviceEntity::find(DEVICE).await.unwrap();
    (device.access_exp, device.refresh_exp)
}

async fn revoke(way: u8, user_id: &str) {
    match way {
        0 => DeviceEntity::delete_refresh_tokens(DEVICE).await,
        1 => RefreshTokenDevice::invalidate_all_for_user(user_id).await,
        _ => RefreshTokenDevice::invalidate_all().await,
    }
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_finish_rotation() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!("rauthy-device-rotation-{}", std::process::id()));
    start_db(&dir).await?;

    let user = User::insert(User {
        email: "device@localhost".to_string(),
        given_name: "device".to_string(),
        ..Default::default()
    })
    .await
    .unwrap();
    DB::hql()
        .execute(
            r#"
INSERT INTO clients
(id, enabled, confidential, redirect_uris, flows_enabled, access_token_alg, id_token_alg,
 auth_code_lifetime, access_token_lifetime, scopes, default_scopes, force_mfa)
VALUES ($1, true, false, '', '', 'EdDSA', 'EdDSA', 60, 60, '', '', false)"#,
            params!("client"),
        )
        .await?;
    DeviceEntity {
        id: DEVICE.to_string(),
        client_id: "client".to_string(),
        user_id: Some(user.id.clone()),
        created: 1,
        access_exp: 1,
        refresh_exp: Some(1),
        peer_ip: "127.0.0.1".to_string(),
        name: DEVICE.to_string(),
    }
    .insert()
    .await
    .unwrap();

    // The used token is consumed, and only once. The second try must not change anything.
    save_token("first", &user.id, None).await;
    save_token("second", &user.id, None).await;
    let first = id("first");
    assert!(finish(UsedRefreshToken::Device(&first), 100).await);
    assert!(!exists("first").await);
    assert!(exists("second").await);
    assert_eq!(exps().await, (100, Some(110)));
    assert!(!finish(UsedRefreshToken::Device(&first), 200).await);
    assert!(exists("second").await);
    assert_eq!(exps().await, (100, Some(110)));

    // The unused replacement goes together with its access token.
    let issued = IssuedToken::create(Some(&user.id), Some(DEVICE), None, i64::MAX)
        .await
        .unwrap();
    save_token("unused", &user.id, Some(issued.jti.clone())).await;
    IssuedToken::validate_not_revoked(&issued.jti)
        .await
        .unwrap();
    for _ in 0..2 {
        RefreshTokenDevice::discard_replacement(&id("unused"))
            .await
            .unwrap();
    }
    assert!(!exists("unused").await);
    assert!(
        IssuedToken::validate_not_revoked(&issued.jti)
            .await
            .is_err()
    );
    assert!(exists("second").await);

    // An older token that was saved without its device.
    let create_unlinked = async || {
        let (id, uid) = (id("unlinked"), user.id.clone());
        RefreshToken::create(id, uid, 0, 1000, None, false, None, None)
            .await
            .unwrap()
            .id
    };
    let unlinked = create_unlinked().await;
    assert!(finish(UsedRefreshToken::Unlinked(&unlinked), 300).await);
    assert!(RefreshToken::find_opt(&unlinked).await.unwrap().is_none());
    assert_eq!(exps().await, (300, Some(310)));
    assert!(!finish(UsedRefreshToken::Unlinked(&unlinked), 400).await);
    assert_eq!(exps().await, (300, Some(310)));

    // A failure in between changes nothing, so the same token can be used again.
    let second = id("second");
    DB::hql()
        .execute(
            r#"
CREATE TRIGGER no_delete BEFORE DELETE ON refresh_tokens_devices
BEGIN SELECT RAISE(ABORT, 'failure'); END"#,
            params!(),
        )
        .await?;
    DeviceEntity::finish_rotation(DEVICE, UsedRefreshToken::Device(&second), 500, 510)
        .await
        .unwrap_err();
    assert!(exists("second").await);
    assert_eq!(exps().await, (300, Some(310)));
    DB::hql()
        .execute("DROP TRIGGER no_delete", params!())
        .await?;

    // A revocation that comes first always wins and no used token is left behind.
    let unlinked = create_unlinked().await;
    DeviceEntity::delete_refresh_tokens(DEVICE).await.unwrap();
    save_token("second", &user.id, None).await;
    assert!(!finish(UsedRefreshToken::Device(&second), 600).await);
    assert!(!finish(UsedRefreshToken::Unlinked(&unlinked), 600).await);
    assert!(!exists("second").await);
    assert!(RefreshToken::find_opt(&unlinked).await.unwrap().is_none());
    assert_eq!(exps().await, (300, None));

    // Every revocation ends an access which would still be valid, and never extends an old one.
    let far = i64::MAX / 2;
    for way in 0..3 {
        DB::hql()
            .execute(
                "UPDATE devices SET access_exp = $1, refresh_exp = $1 WHERE id = $2",
                params!(far, DEVICE),
            )
            .await?;
        revoke(way, &user.id).await;
        let (access_exp, refresh_exp) = exps().await;
        assert!(access_exp <= chrono::Utc::now().timestamp(), "way {way}");
        assert_eq!(refresh_exp, None, "way {way}");

        DB::hql()
            .execute(
                "UPDATE devices SET access_exp = 300 WHERE id = $1",
                params!(DEVICE),
            )
            .await?;
        revoke(way, &user.id).await;
        assert_eq!(exps().await, (300, None), "way {way}");
    }

    let _ = DB::hql().shutdown().await;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
