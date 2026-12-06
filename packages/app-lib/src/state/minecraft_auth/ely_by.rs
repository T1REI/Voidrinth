use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::Credentials;
use crate::{ErrorKind, State};

const AUTH_SERVER: &str = "https://authserver.ely.by";
const INJECTOR_VERSION: &str = "1.2.8";
const INJECTOR_URL: &str =
    "https://authlib-injector.yushi.moe/artifact/56/authlib-injector-1.2.8.jar";
const INJECTOR_SHA256: [u8; 32] = [
    0x9c, 0x7f, 0x43, 0x43, 0xe6, 0xc8, 0x20, 0x34, 0x95, 0x8f, 0xfb, 0x48,
    0xc1, 0x4a, 0x2c, 0xb0, 0xc8, 0x59, 0x28, 0xbe, 0x72, 0x83, 0x10, 0x3c,
    0xe1, 0x7d, 0xa0, 0x0c, 0x6d, 0x5a, 0x7b, 0x10,
];
static SESSION_UPDATE: tokio::sync::Mutex<()> =
    tokio::sync::Mutex::const_new(());
static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("HTTPS client")
});

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SignInOutcome {
    SignedIn,
    TwoFactorRequired,
    InvalidCredentials,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    access_token: String,
    client_token: String,
    selected_profile: Profile,
}

#[derive(Deserialize)]
struct Profile {
    id: Uuid,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthError {
    error_message: String,
}

impl Session {
    fn expires(&self) -> i64 {
        self.access_token
            .split('.')
            .nth(1)
            .and_then(|payload| URL_SAFE_NO_PAD.decode(payload).ok())
            .and_then(|payload| serde_json::from_slice::<Value>(&payload).ok())
            .and_then(|payload| payload.get("exp")?.as_i64())
            .unwrap_or_default()
    }
}

pub async fn sign_in(
    username: &str,
    password: &str,
    otp: Option<&str>,
) -> crate::Result<SignInOutcome> {
    let state = State::get().await?;
    let _guard = SESSION_UPDATE.lock().await;
    let client_token = Uuid::new_v4().simple().to_string();
    let password_with_otp = otp.map(|code| format!("{password}:{code}"));
    let response = CLIENT
        .post(format!("{AUTH_SERVER}/auth/authenticate"))
        .json(&json!({
            "username": username.trim(),
            "password": password_with_otp.as_deref().unwrap_or(password),
            "clientToken": client_token,
        }))
        .send()
        .await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        let error = response.json::<AuthError>().await?;
        return Ok(
            if error.error_message == "Account protected with two factor auth."
            {
                SignInOutcome::TwoFactorRequired
            } else {
                SignInOutcome::InvalidCredentials
            },
        );
    }
    let session: Session = response.error_for_status()?.json().await?;
    if session.client_token != client_token {
        return Err(ErrorKind::InputError(
            "Ely.by returned an invalid session.".into(),
        )
        .into());
    }
    let uuid = session.selected_profile.id.to_string();
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let saved = sqlx::query(
        "INSERT INTO minecraft_users (uuid, active, username, access_token, refresh_token, expires, offline, ely_by)
         VALUES (?1, FALSE, ?2, ?3, ?4, ?5, FALSE, TRUE)
         ON CONFLICT(uuid) DO UPDATE SET username = ?2, access_token = ?3, refresh_token = ?4, expires = ?5
         WHERE minecraft_users.ely_by = TRUE",
    )
    .bind(uuid)
    .bind(&session.selected_profile.name)
    .bind(&session.access_token)
    .bind(&session.client_token)
    .bind(session.expires())
    .execute(&mut *tx)
    .await?;
    if saved.rows_affected() == 0 {
        return Err(ErrorKind::InputError(
            "This UUID belongs to another Minecraft account.".into(),
        )
        .into());
    }
    Credentials::activate(session.selected_profile.id, &mut *tx).await?;
    tx.commit().await?;
    if let Err(error) =
        crate::onboarding_checklist::mark_logged_into_minecraft().await
    {
        tracing::warn!("Failed to update Minecraft onboarding: {error}");
    }
    Ok(SignInOutcome::SignedIn)
}

