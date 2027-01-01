use crate::token_set::{
    AuthCodeFlow, AuthTime, DeviceCodeFlow, DpopFingerprint, SessionId, TokenScopes, TokenSet,
};
use actix_web::HttpRequest;
use actix_web::http::header::{HeaderName, HeaderValue};
use chrono::Utc;
use rauthy_api_types::oidc::GrantType;
use rauthy_common::constants::REFRESH_TOKEN_VALIDATION_LEN;
use rauthy_data::entity::clients::Client;
use rauthy_data::entity::devices::{DeviceEntity, UsedRefreshToken};
use rauthy_data::entity::dpop_proof::DPoPProof;
use rauthy_data::entity::refresh_tokens::RefreshToken;
use rauthy_data::entity::refresh_tokens_devices::RefreshTokenDevice;
use rauthy_data::entity::users::User;
use rauthy_data::events::event::Event;
use rauthy_data::rauthy_config::RauthyConfig;
use rauthy_error::{ErrorResponse, ErrorResponseType};
use rauthy_jwt::claims::{JwtRefreshClaims, JwtTokenType};
use rauthy_jwt::token::JwtToken;
use std::ops::Add;
use tracing::debug;

/// Validates request parameters for the authorization and refresh endpoints
pub async fn validate_auth_code_req_params(
    req: &HttpRequest,
    client_id: &str,
    redirect_uri: &str,
    code_challenge: &Option<String>,
    code_challenge_method: &Option<String>,
) -> Result<(Client, Option<(HeaderName, HeaderValue)>), ErrorResponse> {
    let client = Client::find_maybe_ephemeral(String::from(client_id))
        .await
        .map_err(|mut err| {
            if err.error == ErrorResponseType::NotFound {
                err.message = format!("Client '{client_id}' does not exist").into();
            }
            err
        })?;

    client.validate_enabled()?;
    client.validate_redirect_uri(redirect_uri)?;
    client.validate_flow(GrantType::AuthorizationCode)?;
    let header = client.get_validated_origin_header(req)?;

    if client.challenge.is_some() {
        if code_challenge.is_none() {
            return Err(ErrorResponse::new(
                ErrorResponseType::BadRequest,
                "'code_challenge' is missing",
            ));
        } else {
            // 'plain' is the default method to be assumed by the OAuth specification when it is not
            // further specified.
            let method = if let Some(m) = code_challenge_method {
                m.to_owned()
            } else {
                String::from("plain")
            };
            client.validate_challenge_method(&method)?;
        }
    }

    Ok((client, header))
}

/// The refresh token from the request
enum UsedToken {
    Device(RefreshTokenDevice),
    Default(RefreshToken),
}

impl UsedToken {
    async fn delete(&self) -> Result<(), ErrorResponse> {
        match self {
            Self::Device(rt) => rt.delete().await,
            Self::Default(rt) => rt.delete().await,
        }
    }
}

fn device_token_not_found() -> ErrorResponse {
    ErrorResponse::new(
        ErrorResponseType::NotFound,
        "Device Refresh Token not found",
    )
}

