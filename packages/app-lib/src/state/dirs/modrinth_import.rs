//! Copy a Modrinth profile and select the completed copy on the next launch.
use super::{DirectoryInfo, move_app_directory};
use crate::state::{Settings, State, content_store, db, legacy_converter};
use anyhow::{Context, ensure};
use fs4::tokio::AsyncFileExt;
use serde::Serialize;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use tokio::{fs, sync::Mutex};
use uuid::Uuid;

const PROFILE_DIR: &str = "imported-modrinth";
const ACTIVE_PROFILE_FILE: &str = "active-modrinth-profile";
static IMPORT: Mutex<()> = Mutex::const_new(());
static LAUNCH_PROFILE: OnceLock<Option<PathBuf>> = OnceLock::new();

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthSource {
    pub settings_path: PathBuf,
    pub data_path: PathBuf,
    pub legacy: bool,
}

pub fn select_startup_profile(app_identifier: &str) {
    LAUNCH_PROFILE.get_or_init(|| {
        DirectoryInfo::base_settings_dir(app_identifier)
            .and_then(|base| read_active_profile(&base))
    });
}

pub(super) fn active_profile() -> Option<PathBuf> {
    LAUNCH_PROFILE.get().cloned().flatten()
}

fn read_active_profile(base: &Path) -> Option<PathBuf> {
    let id = std::fs::read_to_string(base.join(ACTIVE_PROFILE_FILE)).ok()?;
    let profile = base
        .join(PROFILE_DIR)
        .join(Uuid::parse_str(id.trim()).ok()?.to_string());
    if profile.join("app.db").is_file() {
        Some(profile)
    } else {
        tracing::warn!(
            "The selected Modrinth copy is missing; using the original Voidrinth profile"
        );
        None
    }
}

pub async fn detect() -> Option<ModrinthSource> {
    for root in [dirs::data_dir(), dirs::config_dir()].into_iter().flatten() {
        for name in ["ModrinthApp", "com.modrinth.theseus"] {
            if let Ok(source) = inspect(root.join(name)).await {
                return Some(source);
            }
        }
    }
    None
}

pub async fn inspect(path: PathBuf) -> crate::Result<ModrinthSource> {
    let settings_path = crate::util::io::canonicalize(&path)?;
    ensure!(settings_path.is_dir(), "Choose a Modrinth settings folder.");
    let database = settings_path.join("app.db");
    let legacy = !database.is_file();
    let custom = if legacy {
        let settings: serde_json::Value = serde_json::from_slice(
            &fs::read(settings_path.join("settings.json"))
                .await
                .context("No Modrinth app.db or legacy settings.json in this folder.")?,
        )?;
        ensure!(
            settings.get("java_globals").is_some()
                && settings.get("memory").is_some(),
            "This is not a legacy Modrinth settings folder."
        );
        settings["loaded_config_dir"].as_str().map(PathBuf::from)
    } else {
        let pool = read_database(&database).await?;
        let (custom, previous): (Option<String>, Option<String>) =
            sqlx::query_as(
                "SELECT custom_dir, prev_custom_dir FROM settings WHERE id = 0",
            )
            .fetch_one(&pool)
            .await
            .context(
                "The selected database has no Modrinth launcher settings.",
            )?;
        pool.close().await;
        ensure!(
            previous.is_none() || previous == custom,
            "Finish the pending directory move in Modrinth before importing."
        );
        custom.map(PathBuf::from)
    };
    let data_path = match custom {
        Some(path) => {
            ensure!(
                path.is_absolute(),
                "Modrinth's data folder must be an absolute path."
            );
            let actual = crate::util::io::canonicalize(&path)
                .context("Modrinth's custom data folder is not available.")?;
            ensure!(
                actual.is_dir(),
                "Modrinth's custom data path is not a folder."
            );
            actual
        }
        None => settings_path.clone(),
    };
    Ok(ModrinthSource {
        settings_path,
        data_path,
        legacy,
    })
}

async fn read_database(path: &Path) -> crate::Result<sqlx::SqlitePool> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .busy_timeout(Duration::from_secs(5));
    Ok(SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?)
}

async fn lock_source(path: &Path) -> crate::Result<Option<fs::File>> {
    let file = match fs::File::options()
        .read(true)
        .write(true)
        .open(path.join("store.lock"))
        .await
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };
    match file.try_lock() {
        Ok(()) => {}
        Err(fs4::TryLockError::WouldBlock) => {
            anyhow::bail!(
                "Close Modrinth and its running games before importing."
            );
        }
        Err(fs4::TryLockError::Error(error)) => return Err(error.into()),
    }
    Ok(Some(file))
}

