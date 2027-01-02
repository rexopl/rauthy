use crate::database::{Cache, DB};
use crate::entity::issued_tokens::IssuedToken;
use crate::language::Language;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;
use hiqlite::macros::params;
use rauthy_api_types::users::DeviceResponse;
use rauthy_common::constants::DEVICE_KEY_LENGTH;
use rauthy_common::is_hiqlite;
use rauthy_common::regex::RE_CLIENT_NAME;
use rauthy_common::utils::get_rand;
use rauthy_error::ErrorResponse;
use serde::{Deserialize, Serialize};
use std::ops::{Add, Sub};
use std::str::FromStr;

use crate::rauthy_config::RauthyConfig;
use rauthy_derive::FromPgRow;
use tracing::info;

#[derive(Debug, Deserialize, FromPgRow)]
pub struct DeviceEntity {
    pub id: String,
    pub client_id: String,
    pub user_id: Option<String>,
    pub created: i64,
    pub access_exp: i64,
    pub refresh_exp: Option<i64>,
    pub peer_ip: String,
    pub name: String,
}

/// The `id` of the refresh token a device has used for a token rotation
#[derive(Debug, Clone, Copy)]
pub enum UsedRefreshToken<'a> {
    Device(&'a str),
    /// An older one, which was saved without its device.
    Unlinked(&'a str),
}

impl DeviceEntity {
    /// The first name of a new device, until the user changes it: the name of its client and the day
    /// it was connected. It always matches `RE_CLIENT_NAME`, so it can be edited as it is.
    pub fn default_name(
        client_name: Option<&str>,
        created: DateTime<Utc>,
        lang: &Language,
        user_tz: Option<&str>,
    ) -> String {
        let tz_fallback = &RauthyConfig::get().vars.email.tz_fmt.tz_fallback;
        let tz = user_tz
            .and_then(|tz| Tz::from_str(tz).ok())
            .or_else(|| Tz::from_str(tz_fallback).ok())
            .unwrap_or(Tz::UTC);
        Self::default_name_at(client_name, created.with_timezone(&tz).date_naive(), lang)
    }

    fn default_name_at(client_name: Option<&str>, date: NaiveDate, lang: &Language) -> String {
        let (device, day) = (i18n_device(lang), i18n_day_month(date, lang));

        // leaves enough space for the day, the maximum is 128
        let client_name = client_name
            .map(|name| name.trim().chars().take(100).collect::<String>())
            .filter(|name| RE_CLIENT_NAME.is_match(name));
        format!("{} ({day})", client_name.as_deref().unwrap_or(device))
    }

    pub async fn insert(self) -> Result<(), ErrorResponse> {
        let sql = r#"
INSERT INTO devices
(id, client_id, user_id, created, access_exp, refresh_exp, peer_ip, name)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#;

        if is_hiqlite() {
            DB::hql()
                .execute(
                    sql,
                    params!(
                        self.id,
                        self.client_id,
                        self.user_id,
                        self.created,
                        self.access_exp,
                        self.refresh_exp,
                        self.peer_ip,
                        self.name
                    ),
                )
                .await?;
        } else {
            DB::pg_execute(
                sql,
                &[
                    &self.id,
                    &self.client_id,
                    &self.user_id,
                    &self.created,
                    &self.access_exp,
                    &self.refresh_exp,
                    &self.peer_ip,
                    &self.name,
                ],
            )
            .await?;
        }

        Ok(())
    }

    pub async fn find(id: &str) -> Result<Self, ErrorResponse> {
        let sql = "SELECT * FROM devices WHERE id = $1";
        let slf = if is_hiqlite() {
            DB::hql().query_as_one(sql, params!(id)).await?
        } else {
            DB::pg_query_one(sql, &[&id]).await?
        };
        Ok(slf)
    }

    pub async fn find_for_user(user_id: &str) -> Result<Vec<Self>, ErrorResponse> {
        let sql = "SELECT * FROM devices WHERE user_id = $1";
        let res = if is_hiqlite() {
            DB::hql().query_as(sql, params!(user_id)).await?
        } else {
            DB::pg_query(sql, &[&user_id], 0).await?
        };
        Ok(res)
    }

    /// Finds the device an older refresh token without a `device_id` was originally issued to.
    ///
    /// The `auth_time` never changes during a refresh and for a device, it is the moment it was
    /// linked. Returns `None` if there is not exactly one match.
    pub async fn find_by_auth_time(
        user_id: &str,
        client_id: &str,
        auth_time: i64,
    ) -> Result<Option<Self>, ErrorResponse> {
        let sql = r#"
SELECT * FROM devices
WHERE user_id = $1 AND client_id = $2 AND created >= $3 AND created <= $4"#;
        // The device is always created first, and the tokens are issued right afterwards.
        let created_min = auth_time - 2;

        let mut devices: Vec<Self> = if is_hiqlite() {
            DB::hql()
                .query_as(sql, params!(user_id, client_id, created_min, auth_time))
                .await?
        } else {
            DB::pg_query(sql, &[&user_id, &client_id, &created_min, &auth_time], 0).await?
        };

        if devices.len() == 1 {
            Ok(devices.pop())
        } else {
            Ok(None)
        }
    }

    /// Deletes all devices where access and refresh token expirations are in the past
    pub async fn delete_expired() -> Result<(), ErrorResponse> {
        let exp = Utc::now()
            .sub(chrono::Duration::try_hours(1).unwrap())
            .timestamp();

        let sql = r#"
DELETE FROM devices
WHERE access_exp < $1 AND (refresh_exp < $1 OR refresh_exp is null)"#;

        let rows_affected = if is_hiqlite() {
            DB::hql().execute(sql, params!(exp)).await?
        } else {
            DB::pg_execute(sql, &[&exp]).await?
        };
        info!("Cleaned up {} expires devices", rows_affected);

        Ok(())
    }

    pub async fn invalidate(id: &str) -> Result<(), ErrorResponse> {
        let sql = "DELETE FROM devices WHERE id = $1";
        if is_hiqlite() {
            DB::hql().execute(sql, params!(id)).await?;
        } else {
            DB::pg_execute(sql, &[&id]).await?;
        }

        // we don't need to manually clean up refresh_tokens because of FK cascades
        Ok(())
    }

    /// Deletes all refresh tokens of this device and revokes its already issued access tokens.
    pub async fn delete_refresh_tokens(device_id: &str) -> Result<(), ErrorResponse> {
        let sql_tokens = "DELETE FROM refresh_tokens_devices WHERE device_id = $1";
        // The issued access tokens get revoked below, so the access ends now as well.
        let sql_upd = r#"
UPDATE devices
SET refresh_exp = null, access_exp = CASE WHEN access_exp > $1 THEN $1 ELSE access_exp END
WHERE id = $2"#;
        let now = Utc::now().timestamp();

        if is_hiqlite() {
            let mut txn = Vec::with_capacity(2);
            txn.push((sql_upd, params!(now, device_id)));
            txn.push((sql_tokens, params!(device_id)));

            for res in DB::hql().txn(txn).await? {
                res?;
            }
        } else {
            let mut cl = DB::pg().await?;
            let txn = cl.transaction().await?;

            // The update locks the device first, so a parallel refresh is either deleted right here
            // or fails in `Self::finish_rotation()`.
            DB::pg_txn_append(&txn, sql_upd, &[&now, &device_id]).await?;
            DB::pg_txn_append(&txn, sql_tokens, &[&device_id]).await?;
            txn.commit().await?;
        }

        // Must come last. A refresh running in parallel cannot issue anything new afterwards.
        IssuedToken::revoke_for_device(device_id).await?;

        Ok(())
    }

    /// Completes a token rotation: consumes the used refresh token and updates the expirations, both
    /// or nothing. The new tokens must be saved already, but only be handed out for `true`.
    ///
    /// Returns `false` if the used token is gone, because of another refresh or a revocation, or if
    /// the device does not exist anymore or its renewal has been revoked in the meantime.
    pub async fn finish_rotation(
        device_id: &str,
        used: UsedRefreshToken<'_>,
        access_exp: i64,
        refresh_exp: i64,
    ) -> Result<bool, ErrorResponse> {
        let (sql_upd, sql_del, used_id) = match used {
            UsedRefreshToken::Device(id) => (
                r#"
UPDATE devices
SET access_exp = $1, refresh_exp = $2
WHERE id = $3 AND refresh_exp IS NOT NULL
AND EXISTS (SELECT 1 FROM refresh_tokens_devices WHERE id = $4)"#,
                "DELETE FROM refresh_tokens_devices WHERE id = $1",
                id,
            ),
            UsedRefreshToken::Unlinked(id) => (
                r#"
UPDATE devices
SET access_exp = $1, refresh_exp = $2
WHERE id = $3 AND refresh_exp IS NOT NULL
AND EXISTS (SELECT 1 FROM refresh_tokens WHERE id = $4)"#,
                "DELETE FROM refresh_tokens WHERE id = $1",
                id,
            ),
        };

        if is_hiqlite() {
            // Writes never run in parallel here, so the token is still there after the update.
            let txn = vec![
                (
                    sql_upd,
                    params!(access_exp, refresh_exp, device_id, used_id),
                ),
                (sql_del, params!(used_id)),
            ];
            let mut completed = true;
            for res in DB::hql().txn(txn).await? {
                completed &= res? > 0;
            }
            Ok(completed)
        } else {
            let mut cl = DB::pg().await?;
            let txn = cl.transaction().await?;

            // The update locks the device first, in the same order as a revocation.
            let updated = DB::pg_txn_append(
                &txn,
                sql_upd,
                &[&access_exp, &refresh_exp, &device_id, &used_id],
            )
            .await?;
            let deleted = DB::pg_txn_append(&txn, sql_del, &[&used_id]).await?;

            if updated > 0 && deleted == 0 {
                // A parallel refresh was faster while this one waited for the lock. The
                // expirations belong to its tokens.
                txn.rollback().await?;
                return Ok(false);
            }
            // Without an update, the device was revoked and the token must go as well.
            txn.commit().await?;
            Ok(updated > 0)
        }
    }

    pub async fn update_name(
        device_id: &str,
        user_id: &str,
        name: &str,
    ) -> Result<(), ErrorResponse> {
        let sql = "UPDATE devices SET name = $1 WHERE id = $2 AND user_id = $3";
        if is_hiqlite() {
            DB::hql()
                .execute(sql, params!(name, device_id, user_id))
                .await?;
        } else {
            DB::pg_execute(sql, &[&name, &device_id, &user_id]).await?;
        }

        Ok(())
    }
}

fn i18n_device(lang: &Language) -> &'static str {
    match lang {
        Language::De => "Gerät",
        Language::En => "Device",
        Language::Es => "Dispositivo",
        Language::Fr => "Appareil",
        Language::Ja => "デバイス",
        Language::Ko => "기기",
        Language::Nb => "Enhet",
        Language::Nl => "Apparaat",
        Language::Pl => "Urządzenie",
        Language::Pt => "Dispositivo",
        Language::Ru => "Устройство",
        Language::Uk => "Пристрій",
        Language::ZhHans => "设备",
    }
}

