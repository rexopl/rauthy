use rauthy_common::{DB_TYPE, DbType};
use rauthy_data::database::DB;
use rauthy_data::rauthy_config::RauthyConfig;
use std::error::Error;
use std::path::Path;
use tokio::sync::mpsc;

/// Starts a Hiqlite node in the given directory. Can only be called once per test file.
pub async fn start_db(dir: &Path) -> Result<(), Box<dyn Error>> {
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