async fn refresh(
    credentials: &mut Credentials,
    exec: impl sqlx::Executor<'_, Database = sqlx::Sqlite> + Copy,
) -> crate::Result<()> {
    let current = Credentials::get_active(exec)
        .await?
        .filter(|account| {
            account.ely_by
                && account.offline_profile.id == credentials.offline_profile.id
        })
        .ok_or_else(|| {
            ErrorKind::InputError("The selected Ely.by account changed.".into())
        })?;
    *credentials = current;
    if credentials.expires > Utc::now() + chrono::Duration::minutes(5) {
        return Ok(());
    }
    let response = CLIENT
        .post(format!("{AUTH_SERVER}/auth/refresh"))
        .json(&json!({
            "accessToken": credentials.access_token,
            "clientToken": credentials.refresh_token,
        }))
        .send()
        .await;
    let response = match response {
        Err(error) if error.is_connect() || error.is_timeout() => return Ok(()),
        other => other?,
    };
    if matches!(response.status().as_u16(), 400 | 401 | 403) {
        return Err(ErrorKind::InputError(
            "Your Ely.by session expired. Sign in to Ely.by again.".into(),
        )
        .into());
    }
    let session: Session = response.error_for_status()?.json().await?;
    if session.selected_profile.id != credentials.offline_profile.id
        || session.client_token != credentials.refresh_token
    {
        return Err(ErrorKind::InputError(
            "Ely.by returned an invalid session.".into(),
        )
        .into());
    }
    let expires = session.expires();
    let updated = sqlx::query(
        "UPDATE minecraft_users SET username = ?1, access_token = ?2, expires = ?3
         WHERE uuid = ?4 AND ely_by = TRUE AND refresh_token = ?5",
    )
    .bind(&session.selected_profile.name)
    .bind(&session.access_token)
    .bind(expires)
    .bind(session.selected_profile.id.to_string())
    .bind(&credentials.refresh_token)
    .execute(exec)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(ErrorKind::InputError(
            "The Ely.by account changed during sign-in.".into(),
        )
        .into());
    }
    credentials.offline_profile.name = session.selected_profile.name;
    credentials.access_token = session.access_token;
    credentials.expires =
        chrono::DateTime::from_timestamp(expires, 0).unwrap_or_default();
    Ok(())
}

pub(super) async fn refresh_selected(
    credentials: &mut Credentials,
    exec: impl sqlx::Executor<'_, Database = sqlx::Sqlite> + Copy,
) -> crate::Result<()> {
    let _guard = SESSION_UPDATE.lock().await;
    refresh(credentials, exec).await
}

pub(crate) async fn injector_argument(
    libraries: &Path,
    state: &State,
) -> crate::Result<String> {
    let path = libraries
        .join("authlib-injector")
        .join(format!("authlib-injector-{INJECTOR_VERSION}.jar"));
    let valid = tokio::fs::read(&path)
        .await
        .is_ok_and(|bytes| Sha256::digest(bytes).as_slice() == INJECTOR_SHA256);
    if !valid {
        let mut response = crate::util::fetch::REQWEST_CLIENT
            .get(INJECTOR_URL)
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
                return Err(ErrorKind::InputError(
                    "Invalid authlib-injector download size.".into(),
                )
                .into());
            }
            bytes.extend_from_slice(&chunk);
        }
        if Sha256::digest(&bytes).as_slice() != INJECTOR_SHA256 {
            return Err(ErrorKind::InputError(
                "Authlib-injector failed checksum verification.".into(),
            )
            .into());
        }
        crate::util::fetch::write_atomic(&path, &bytes, &state.io_semaphore)
            .await?;
    }
    Ok(format!("-javaagent:{}=ely.by", path.display()))
}
