use crate::ErrorKind;
use crate::state::DirectoryInfo;
use sha2::{Digest, Sha384};
use sqlx::migrate::Migrator;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions,
};
use sqlx::{Pool, Sqlite};
use std::path::Path;
use std::time::Duration;

static APP_MIGRATIONS: Migrator = sqlx::migrate!();

/// Upstream left the line endings of these four scripts to Git's local settings.
const LEGACY_NATIVE_EOL_MIGRATIONS: &[i64] = &[
    20240711194701,
    20240813205023,
    20240930001852,
    20241222013857,
];

pub(crate) async fn connect(
    app_identifier: &str,
) -> crate::Result<Pool<Sqlite>> {
    let settings_dir = DirectoryInfo::initial_settings_dir_path(app_identifier)
        .ok_or(ErrorKind::FSError(
            "could not find valid config dir".to_string(),
        ))?;

    crate::util::io::create_dir_all(&settings_dir).await?;

    let db_path = settings_dir.join("app.db");

    connect_app_db(&db_path).await
}

async fn connect_app_db(db_path: &Path) -> crate::Result<Pool<Sqlite>> {
    if let Err(err) =
        super::db_backup::maybe_backup_existing_app_db(db_path).await
    {
        tracing::warn!(
            "Continuing without a pre-migration app database backup: {err}"
        );
    }
    open_migrated_app_db(db_path, false).await
}

pub(crate) async fn open_migrated_app_db(
    db_path: &Path,
    keep_imported_theme: bool,
) -> crate::Result<Pool<Sqlite>> {
    let pool = open_app_db_pool(db_path).await?;
    normalize_legacy_migration_checksums(&pool).await?;

    if let Err(err) = stale_data_cleanup(&pool).await {
        tracing::warn!(
            "Failed to clean up stale data from state database before migrations: {err}"
        );
    }

    APP_MIGRATIONS.run(&pool).await?;
    apply_void_theme_default(&pool, keep_imported_theme).await?;
    record_current_app_version(&pool).await?;

    if let Err(err) = stale_data_cleanup(&pool).await {
        tracing::warn!(
            "Failed to clean up stale data from state database: {err}"
        );
    }

    Ok(pool)
}

