//! Ends a session while a request still works with a copy of it. Starts its own Hiqlite node in a
//! temporary directory, no running backend is needed.

use common::start_db;
use rauthy_data::database::DB;
use rauthy_data::entity::sessions::Session;
use rauthy_data::entity::users::User;
use rauthy_error::ErrorResponseType;
use std::error::Error;
use std::time::Duration;

mod common;

#[tokio::test(flavor = "multi_thread")]
async fn test_session_ended() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!("rauthy-session-ended-{}", std::process::id()));
    start_db(&dir).await?;

    let user = User::insert(User {
        email: "user@localhost".to_string(),
        given_name: "user".to_string(),
        ..Default::default()
    })
    .await
    .unwrap();

    let mut session = Session::new(Duration::from_secs(60), None);
    session.upsert().await.unwrap();
    session.validate_not_ended().await.unwrap_err();
    session.set_authenticated(&user).await.unwrap();
    session.validate_not_ended().await.unwrap();
    session.set_mfa(true).await.unwrap();
    session.validate_not_ended().await.unwrap();
    assert!(Session::find(session.id.clone()).await.unwrap().is_mfa);

    Session::invalidate_for_user(&user.id).await.unwrap();
    let err = session.validate_not_ended().await.unwrap_err();
    assert_eq!(err.error, ErrorResponseType::Unauthorized);
    // nothing brings it back
    session.set_mfa(true).await.unwrap_err();
    session.set_authenticated(&user).await.unwrap_err();
    assert!(Session::find(session.id.clone()).await.is_err());

    let _ = DB::hql().shutdown().await;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