pub async fn validate_and_refresh_token(
    client: Client,
    refresh_token: &str,
    req: &HttpRequest,
) -> Result<(TokenSet, Option<String>), ErrorResponse> {
    let clock_skew_secs = RauthyConfig::get().vars.lifetimes.refresh_token_grace_time;
    let mut buf = Vec::with_capacity(256);
    JwtToken::validate_claims_into(
        refresh_token,
        Some(JwtTokenType::Refresh),
        clock_skew_secs,
        &mut buf,
        false,
    )
    .await?;
    let claims: JwtRefreshClaims = serde_json::from_slice(&buf)?;

    // An underflow is impossible because the token is already validated at this point.
    // However, doing this additional check is a bit safer.
    // TODO use `std::hint::unlikely` as soon as it's part of stable rust
    if refresh_token.len() < REFRESH_TOKEN_VALIDATION_LEN {
        return Err(ErrorResponse::new(
            ErrorResponseType::BadRequest,
            "Invalid refresh token",
        ));
    }
    let (_, validation_str) =
        refresh_token.split_at(refresh_token.len() - REFRESH_TOKEN_VALIDATION_LEN);

    if client.id != claims.common.azp {
        // If this is a non-matching client.id, this is most probably a malicious request.
        // -> invalidate the refresh token immediately
        if claims.common.did.is_some()
            && let Ok(Some(rt)) = RefreshTokenDevice::find_opt(validation_str).await
        {
            DeviceEntity::delete_refresh_tokens(&rt.device_id).await?;
        } else if let Ok(Some(rt)) = RefreshToken::find_opt(validation_str).await {
            rt.delete().await?;
        };

        return Err(ErrorResponse::new(
            ErrorResponseType::Forbidden,
            "Mismatch in client.id",
        ));
    }

    let header_origin = client.get_validated_origin_header(req)?;

    // validate DPoP proof
    let (dpop_fingerprint, dpop_nonce) = if let Some(cnf) = claims.common.cnf {
        // if the refresh token contains the 'cnf' header, we must validate the DPoP as well
        if let Some(proof) = DPoPProof::opt_validated_from(req, &header_origin).await? {
            let fingerprint = proof.jwk_fingerprint()?;
            if fingerprint != cnf.jkt {
                return Err(ErrorResponse::new(
                    ErrorResponseType::Forbidden,
                    "The refresh token is bound to a missing DPoP proof",
                ));
            }
            debug!("DPoP-Bound refresh token accepted");
            (Some(DpopFingerprint(fingerprint)), proof.claims.nonce)
        } else {
            return Err(ErrorResponse::new(
                ErrorResponseType::Forbidden,
                "The refresh token is bound to a missing DPoP proof",
            ));
        }
    } else {
        (None, None)
    };

    let user = User::find(claims.uid.to_string()).await?;
    user.check_enabled()?;
    user.check_expired()?;
    client.validate_user_groups(&user)?;

    let now_plus_skew = Utc::now().add(clock_skew_secs).timestamp();
    // The used token must stay until the new ones exist, so that the client can try again after a
    // database failure. It is consumed at the very end, and only who did that gets the new ones.
    let (used, rt_scope, session_id, did) = if let Some(device_id) = &claims.common.did {
        let mut rt = RefreshTokenDevice::find_opt(validation_str)
            .await?
            .ok_or_else(device_token_not_found)?;

        if rt.exp < now_plus_skew {
            rt.delete().await?;
            return Err(ErrorResponse::new(
                ErrorResponseType::Forbidden,
                "Device Refresh Token has expired",
            ));
        }
        if &rt.device_id != device_id {
            rt.delete().await?;
            return Err(ErrorResponse::new(
                ErrorResponseType::Forbidden,
                "'device_id' does not match",
            ));
        }
        if rt.user_id != user.id {
            rt.delete().await?;
            return Err(ErrorResponse::new(
                ErrorResponseType::Forbidden,
                "'user_id' does not match",
            ));
        }

        let scope = rt.scope.take();
        let did = rt.device_id.clone();
        (UsedToken::Device(rt), scope, None, Some(did))
    } else {
        let mut rt = RefreshToken::find_opt(validation_str)
            .await?
            .ok_or_else(|| {
                ErrorResponse::new(ErrorResponseType::NotFound, "Refresh Token not found")
            })?;

        if rt.exp < now_plus_skew {
            rt.delete().await?;
            return Err(ErrorResponse::new(
                ErrorResponseType::Forbidden,
                "Refresh Token has expired",
            ));
        }
        if rt.user_id != user.id {
            rt.delete().await?;
            return Err(ErrorResponse::new(
                ErrorResponseType::Forbidden,
                "'user_id' does not match",
            ));
        }

        // Refreshed device tokens did not contain the `device_id` in the past.
        // Link them to their device again, if it can be found.
        let did = if rt.session_id.is_none()
            && let Some(auth_time) = claims.auth_time
        {
            DeviceEntity::find_by_auth_time(&user.id, &client.id, auth_time)
                .await?
                .map(|device| device.id)
        } else {
            None
        };

        let session_id = rt.session_id.clone().map(SessionId);
        let scope = rt.scope.take();
        (UsedToken::Default(rt), scope, session_id, did)
    };

    // at this point, everything has been validated -> we can issue a new TokenSet safely
    debug!("Refresh Token - all good!");

    // A token refresh is NOT a fresh user authentication, so `last_login` must not be bumped
    // here - otherwise `auth_time` (derived from `last_login`) would advance on every refresh.
    // The `auth_time` is carried on the refresh token claims instead (see below).

    let auth_time = if let Some(ts) = claims.auth_time {
        AuthTime::given(ts)
    } else {
        // This is not 100% correct but will make the migration from older to new refresh
        // tokens smooth. In a future release, the `auth_time` can be set to 'required' in the
        // claims. Optional for now to still accept older tokens.
        // As soon as no old refresh tokens exist anymore, this branch will never be used anyway.
        AuthTime::now()
    };

    let result = TokenSet::from_user(
        &user,
        &client,
        auth_time,
        dpop_fingerprint,
        None,
        rt_scope.map(TokenScopes::new),
        session_id,
        // carry the granted resource forward so the refreshed access token keeps its
        // audience binding; a refresh can never widen it
        claims.resource.map(String::from),
        AuthCodeFlow::No,
        did.clone().map_or(DeviceCodeFlow::No, DeviceCodeFlow::Yes),
    )
    .await;
    let ts = match result {
        Ok(ts) => ts,
        Err(err) => {
            // The replacement was never handed out.
            if !err.is_database_failure() {
                used.delete().await?;
            }
            return Err(err);
        }
    };

    let replacement = ts.refresh_token.as_deref().ok_or_else(|| {
        ErrorResponse::new(ErrorResponseType::Internal, "Missing rotated refresh token")
    })?;
    let replacement_id = replacement
        .len()
        .checked_sub(REFRESH_TOKEN_VALIDATION_LEN)
        .and_then(|start| replacement.get(start..))
        .ok_or_else(|| {
            ErrorResponse::new(ErrorResponseType::Internal, "Invalid rotated refresh token")
        })?;

    if let Some(device_id) = did {
        let access_exp = Utc::now().timestamp() + ts.expires_in as i64;
        let lifetime = RauthyConfig::get().vars.device_grant.refresh_token_lifetime;
        let refresh_exp = access_exp + lifetime.as_secs() as i64;

        let used = match &used {
            UsedToken::Device(rt) => UsedRefreshToken::Device(&rt.id),
            UsedToken::Default(rt) => UsedRefreshToken::Unlinked(&rt.id),
        };
        if !DeviceEntity::finish_rotation(&device_id, used, access_exp, refresh_exp).await? {
            // Either the device was revoked before or during this refresh, or another refresh has
            // consumed the same token. Only the tokens from here must go.
            RefreshTokenDevice::discard_replacement(replacement_id).await?;
            return Err(device_token_not_found());
        }
    } else if let UsedToken::Default(rt) = used {
        // Keep the source until its replacement exists, so logout fences publication.
        rt.finish_rotation(replacement_id).await?;
    }

    if RauthyConfig::get().vars.events.generate_token_issued {
        Event::token_issued("refresh", &client.id, Some(&user.email))
            .send()
            .await?;
    }

    Ok((ts, dpop_nonce))
}