async fn normalize_legacy_migration_checksums(
    pool: &Pool<Sqlite>,
) -> crate::Result<()> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let has_migrations: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if has_migrations {
        for migration in APP_MIGRATIONS.iter().filter(|migration| {
            LEGACY_NATIVE_EOL_MIGRATIONS.contains(&migration.version)
        }) {
            let lf = migration.sql.as_str().replace("\r\n", "\n");
            for sql in [lf.replace('\n', "\r\n"), lf] {
                let equivalent = Sha384::digest(sql.as_bytes());
                if equivalent.as_slice() == migration.checksum.as_ref() {
                    continue;
                }
                sqlx::query(
                    "UPDATE _sqlx_migrations SET checksum = ? WHERE version = ? AND success AND checksum = ?",
                )
                .bind(migration.checksum.as_ref())
                .bind(migration.version)
                .bind(equivalent.as_slice())
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn apply_void_theme_default(
    pool: &Pool<Sqlite>,
    keep_imported_theme: bool,
) -> crate::Result<()> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let applied = sqlx::query(
        "INSERT INTO app_metadata (key, value)
         VALUES ('void_theme_default', 'applied')
         ON CONFLICT(key) DO NOTHING",
    )
    .execute(&mut *tx)
    .await?;

    if applied.rows_affected() > 0 && !keep_imported_theme {
        sqlx::query(
            "UPDATE settings SET theme = 'void' WHERE id = 0 AND theme = 'dark'",
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn open_app_db_pool(db_path: &Path) -> crate::Result<Pool<Sqlite>> {
    let conn_options = SqliteConnectOptions::new()
        .filename(db_path)
        .busy_timeout(Duration::from_secs(30))
        .journal_mode(SqliteJournalMode::Wal)
        .optimize_on_close(true, None)
        .create_if_missing(true);

    Ok(SqlitePoolOptions::new()
        .max_connections(10)
        .min_connections(1)
        .idle_timeout(Duration::from_secs(120))
        .connect_with(conn_options)
        .await?)
}

async fn record_current_app_version(pool: &Pool<Sqlite>) -> crate::Result<()> {
    let previous_version = sqlx::query_scalar!(
        "SELECT value FROM app_metadata WHERE key = 'app_version'"
    )
    .fetch_optional(pool)
    .await?;
    let already_used_sync_update = previous_version
        .as_deref()
        .and_then(|version| {
            let mut parts = version.split('.');
            Some((
                parts.next()?.parse::<u64>().ok()?,
                parts.next()?.parse::<u64>().ok()?,
            ))
        })
        .is_some_and(|version| version >= (0, 20));

    if env!("CARGO_PKG_VERSION").starts_with("0.20.")
        && already_used_sync_update
    {
        let mut settings = super::Settings::get(pool).await?;
        if settings.pending_update_toast_for_version.is_some() {
            settings.pending_update_toast_for_version = None;
            settings.update(pool).await?;
        }
    }

    sqlx::query!(
        "
		INSERT INTO app_metadata (key, value, updated_at)
		VALUES ('app_version', ?, unixepoch())
		ON CONFLICT(key) DO UPDATE SET
			value = excluded.value,
			updated_at = excluded.updated_at
		",
        env!("CARGO_PKG_VERSION"),
    )
    .execute(pool)
    .await?;

    Ok(())
}

/// Cleans up data from the database that is no longer referenced, but must be
/// kept around for a little while to allow users to recover from accidental
/// deletions.
async fn stale_data_cleanup(pool: &Pool<Sqlite>) -> crate::Result<()> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    let has_skin_tables = sqlx::query!(
		"SELECT COUNT(*) AS \"count!: i64\" FROM sqlite_master WHERE type = 'table' AND name IN ('custom_minecraft_skins', 'minecraft_users')",
	)
	.fetch_one(&mut *tx)
	.await?
	.count == 2;

    if has_skin_tables {
        sqlx::query!(
			"DELETE FROM custom_minecraft_skins WHERE minecraft_user_uuid NOT IN (SELECT uuid FROM minecraft_users)"
		)
		.execute(&mut *tx)
		.await?;
    }

    tx.commit().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::migrate::MigrateError;

    #[tokio::test]
    async fn accepts_the_same_historical_sql_with_windows_line_endings()
    -> crate::Result<()> {
        let dir = tempfile::tempdir()?;
        let scripts = dir.path().join("legacy-migrations");
        std::fs::create_dir(&scripts)?;
        for migration in APP_MIGRATIONS.iter().filter(|migration| {
            LEGACY_NATIVE_EOL_MIGRATIONS.contains(&migration.version)
        }) {
            let sql = migration.sql.as_str().replace("\r\n", "\n");
            std::fs::write(
                scripts.join(format!("{}_legacy.sql", migration.version)),
                sql.replace('\n', "\r\n"),
            )?;
        }
        let old_migrator = Migrator::new(scripts.as_path()).await?;
        let path = dir.path().join("app.db");
        let pool = open_app_db_pool(&path).await?;
        old_migrator.run(&pool).await?;
        assert!(matches!(
            APP_MIGRATIONS.run(&pool).await,
            Err(MigrateError::VersionMismatch(20240711194701))
        ));
        pool.close().await;

        let pool = open_migrated_app_db(&path, true).await?;
        APP_MIGRATIONS.run(&pool).await?;
        pool.close().await;
        Ok(())
    }

    #[tokio::test]
    async fn rejects_a_checksum_for_different_sql() -> crate::Result<()> {
        let dir = tempfile::tempdir()?;
        let pool = open_app_db_pool(&dir.path().join("app.db")).await?;
        APP_MIGRATIONS.run(&pool).await?;
        sqlx::query("UPDATE _sqlx_migrations SET checksum = zeroblob(48) WHERE version = 20240711194701")
            .execute(&pool)
            .await?;

        normalize_legacy_migration_checksums(&pool).await?;
        assert!(matches!(
            APP_MIGRATIONS.run(&pool).await,
            Err(MigrateError::VersionMismatch(20240711194701))
        ));
        pool.close().await;
        Ok(())
    }
}