pub async fn import(path: PathBuf) -> crate::Result<()> {
    let _import = IMPORT
        .try_lock()
        .context("A Modrinth import is already in progress.")?;
    ensure_idle().await?;
    let state = State::get().await?;
    let base =
        DirectoryInfo::base_settings_dir(&state.directories.app_identifier)
            .context("Could not resolve the Voidrinth settings folder.")?;
    let base = crate::util::io::canonicalize(&base)?;
    let source = inspect(path).await?;
    ensure!(
        source.data_path == source.settings_path
            || !source.settings_path.starts_with(&source.data_path),
        "Modrinth's data must be the settings folder, a child folder, or a separate folder."
    );
    let current_data =
        crate::util::io::canonicalize(&state.directories.config_dir)?;
    for root in [&source.settings_path, &source.data_path] {
        ensure!(
            !overlaps(root, &base)
                && !overlaps(root, &current_data)
                && root.parent().is_some(),
            "Choose a separate Modrinth folder outside Voidrinth's profiles."
        );
    }

    let _settings_lock = lock_source(&source.settings_path).await?;
    let _data_lock = if source.data_path != source.settings_path {
        lock_source(&source.data_path).await?
    } else {
        None
    };
    let checked = inspect(source.settings_path.clone()).await?;
    ensure!(
        checked.data_path == source.data_path
            && checked.legacy == source.legacy,
        "Modrinth's data location changed. Select the source again."
    );
    let imports = base.join(PROFILE_DIR);
    fs::create_dir_all(&imports).await?;
    ensure!(
        crate::util::io::canonicalize(&imports)? == imports,
        "Import folder must not be a directory link."
    );
    let id = Uuid::new_v4();
    let staging = imports.join(id.to_string());
    fs::create_dir(&staging).await?;
    let result = copy_profile(&source, &staging).await;
    let result = match result {
        Ok(()) => activate(&base, id).await,
        Err(error) => Err(error),
    };
    if result.is_err() {
        if let Err(error) = fs::remove_dir_all(&staging).await {
            tracing::warn!(
                "Could not remove an incomplete Modrinth copy: {error}"
            );
        }
    }
    result
}

fn overlaps(first: &Path, second: &Path) -> bool {
    first.starts_with(second) || second.starts_with(first)
}

async fn ensure_idle() -> crate::Result<()> {
    ensure!(
        crate::process::get_all().await?.is_empty(),
        "Close running Minecraft instances before importing."
    );
    ensure!(
        crate::install::list_jobs(false)
            .await?
            .into_iter()
            .all(|job| job.status.is_finished()),
        "Wait for Voidrinth's downloads and installs to finish before importing."
    );
    Ok(())
}

async fn activate(base: &Path, id: Uuid) -> crate::Result<()> {
    ensure_idle().await?;
    write_active_profile(base, id)
}

fn write_active_profile(base: &Path, id: Uuid) -> crate::Result<()> {
    let mut marker = tempfile::NamedTempFile::new_in(base)?;
    writeln!(marker, "{id}")?;
    marker.as_file().sync_all()?;
    marker
        .persist(base.join(ACTIVE_PROFILE_FILE))
        .map_err(|error| error.error)?;
    Ok(())
}

