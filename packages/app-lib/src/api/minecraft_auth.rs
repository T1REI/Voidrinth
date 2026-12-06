//! Authentication flow interface

use reqwest::StatusCode;

use crate::State;
use crate::analytics::{self, AppEventType, MicrosoftSignInFailureReason};
pub use crate::state::ely_by::{
    SignInOutcome as ElySignInOutcome, sign_in as sign_in_ely,
};
use crate::state::{
    Credentials, MinecraftAuthenticationError, MinecraftLoginFlow,
};
use crate::util::fetch::INSECURE_REQWEST_CLIENT;

#[tracing::instrument]
pub async fn check_reachable() -> crate::Result<()> {
    let resp = INSECURE_REQWEST_CLIENT
        .get("https://sessionserver.mojang.com/session/minecraft/hasJoined")
        .send()
        .await?;
    if resp.status() == StatusCode::NO_CONTENT {
        return Ok(());
    }
    resp.error_for_status()?;
    Ok(())
}

#[tracing::instrument]
pub async fn begin_login() -> crate::Result<MinecraftLoginFlow> {
    let state = State::get().await?;

    crate::state::login_begin(&state.pool).await
}

#[tracing::instrument]
pub async fn finish_login(
    code: &str,
    flow: MinecraftLoginFlow,
) -> crate::Result<Credentials> {
    let state = State::get().await?;

    let credentials =
        crate::state::login_finish(code, flow, &state.pool).await?;

    if let Err(error) =
        crate::onboarding_checklist::mark_logged_into_minecraft().await
    {
        tracing::warn!(
            "Failed to mark Minecraft login in onboarding checklist: {error}"
        );
    }

    Ok(credentials)
}

#[tracing::instrument]
pub async fn get_default_user() -> crate::Result<Option<uuid::Uuid>> {
    let state = State::get().await?;
    let user = Credentials::get_active(&state.pool).await?;
    Ok(user.map(|user| user.offline_profile.id))
}

#[tracing::instrument]
pub async fn set_default_user(user: uuid::Uuid) -> crate::Result<()> {
    let state = State::get().await?;
    Credentials::activate(user, &state.pool).await
}

pub async fn create_offline_user(
    name: &str,
) -> crate::Result<Option<uuid::Uuid>> {
    let state = State::get().await?;
    let user = Credentials::create_offline(name, &state.pool).await?;
    if user.is_some()
        && let Err(error) =
            crate::onboarding_checklist::mark_logged_into_minecraft().await
    {
        tracing::warn!("Failed to update Minecraft onboarding: {error}");
    }
    Ok(user)
}

/// Remove a user account from the database
#[tracing::instrument]
pub async fn remove_user(uuid: uuid::Uuid) -> crate::Result<()> {
    let state = State::get().await?;

    let mut transaction = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let users = Credentials::get_all(&mut *transaction).await?;
    let Some((uuid, user)) = users.remove(&uuid) else {
        return Ok(());
    };

    Credentials::remove(uuid, &mut *transaction).await?;
    if user.active {
        let next = users
            .iter()
            .min_by_key(|entry| (entry.offline, *entry.key()))
            .map(|entry| *entry.key());
        if let Some(next) = next {
            Credentials::activate(next, &mut *transaction).await?;
        }
    }
    transaction.commit().await?;

    if user.is_microsoft() {
        let remaining =
            users.iter().filter(|entry| entry.is_microsoft()).count();
        analytics::add_event(
            "Generic",
            AppEventType::MicrosoftSignOut {
                num_accounts_left: u32::try_from(remaining).unwrap_or(u32::MAX),
                was_active_account: user.active,
            },
        );
    }

    Ok(())
}

/// Get a copy of the list of all user credentials
#[tracing::instrument]
pub async fn users() -> crate::Result<Vec<Credentials>> {
    let state = State::get().await?;
    let users = Credentials::get_all(&state.pool).await?;
    Ok(users.into_iter().map(|x| x.1).collect())
}

/// Classifies why signing in to a Microsoft account failed with `error`.
#[must_use]
pub fn sign_in_failure_reason(
    error: &crate::Error,
) -> MicrosoftSignInFailureReason {
    if crate::error_kinds(error)
        .any(|kind| matches!(kind, crate::ErrorKind::NoMinecraftProfile))
    {
        return MicrosoftSignInFailureReason::NoMinecraftProfile;
    }

    match error
        .chain()
        .find_map(|cause| cause.downcast_ref::<MinecraftAuthenticationError>())
    {
        Some(error) => MicrosoftSignInFailureReason::Auth {
            code: error.error_code(),
            step: error.related_authentication_flow_step().map(Into::into),
        },
        None => MicrosoftSignInFailureReason::Other,
    }
}
