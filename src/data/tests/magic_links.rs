//! Changes a user with a link from an E-Mail. Starts its own Hiqlite node in a temporary directory, no running
//! backend is needed.

use common::start_db;
use rauthy_data::database::DB;
use rauthy_data::entity::magic_links::{MagicLink, MagicLinkUsage};
use rauthy_data::entity::users::User;
use std::error::Error;
use std::time::Duration;

mod common;

async fn insert_user(email: &str) -> User {
    User::insert(User {
        email: email.to_string(),
        given_name: "user".to_string(),
        ..Default::default()
    })
    .await
    .unwrap()
}

async fn create_link(user: &User, usage: MagicLinkUsage) -> MagicLink {
    MagicLink::create(user.id.clone(), Duration::from_secs(60), usage)
        .await
        .unwrap()
}

async fn email(user: &User) -> (String, bool) {
    User::invalidate_cache(&user.id, &user.email).await.unwrap();
    let user = User::find(user.id.clone()).await.unwrap();
    (user.email, user.email_verified)
}

#[tokio::test(flavor = "multi_thread")]
async fn test_finish() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!("rauthy-magic-links-{}", std::process::id()));
    start_db(&dir).await?;

    let user = insert_user("old@localhost").await;
    insert_user("taken@localhost").await;

    // deleted after it has been validated
    let link = create_link(
        &user,
        MagicLinkUsage::EmailChange("new@localhost".to_string()),
    )
    .await;
    MagicLink::delete_all_for_user(&user.id).await.unwrap();
    assert!(!link.finish_email_change("new@localhost").await.unwrap());
    assert_eq!(email(&user).await, ("old@localhost".to_string(), false));

    // a failure changes nothing, so the same link can be used again
    let link = create_link(
        &user,
        MagicLinkUsage::EmailChange("taken@localhost".to_string()),
    )
    .await;
    link.finish_email_change("taken@localhost")
        .await
        .unwrap_err();
    assert_eq!(email(&user).await, ("old@localhost".to_string(), false));
    assert!(!MagicLink::find(&link.id).await.unwrap().used);

    // works only once
    assert!(link.finish_email_change("new@localhost").await.unwrap());
    assert_eq!(email(&user).await, ("new@localhost".to_string(), true));
    assert!(MagicLink::find(&link.id).await.unwrap().used);
    assert!(!link.finish_email_change("newer@localhost").await.unwrap());
    assert_eq!(email(&user).await, ("new@localhost".to_string(), true));

    // the same for a new password
    let mut user = User::find(user.id).await.unwrap();
    user.password = Some("hash".to_string());
    let password = async |user: &User| {
        User::invalidate_cache(&user.id, &user.email).await.unwrap();
        User::find(user.id.clone()).await.unwrap().password
    };
    let link = create_link(&user, MagicLinkUsage::PasswordReset(None)).await;
    MagicLink::delete_all_for_user(&user.id).await.unwrap();
    assert!(!link.finish_password_reset(&user).await.unwrap());
    assert_eq!(password(&user).await, None);

    let link = create_link(&user, MagicLinkUsage::PasswordReset(None)).await;
    assert!(link.finish_password_reset(&user).await.unwrap());
    assert_eq!(password(&user).await.as_deref(), Some("hash"));
    user.password = Some("other".to_string());
    assert!(!link.finish_password_reset(&user).await.unwrap());
    assert_eq!(password(&user).await.as_deref(), Some("hash"));

    let _ = DB::hql().shutdown().await;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