/// The day and the month in words, in the form used inside a date.
fn i18n_day_month(date: NaiveDate, lang: &Language) -> String {
    let (day, month) = (date.day(), date.month());
    let months = match lang {
        Language::De => [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        Language::En => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        Language::Es => [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        Language::Fr => [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
        Language::Ja | Language::ZhHans => return format!("{month}月{day}日"),
        Language::Ko => return format!("{month}월 {day}일"),
        Language::Nb => [
            "januar",
            "februar",
            "mars",
            "april",
            "mai",
            "juni",
            "juli",
            "august",
            "september",
            "oktober",
            "november",
            "desember",
        ],
        Language::Nl => [
            "januari",
            "februari",
            "maart",
            "april",
            "mei",
            "juni",
            "juli",
            "augustus",
            "september",
            "oktober",
            "november",
            "december",
        ],
        Language::Pl => [
            "stycznia",
            "lutego",
            "marca",
            "kwietnia",
            "maja",
            "czerwca",
            "lipca",
            "sierpnia",
            "września",
            "października",
            "listopada",
            "grudnia",
        ],
        Language::Pt => [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        Language::Ru => [
            "января",
            "февраля",
            "марта",
            "апреля",
            "мая",
            "июня",
            "июля",
            "августа",
            "сентября",
            "октября",
            "ноября",
            "декабря",
        ],
        Language::Uk => [
            "січня",
            "лютого",
            "березня",
            "квітня",
            "травня",
            "червня",
            "липня",
            "серпня",
            "вересня",
            "жовтня",
            "листопада",
            "грудня",
        ],
    };
    let month = months[month as usize - 1];

    match lang {
        Language::De | Language::Nb => format!("{day}. {month}"),
        Language::Es | Language::Pt => format!("{day} de {month}"),
        _ => format!("{day} {month}"),
    }
}

impl From<DeviceEntity> for DeviceResponse {
    fn from(value: DeviceEntity) -> Self {
        Self {
            id: value.id,
            client_id: value.client_id,
            user_id: value.user_id,
            created: value.created,
            access_exp: value.access_exp,
            refresh_exp: value.refresh_exp,
            peer_ip: value.peer_ip,
            name: value.name,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceAuthCode {
    pub client_id: String,
    pub device_code: String,
    /// Will be Some(user_id) once a user has been validated the auth request
    pub verified_by: Option<String>,
    /// When `verified_by` has been set
    pub verified_at: Option<DateTime<Utc>>,
    /// We need the additional `exp` here because a verification from a
    /// user will reset the lifetime, which means without the additional
    /// check here, it could be possible that a code lives longer than
    /// allowed.
    pub exp: DateTime<Utc>,
    pub last_poll: DateTime<Utc>,
    pub scopes: Option<String>,
    pub nonce: Option<String>,
    // TODO we should probably save it hashed, even though it is only very short-lived
    //  saved additionally here to have fewer cache requests during client polling
    // TODO 2 we should not store the secret at all, and instead favor the additional cache lookups.
    //  The reason is simply client secret rotation. We should only save the information if the
    //  linked client is confidential. If so, we lookup its secret and on mismatch, even try the
    //  fallback secret which is saved after a rotation. Only this way we can make graceful secret
    //  rotation possible even with lots of devices.
    pub client_secret: Option<String>,
    // The warning counter will increase if a client does not stick to
    // the given interval and gets 'slow_down' from us. If this happens
    // too many times, the IP will be blacklisted.1
    pub warnings: u8,
}

impl DeviceAuthCode {
    /// DeviceAuthCode's live inside the cache only
    pub async fn new(
        scopes: Option<String>,
        client_id: String,
        client_secret: Option<String>,
        nonce: Option<String>,
    ) -> Result<Self, ErrorResponse> {
        let now = Utc::now();
        let ttl = RauthyConfig::get().vars.device_grant.code_lifetime;
        let exp = now.add(ttl);
        let slf = Self {
            client_id,
            device_code: get_rand(DEVICE_KEY_LENGTH as usize),
            verified_by: None,
            verified_at: None,
            exp,
            last_poll: now,
            scopes,
            nonce,
            client_secret,
            warnings: 0,
        };

        DB::hql()
            .put(
                Cache::DeviceCode,
                slf.user_code().to_string(),
                &slf,
                Some(ttl.as_secs() as i64),
            )
            .await?;

        Ok(slf)
    }

    pub async fn find_by_device_code(device_code: &str) -> Result<Option<Self>, ErrorResponse> {
        let len = RauthyConfig::get().vars.device_grant.user_code_length as usize;
        match device_code.get(..len) {
            Some(key) => Self::find_pending(key.to_string()).await,
            None => Ok(None),
        }
    }

    pub async fn find(user_code: String) -> Result<Option<Self>, ErrorResponse> {
        let slf: Option<Self> = DB::hql().get_remove(Cache::DeviceCode, user_code).await?;
        Self::validate_expiry(slf).await
    }

    pub async fn find_pending(user_code: String) -> Result<Option<Self>, ErrorResponse> {
        let slf: Option<Self> = DB::hql().get(Cache::DeviceCode, user_code).await?;
        Self::validate_expiry(slf).await
    }

    async fn validate_expiry(slf: Option<Self>) -> Result<Option<Self>, ErrorResponse> {
        match slf {
            Some(slf) => {
                if slf.exp < Utc::now() {
                    slf.delete().await?;
                    Ok(None)
                } else {
                    Ok(Some(slf))
                }
            }
            None => Ok(None),
        }
    }

    #[inline]
    fn cache_idx_revoked(user_id: &str) -> String {
        format!("revoked_{user_id}")
    }

    /// A code this user has approved up to now, but which has not been exchanged for tokens yet,
    /// becomes worthless.
    ///
    /// Must be called after all sessions have been deleted, so nothing new can be approved with
    /// them, and before the already existing device tokens get deleted.
    pub async fn revoke_approvals(user_id: &str) -> Result<(), ErrorResponse> {
        // No code that has been approved already can live longer than that.
        let ttl = RauthyConfig::get().vars.device_grant.code_lifetime;
        DB::hql()
            .put(
                Cache::DeviceCode,
                Self::cache_idx_revoked(user_id),
                &Utc::now(),
                Some(ttl.as_secs() as i64 + 60),
            )
            .await?;
        Ok(())
    }

    /// Returns `true` if the user has revoked its approvals after this one.
    ///
    /// Must be checked after the new tokens have been saved and before they are handed out. A
    /// revocation running in parallel is then either seen here, or it deletes these tokens itself.
    pub async fn is_approval_revoked(
        user_id: &str,
        verified_at: Option<DateTime<Utc>>,
    ) -> Result<bool, ErrorResponse> {
        let revoked: Option<DateTime<Utc>> = DB::hql()
            .get(Cache::DeviceCode, Self::cache_idx_revoked(user_id))
            .await?;
        Ok(revoked.is_some_and(|ts| verified_at.is_none_or(|verified_at| verified_at <= ts)))
    }

    pub async fn delete(&self) -> Result<(), ErrorResponse> {
        DB::hql()
            .delete(Cache::DeviceCode, self.user_code().to_string())
            .await?;
        Ok(())
    }

    pub async fn save(&self) -> Result<(), ErrorResponse> {
        let ttl = RauthyConfig::get()
            .vars
            .device_grant
            .code_lifetime
            .as_secs() as i64;
        DB::hql()
            .put(
                Cache::DeviceCode,
                self.user_code().to_string(),
                self,
                Some(ttl),
            )
            .await?;
        Ok(())
    }
}

impl DeviceAuthCode {
    /// Validates the given `user_code`
    #[inline]
    pub fn user_code(&self) -> &str {
        let len = RauthyConfig::get().vars.device_grant.user_code_length as usize;
        &self.device_code[..len]
    }

    pub fn verification_uri(&self) -> String {
        format!("{}/auth/v1/device", RauthyConfig::get().pub_url_with_scheme)
    }

    pub fn verification_uri_complete(&self) -> String {
        format!(
            "{}/auth/v1/device?code={}",
            RauthyConfig::get().pub_url_with_scheme,
            self.user_code()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use strum::IntoEnumIterator;

    #[test]
    fn test_default_name() {
        let date = NaiveDate::from_ymd_opt(2027, 1, 2).unwrap();
        for (client, lang, name) in [
            (
                Some("Czat SantuOS"),
                Language::Pl,
                "Czat SantuOS (2 stycznia)",
            ),
            (
                Some("Czat SantuOS"),
                Language::En,
                "Czat SantuOS (2 January)",
            ),
            (None, Language::Pl, "Urządzenie (2 stycznia)"),
            (Some(""), Language::En, "Device (2 January)"),
            (Some("a <b>"), Language::De, "Gerät (2. Januar)"),
            (Some("App"), Language::Ja, "App (1月2日)"),
        ] {
            assert_eq!(DeviceEntity::default_name_at(client, date, &lang), name);
        }

        // the user must be able to save it again, after changing just a part of it
        let long = "ż".repeat(128);
        for lang in Language::iter() {
            for month in 1..=12 {
                let date = NaiveDate::from_ymd_opt(2027, month, 28).unwrap();
                for client in [None, Some(long.as_str())] {
                    let name = DeviceEntity::default_name_at(client, date, &lang);
                    assert!(RE_CLIENT_NAME.is_match(&name), "{name}");
                }
            }
        }
    }
}