async fn copy_profile(
    source: &ModrinthSource,
    destination: &Path,
) -> crate::Result<()> {
    let nested_data = source.data_path.strip_prefix(&source.settings_path).ok();
    let data = match nested_data {
        Some(path) if path.as_os_str().is_empty() => destination.to_owned(),
        Some(path) => destination.join(path),
        None => {
            let mut names = fs::read_dir(&source.settings_path).await?;
            let mut used = HashSet::new();
            while let Some(entry) = names.next_entry().await? {
                used.insert(
                    entry.file_name().to_string_lossy().to_ascii_lowercase(),
                );
            }
            let name = std::iter::once("data".to_owned())
                .chain((2..).map(|suffix| format!("data-{suffix}")))
                .find(|name| !used.contains(name))
                .context(
                    "Could not reserve a folder for Modrinth game data.",
                )?;
            destination.join(name)
        }
    };
    let db_path = destination.join("app.db");
    if !source.legacy {
        let database =
            read_database(&source.settings_path.join("app.db")).await?;
        let snapshot = dunce::simplified(&db_path)
            .to_str()
            .context("Invalid profile path.")?;
        sqlx::query("VACUUM INTO ?")
            .bind(snapshot)
            .execute(&database)
            .await?;
        database.close().await;
    }

    let mut mappings =
        vec![(source.settings_path.clone(), destination.to_owned())];
    if nested_data.is_none() {
        mappings.insert(0, (source.data_path.clone(), data.clone()));
    }
    let skipped: HashSet<_> = [&source.settings_path, &source.data_path]
        .into_iter()
        .flat_map(|root| {
            [
                "app.db",
                "app.db-wal",
                "app.db-shm",
                "app.db-journal",
                "store.lock",
                "EBWebView",
                "WebView2",
            ]
            .map(|name| root.join(name))
        })
        .collect();
    let pool = db::open_migrated_app_db(&db_path, true)
        .await
        .context("Could not upgrade the Modrinth database copy")?;
    let result = async {
        move_app_directory::copy_import_roots(&mappings, &skipped, destination)
            .await?;
        if source.legacy {
            let path = destination.join("settings.json");
            let mut legacy: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).await?)?;
            legacy["loaded_config_dir"] =
                serde_json::to_value(dunce::simplified(&data))?;
            fs::write(&path, serde_json::to_vec_pretty(&legacy)?).await?;
            legacy_converter::migrate_legacy_data(
                &pool,
                destination.to_owned(),
            )
            .await?;
            ensure!(
                Settings::get(&pool).await?.migrated,
                "This legacy settings file is incompatible."
            );
        }
        let mut settings = Settings::get(&pool).await?;
        settings.custom_dir =
            Some(dunce::simplified(&data).to_string_lossy().into_owned());
        settings.prev_custom_dir.clone_from(&settings.custom_dir);
        settings.update(&pool).await?;
        move_app_directory::rewrite_database_paths(&pool, &mappings, None)
            .await?;
        for key in [
            "store_directory_move",
            "store_directory_move_copied",
            "store_directory_move_protected",
        ] {
            content_store::set_setting(&pool, key, "").await?;
        }
        crate::Result::Ok(())
    }
    .await;
    pool.close().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn copies_database_and_custom_runtime_files_from_a_separate_folder()
    -> crate::Result<()> {
        let fixture = tempfile::tempdir()?;
        let root = crate::util::io::canonicalize(fixture.path())?;
        let source = root.join("ModrinthApp");
        let data = root.join("game-data");
        let destination = root.join("Voidrinth-copy");
        let world = Path::new("profiles/Test/saves/TestWorld/level.dat");
        fs::create_dir_all(source.join("WebView2")).await?;
        fs::create_dir_all(data.join(world.parent().unwrap())).await?;
        fs::create_dir(&destination).await?;
        fs::write(source.join("data"), b"another settings file").await?;
        fs::write(source.join("WebView2/Cookies"), b"excluded session data")
            .await?;
        fs::write(data.join(world), b"saved world").await?;

        let source_db =
            db::open_migrated_app_db(&source.join("app.db"), true).await?;
        let path = data.to_str().unwrap();
        sqlx::query("UPDATE settings SET custom_dir = ?, prev_custom_dir = ?, theme = 'dark', telemetry = FALSE WHERE id = 0")
            .bind(path)
            .bind(path)
            .execute(&source_db)
            .await?;
        sqlx::query("INSERT INTO instance_groups (id, name) VALUES ('group', 'Test group')")
            .execute(&source_db)
            .await?;

        let found = inspect(source.clone()).await?;
        assert_eq!(found.data_path, data);
        copy_profile(&found, &destination).await?;

        let copied_db = read_database(&destination.join("app.db")).await?;
        let group: String = sqlx::query_scalar(
            "SELECT name FROM instance_groups WHERE id = 'group'",
        )
        .fetch_one(&copied_db)
        .await?;
        let settings = Settings::get(&copied_db).await?;
        let copied_data = PathBuf::from(settings.custom_dir.unwrap());
        assert!(copied_data.starts_with(&destination));
        assert_eq!(
            settings.prev_custom_dir.map(PathBuf::from),
            Some(copied_data.clone())
        );
        assert!(matches!(settings.theme, crate::state::Theme::Dark));
        assert!(!settings.telemetry);
        assert_eq!(group, "Test group");
        assert_eq!(fs::read(copied_data.join(world)).await?, b"saved world");
        assert_eq!(
            fs::read(destination.join("data")).await?,
            b"another settings file"
        );
        assert!(!destination.join("WebView2").exists());
        assert_eq!(fs::read(data.join(world)).await?, b"saved world");
        assert_eq!(
            Settings::get(&source_db).await?.custom_dir.as_deref(),
            Some(path)
        );
        copied_db.close().await;
        source_db.close().await;
        Ok(())
    }

    #[test]
    fn marker_only_activates_a_completed_local_profile() -> crate::Result<()> {
        let fixture = tempfile::tempdir()?;
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let profile = fixture.path().join(PROFILE_DIR).join(second.to_string());
        write_active_profile(fixture.path(), first)?;
        assert!(read_active_profile(fixture.path()).is_none());
        std::fs::create_dir_all(&profile)?;
        std::fs::write(profile.join("app.db"), [])?;
        write_active_profile(fixture.path(), second)?;
        assert_eq!(read_active_profile(fixture.path()), Some(profile));
        std::fs::write(
            fixture.path().join(ACTIVE_PROFILE_FILE),
            "../elsewhere",
        )?;
        assert!(read_active_profile(fixture.path()).is_none());
        Ok(())
    }
}
