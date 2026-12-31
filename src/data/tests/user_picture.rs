//! Deletes users together with their picture. Starts its own Hiqlite node in a temporary directory,
//! no running backend is needed. Its own file, because the database can only be started once.

use hiqlite::macros::params;
use rauthy_common::{DB_TYPE, DbType};
use rauthy_data::database::DB;
use rauthy_data::entity::pictures::UserPicture;
use rauthy_data::entity::users::User;
use rauthy_data::rauthy_config::RauthyConfig;
use rauthy_error::ErrorResponseType;
use std::error::Error;
use std::path::Path;
use tokio::sync::mpsc;

async fn start_db(dir: &Path) -> Result<(), Box<dyn Error>> {
    let path = dir.to_str().unwrap();
    // other ports than the backend for the integration tests, which may run at the same time
    let config = format!(
        r#"
[dev]
# prepared keys, it would take more than a minute to generate them
dev_mode = true

[cluster]
node_id = 1
nodes = ["1 localhost:18100 localhost:18200"]
data_dir = "{path}/data"
secret_raft = "SuperSecureSecret1337"
secret_api = "SuperSecureSecret1337"

# Never used, this test always runs on Hiqlite. Only the config needs them with `HIQLITE=false`.
[database]
pg_host = "localhost"
pg_user = "unused"
pg_password = "unused"

[email]
rauthy_admin_email = "admin@localhost"

[encryption]
keys = ["bVCyTsGaggVy5yqQ/UzluN29DZW41M3hTSkx6Y3NtZmRuQkR2TnJxUTYzcjQ="]
key_active = "bVCyTsGaggVy5yqQ"

[server]
pub_url = "localhost:18081"

[user_pictures]
storage_type = "file"
path = "{path}/pictures"

[webauthn]
rp_id = "localhost"
rp_origin = "http://localhost:18081"
"#
    );
    let path_config = dir.join("config.toml");
    std::fs::create_dir_all(dir.join("pictures"))?;
    std::fs::write(&path_config, config)?;

    let (config, node_config) = RauthyConfig::build(
        path_config.to_str().unwrap().to_string(),
        String::default(),
        mpsc::channel(1).0,
        flume::unbounded().0,
        flume::unbounded().0,
    )
    .await?;
    config.init_static();
    let _ = DB_TYPE.set(DbType::Hiqlite);

    DB::init(node_config).await.unwrap();
    DB::migrate().await.unwrap();
    Ok(())
}

async fn count(sql: &'static str, id: &str) -> usize {
    DB::hql().query_raw(sql, params!(id)).await.unwrap().len()
}

async fn users(id: &str) -> usize {
    count("SELECT id FROM users WHERE id = $1", id).await
}

async fn pictures(id: &str) -> usize {
    count("SELECT id FROM pictures WHERE id = $1", id).await
}

async fn insert_user(name: &str, picture_id: &str) -> User {
    User::insert(User {
        email: format!("{name}@localhost"),
        given_name: name.to_string(),
        picture_id: Some(picture_id.to_string()),
        ..Default::default()
    })
    .await
    .unwrap()
}

async fn insert_picture(id: &str) {
    DB::hql()
        .execute(
            "INSERT INTO pictures (id, content_type, storage) VALUES ($1, 'image/webp', 'file')",
            params!(id),
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_delete_user_with_picture() -> Result<(), Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!("rauthy-user-picture-{}", std::process::id()));
    start_db(&dir).await?;

    // The usual case: nothing is left.
    let file = dir.join("pictures/existing.webp");
    std::fs::write(&file, "x")?;
    insert_picture("existing").await;
    let user = insert_user("existing", "existing").await;
    user.delete().await.unwrap();
    assert_eq!(users(&user.id).await, 0);
    assert_eq!(pictures("existing").await, 0);
    assert!(!file.exists());

    // The entry of the picture is missing: the user can be deleted anyway ...
    let user = insert_user("missing", "missing").await;
    user.delete().await.unwrap();
    assert_eq!(users(&user.id).await, 0);

    // ... and so can only the picture.
    let user = insert_user("only", "only").await;
    UserPicture::remove("only".to_string(), user.id.clone())
        .await
        .unwrap();
    assert_eq!(User::find(user.id).await.unwrap().picture_id, None);

    // The picture of somebody else is still refused.
    insert_picture("other").await;
    let user = insert_user("own", "own").await;
    let err = UserPicture::remove("other".to_string(), user.id.clone())
        .await
        .unwrap_err();
    assert_eq!(err.error, ErrorResponseType::BadRequest);
    assert_eq!(pictures("other").await, 1);

    // Any other error does not tell if the picture exists, so nothing is changed.
    DB::hql()
        .execute("ALTER TABLE pictures RENAME TO pictures_x", params!())
        .await?;
    let err = user.delete().await.unwrap_err();
    assert_ne!(err.error, ErrorResponseType::NotFound);
    assert_eq!(users(&user.id).await, 1);
    assert_eq!(
        User::find(user.id).await.unwrap().picture_id.as_deref(),
        Some("own")
    );

    let _ = DB::hql().shutdown().await;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
