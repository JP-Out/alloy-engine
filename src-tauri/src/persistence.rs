use std::{
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use alloy_core::{
    CommandError, ErrorCode, HomeView, HomeViewPreference, HomeViewUpdate, Theme, ThemePreference,
    ThemeUpdate,
};
use rusqlite::{Connection, TransactionBehavior, backup::Backup};

const SCHEMA_VERSION: u32 = 10;
const EQ_PRESETS_SCHEMA: &str = include_str!("../migrations/004_eq_presets.sql");
const MODEL_PREFERENCES_SCHEMA: &str = include_str!("../migrations/005_model_preferences.sql");
const BATTERY_EPISODES_SCHEMA: &str = include_str!("../migrations/006_battery_episodes.sql");
const EQ_SLOT_NAMES_SCHEMA: &str = include_str!("../migrations/007_eq_slot_names.sql");
const HIGHLIGHT_KEYS_SCHEMA: &str = include_str!("../migrations/008_highlight_keys.sql");
const DEVICE_APPEARANCE_SCHEMA: &str = include_str!("../migrations/009_device_appearance.sql");
const DEVICE_PICTURE_SCHEMA: &str = include_str!("../migrations/010_device_picture.sql");
const GLOBAL_SETTINGS_SCHEMA: &str = include_str!("../migrations/003_global_settings.sql");

mod equalizer;
mod settings;
const DATABASE_NAME: &str = "preferences.sqlite3";
/// Copies made before a migration, inside the channel's data directory.
const BACKUP_DIRECTORY: &str = "backups";
const INITIAL_SCHEMA: &str = include_str!("../migrations/001_initial.sql");
const HOME_VIEW_SCHEMA: &str = include_str!("../migrations/002_home_view.sql");

pub struct PreferenceStore(Connection);

impl PreferenceStore {
    pub fn open(data_dir: &Path) -> Result<Self, CommandError> {
        fs::create_dir_all(data_dir).map_err(|_| ErrorCode::StorageFailure)?;
        let mut connection =
            Connection::open(data_dir.join(DATABASE_NAME)).map_err(storage_error)?;
        connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(storage_error)?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(storage_error)?;
        migrate(&mut connection, INITIAL_SCHEMA, data_dir)?;
        Ok(Self(connection))
    }

    /// Cópia conferida das preferências, para voltar de uma atualização que
    /// não abrir (REF-089).
    #[cfg(target_os = "linux")]
    pub fn copy_to(&self, path: &Path) -> Result<(), CommandError> {
        let database = self.0.path().ok_or(ErrorCode::BackupFailure)?;
        match fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(ErrorCode::BackupFailure.into());
            }
            _ => {}
        }
        copy_database(Path::new(database), path, SCHEMA_VERSION)
            .map_err(|()| ErrorCode::BackupFailure.into())
    }

    pub fn get_theme(&self) -> Result<ThemePreference, CommandError> {
        read_theme(&self.0)
    }

    pub fn set_theme(&mut self, update: ThemeUpdate) -> Result<ThemePreference, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let current = read_theme(&transaction)?;
        if current.revision != update.expected_revision {
            return Err(ErrorCode::StaleRevision.into());
        }

        if current.theme == update.theme {
            return Ok(current);
        }

        let revision = current
            .revision
            .checked_add(1)
            .ok_or(ErrorCode::StorageFailure)?;
        let changed = transaction
            .execute(
                "UPDATE app_preferences SET theme = ?1, revision = ?2 WHERE singleton = 1",
                (theme_key(update.theme), revision),
            )
            .map_err(storage_error)?;
        if changed != 1 {
            return Err(ErrorCode::StorageFailure.into());
        }

        transaction.commit().map_err(storage_error)?;
        Ok(ThemePreference {
            theme: update.theme,
            revision,
        })
    }
    pub fn get_home_view(&self) -> Result<HomeViewPreference, CommandError> {
        read_home_view(&self.0)
    }

    pub fn set_home_view(
        &mut self,
        update: HomeViewUpdate,
    ) -> Result<HomeViewPreference, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let current = read_home_view(&transaction)?;
        if current.revision != update.expected_revision {
            return Err(ErrorCode::StaleRevision.into());
        }
        if current.view == update.view && current.revision != 0 {
            return Ok(current);
        }

        let revision = current
            .revision
            .checked_add(1)
            .ok_or(ErrorCode::StorageFailure)?;
        let view = match update.view {
            HomeView::Grid => "grid",
            HomeView::List => "list",
        };
        let changed = transaction
            .execute(
                "UPDATE window_session SET home_view = ?1, revision = ?2 WHERE singleton = 1",
                (view, revision),
            )
            .map_err(storage_error)?;
        if changed != 1 {
            return Err(ErrorCode::StorageFailure.into());
        }
        transaction.commit().map_err(storage_error)?;
        Ok(HomeViewPreference {
            view: update.view,
            revision,
        })
    }
}

fn read_home_view(connection: &Connection) -> Result<HomeViewPreference, CommandError> {
    let (key, revision): (String, u32) = connection
        .query_row(
            "SELECT home_view, revision FROM window_session WHERE singleton = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(storage_error)?;
    let view = match key.as_str() {
        "grid" => HomeView::Grid,
        "list" => HomeView::List,
        _ => return Err(ErrorCode::StorageFailure.into()),
    };
    Ok(HomeViewPreference { view, revision })
}

/// Migrates in order inside one transaction. A database from a newer version
/// is refused and left intact; an existing database is copied first, and the
/// migration is refused if the copy fails. A database at version 0 was never
/// written by the application (schema and version commit together), so it has
/// nothing to preserve.
fn migrate(
    connection: &mut Connection,
    initial_schema: &str,
    data_dir: &Path,
) -> Result<(), CommandError> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage_error)?;
    let version: u32 = transaction
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(storage_error)?;
    if version > SCHEMA_VERSION {
        return Err(ErrorCode::NewerDatabase.into());
    }
    if (1..SCHEMA_VERSION).contains(&version) {
        let database = transaction
            .path()
            .map(PathBuf::from)
            .ok_or(ErrorCode::BackupFailure)?;
        backup_before_migration(&database, data_dir, version, SystemTime::now())?;
    }
    if version == 0 {
        transaction
            .execute_batch(initial_schema)
            .map_err(storage_error)?;
    }
    if version < 2 {
        transaction
            .execute_batch(HOME_VIEW_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 3 {
        transaction
            .execute_batch(GLOBAL_SETTINGS_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 4 {
        transaction
            .execute_batch(EQ_PRESETS_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 5 {
        transaction
            .execute_batch(MODEL_PREFERENCES_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 6 {
        transaction
            .execute_batch(BATTERY_EPISODES_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 7 {
        transaction
            .execute_batch(EQ_SLOT_NAMES_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 8 {
        transaction
            .execute_batch(HIGHLIGHT_KEYS_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 9 {
        transaction
            .execute_batch(DEVICE_APPEARANCE_SCHEMA)
            .map_err(storage_error)?;
    }
    if version < 10 {
        transaction
            .execute_batch(DEVICE_PICTURE_SCHEMA)
            .map_err(storage_error)?;
        transaction
            .pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(storage_error)?;
    }
    transaction.commit().map_err(storage_error)
}

/// Copies the committed database, WAL content included, to
/// `backups/preferences-v<schema>-<UTC>.sqlite3`. Runs while the migration
/// holds the write lock without having written yet, so the copy is exactly the
/// state being migrated and no other writer changes it meanwhile. Never
/// replaces an existing file: a name already taken gets a numeric suffix. The
/// copy is checked and synced; on any failure only the file created here is
/// removed.
fn backup_before_migration(
    database: &Path,
    data_dir: &Path,
    version: u32,
    now: SystemTime,
) -> Result<PathBuf, CommandError> {
    let failure = |_| CommandError::from(ErrorCode::BackupFailure);
    let directory = data_dir.join(BACKUP_DIRECTORY);
    fs::create_dir_all(&directory).map_err(failure)?;
    // The entry of `backups/` must survive a crash before the migration runs.
    File::open(data_dir)
        .and_then(|parent| parent.sync_all())
        .map_err(failure)?;
    let stamp = utc_stamp(now);
    let mut created = None;
    for attempt in 1..=99 {
        let suffix = if attempt == 1 {
            String::new()
        } else {
            format!("-{attempt}")
        };
        let path = directory.join(format!("preferences-v{version}-{stamp}{suffix}.sqlite3"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => {
                created = Some((path, file));
                break;
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(failure(error)),
        }
    }
    let (path, file) = created.ok_or(ErrorCode::BackupFailure)?;
    let copied = copy_database(database, &path, version)
        .and_then(|()| file.sync_all().map_err(|_| ()))
        .and_then(|()| {
            File::open(&directory)
                .and_then(|dir| dir.sync_all())
                .map_err(|_| ())
        });
    if copied.is_err() {
        let _ = fs::remove_file(&path);
        return Err(ErrorCode::BackupFailure.into());
    }
    Ok(path)
}

/// SQLite refuses a backup read through the connection that holds the write
/// lock, so a second connection reads the committed pages, WAL included, in
/// one step. A busy source is retried a bounded number of times.
fn copy_database(database: &Path, path: &Path, version: u32) -> Result<(), ()> {
    use rusqlite::backup::StepResult;

    let source = Connection::open(database).map_err(|_| ())?;
    let mut target = Connection::open(path).map_err(|_| ())?;
    {
        let backup = Backup::new(&source, &mut target).map_err(|_| ())?;
        let mut attempts = 0;
        loop {
            match backup.step(-1).map_err(|_| ())? {
                StepResult::Done => break,
                _ if attempts < 20 => {
                    attempts += 1;
                    std::thread::sleep(Duration::from_millis(50));
                }
                _ => return Err(()),
            }
        }
    }
    source.close().map_err(|_| ())?;
    let check: String = target
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|_| ())?;
    let copied: u32 = target
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|_| ())?;
    target.close().map_err(|_| ())?;
    (check == "ok" && copied == version).then_some(()).ok_or(())
}

/// `YYYYMMDDTHHMMSSZ` in UTC, from the civil calendar of the Unix epoch.
fn utc_stamp(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's days-to-civil algorithm.
    let shifted = days as i64 + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

fn read_theme(connection: &Connection) -> Result<ThemePreference, CommandError> {
    let (key, revision): (String, u32) = connection
        .query_row(
            "SELECT theme, revision FROM app_preferences WHERE singleton = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(storage_error)?;

    let theme = match key.as_str() {
        "system" => Theme::System,
        "light" => Theme::Light,
        "dark" => Theme::Dark,
        _ => return Err(ErrorCode::StorageFailure.into()),
    };
    Ok(ThemePreference { theme, revision })
}

fn theme_key(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

fn storage_error(_: rusqlite::Error) -> CommandError {
    ErrorCode::StorageFailure.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_initial_schema_enforces_constraints_and_reopens_preference() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(
            store.get_theme().unwrap(),
            ThemePreference {
                theme: Theme::System,
                revision: 0
            }
        );
        assert_eq!(
            store
                .0
                .pragma_query_value(None, "foreign_keys", |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .0
                .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert!(
            store
                .0
                .execute("UPDATE app_preferences SET theme = 'invalid'", [])
                .is_err()
        );

        let saved = store
            .set_theme(ThemeUpdate {
                theme: Theme::Light,
                expected_revision: 0,
            })
            .unwrap();
        drop(store);
        assert_eq!(
            PreferenceStore::open(directory.path())
                .unwrap()
                .get_theme()
                .unwrap(),
            saved
        );
        assert_eq!(
            saved,
            ThemePreference {
                theme: Theme::Light,
                revision: 1
            }
        );
    }

    #[test]
    fn rejects_a_stale_writer_across_database_connections() {
        let directory = tempfile::tempdir().unwrap();
        let mut first = PreferenceStore::open(directory.path()).unwrap();
        let mut second = PreferenceStore::open(directory.path()).unwrap();
        let committed = first
            .set_theme(ThemeUpdate {
                theme: Theme::Light,
                expected_revision: 0,
            })
            .unwrap();

        assert_eq!(
            second.set_theme(ThemeUpdate {
                theme: Theme::Dark,
                expected_revision: 0
            }),
            Err(ErrorCode::StaleRevision.into())
        );
        assert_eq!(
            second.set_theme(ThemeUpdate {
                theme: Theme::Light,
                expected_revision: 1
            }),
            Ok(committed)
        );
    }

    #[test]
    fn upgrades_existing_theme_and_reopens_home_view_with_independent_revision() {
        let directory = tempfile::tempdir().unwrap();
        let connection = Connection::open(directory.path().join(DATABASE_NAME)).unwrap();
        connection.execute_batch(INITIAL_SCHEMA).unwrap();
        connection
            .execute_batch(
                "UPDATE app_preferences SET theme='light', revision=5; PRAGMA user_version=1;",
            )
            .unwrap();
        drop(connection);

        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let mut concurrent = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(
            store.get_home_view().unwrap(),
            HomeViewPreference {
                view: HomeView::Grid,
                revision: 0
            }
        );
        let saved = store
            .set_home_view(HomeViewUpdate {
                view: HomeView::List,
                expected_revision: 0,
            })
            .unwrap();
        assert_eq!(saved.revision, 1);
        assert_eq!(
            concurrent.set_home_view(HomeViewUpdate {
                view: HomeView::Grid,
                expected_revision: 0
            }),
            Err(ErrorCode::StaleRevision.into())
        );
        drop(store);

        let reopened = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(reopened.get_home_view().unwrap(), saved);
        assert_eq!(
            reopened.get_theme().unwrap(),
            ThemePreference {
                theme: Theme::Light,
                revision: 5
            }
        );
    }

    #[test]
    fn keeps_a_newer_database_intact() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(DATABASE_NAME);
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch("CREATE TABLE kept(value INTEGER); INSERT INTO kept VALUES (42); PRAGMA user_version=11;").unwrap();
        drop(connection);

        let before = fs::read(&path).unwrap();
        assert_eq!(
            PreferenceStore::open(directory.path()).err(),
            Some(ErrorCode::NewerDatabase.into())
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        // Refused before any copy: nothing is written beside it either.
        assert!(!directory.path().join(BACKUP_DIRECTORY).exists());
    }

    #[test]
    fn rolls_back_failed_initial_migration() {
        let mut connection = Connection::open_in_memory().unwrap();
        assert_eq!(
            migrate(
                &mut connection,
                "CREATE TABLE temporary_schema(x); INSERT INTO missing VALUES (1);",
                Path::new("/nonexistent"),
            ),
            Err(ErrorCode::StorageFailure.into()),
        );
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
                .unwrap(),
            0
        );
        assert!(!connection.table_exists(None, "temporary_schema").unwrap());
    }

    /// A profile left by the previous schema (3), as an earlier build wrote it.
    fn schema_three(directory: &Path, wal: bool) -> Connection {
        let connection = Connection::open(directory.join(DATABASE_NAME)).unwrap();
        if wal {
            connection
                .pragma_update(None, "journal_mode", "WAL")
                .unwrap();
            connection
                .pragma_update(None, "wal_autocheckpoint", 0)
                .unwrap();
        }
        for migration in [INITIAL_SCHEMA, HOME_VIEW_SCHEMA, GLOBAL_SETTINGS_SCHEMA] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .execute_batch(
                "UPDATE app_preferences SET theme = 'dark', revision = 17; PRAGMA user_version = 3;",
            )
            .unwrap();
        connection
    }

    fn backups(directory: &Path) -> Vec<PathBuf> {
        let mut found: Vec<_> = fs::read_dir(directory.join(BACKUP_DIRECTORY))
            .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
            .unwrap_or_default();
        found.sort();
        found
    }

    fn version_of(path: &Path) -> u32 {
        Connection::open(path)
            .unwrap()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    fn theme_of(path: &Path) -> (String, u32) {
        Connection::open(path)
            .unwrap()
            .query_row(
                "SELECT theme, revision FROM app_preferences WHERE singleton = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }

    #[test]
    fn the_backup_stamp_is_utc_and_sortable() {
        let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
        assert_eq!(utc_stamp(at(0)), "19700101T000000Z");
        assert_eq!(utc_stamp(at(1_709_251_199)), "20240229T235959Z");
        assert_eq!(utc_stamp(at(1_796_916_612)), "20261210T153012Z");
    }

    #[test]
    fn a_new_database_needs_no_backup() {
        let directory = tempfile::tempdir().unwrap();
        drop(PreferenceStore::open(directory.path()).unwrap());
        assert_eq!(
            version_of(&directory.path().join(DATABASE_NAME)),
            SCHEMA_VERSION
        );
        assert!(!directory.path().join(BACKUP_DIRECTORY).exists());
    }

    #[test]
    fn a_previous_schema_is_copied_before_it_migrates() {
        let directory = tempfile::tempdir().unwrap();
        drop(schema_three(directory.path(), false));

        let store = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(
            store.get_theme().unwrap(),
            ThemePreference {
                theme: Theme::Dark,
                revision: 17
            }
        );
        drop(store);
        assert_eq!(
            version_of(&directory.path().join(DATABASE_NAME)),
            SCHEMA_VERSION
        );

        let [backup] = backups(directory.path()).try_into().unwrap();
        let name = backup.file_name().unwrap().to_str().unwrap().to_owned();
        assert!(
            name.starts_with("preferences-v3-") && name.ends_with("Z.sqlite3"),
            "{name}"
        );
        assert_eq!(version_of(&backup), 3);
        assert_eq!(theme_of(&backup), ("dark".to_owned(), 17));
        // The copy is the previous schema, not the migrated one.
        assert!(
            !Connection::open(&backup)
                .unwrap()
                .table_exists(None, "eq_presets")
                .unwrap()
        );

        // A current database opens again without another copy.
        drop(PreferenceStore::open(directory.path()).unwrap());
        assert_eq!(backups(directory.path()).len(), 1);
    }

    #[test]
    fn the_backup_includes_commits_still_in_the_wal() {
        let directory = tempfile::tempdir().unwrap();
        let writer = schema_three(directory.path(), true);
        writer
            .execute_batch("UPDATE app_preferences SET theme = 'light', revision = 18;")
            .unwrap();
        // The writer stays open: the last commit lives only in the WAL.
        assert!(
            directory
                .path()
                .join(format!("{DATABASE_NAME}-wal"))
                .exists()
        );

        drop(PreferenceStore::open(directory.path()).unwrap());
        let [backup] = backups(directory.path()).try_into().unwrap();
        assert_eq!(theme_of(&backup), ("light".to_owned(), 18));
        assert_eq!(version_of(&backup), 3);
        drop(writer);
    }

    #[test]
    fn a_failed_backup_refuses_the_migration() {
        let directory = tempfile::tempdir().unwrap();
        drop(schema_three(directory.path(), false));
        // `backups` exists as a file: the copy cannot be created.
        fs::write(directory.path().join(BACKUP_DIRECTORY), b"not a directory").unwrap();
        let path = directory.path().join(DATABASE_NAME);
        let before = fs::read(&path).unwrap();

        assert_eq!(
            PreferenceStore::open(directory.path()).err(),
            Some(ErrorCode::BackupFailure.into())
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(version_of(&path), 3);
        assert_eq!(
            fs::read(directory.path().join(BACKUP_DIRECTORY)).unwrap(),
            b"not a directory"
        );
    }

    #[test]
    fn an_existing_backup_is_never_replaced() {
        let directory = tempfile::tempdir().unwrap();
        drop(schema_three(directory.path(), false));
        let database = directory.path().join(DATABASE_NAME);
        let now = UNIX_EPOCH + Duration::from_secs(1_796_916_612);
        let first = backup_before_migration(&database, directory.path(), 3, now).unwrap();
        let kept = fs::read(&first).unwrap();
        let second = backup_before_migration(&database, directory.path(), 3, now).unwrap();
        assert_eq!(
            first.file_name().unwrap(),
            "preferences-v3-20261210T153012Z.sqlite3"
        );
        assert_eq!(
            second.file_name().unwrap(),
            "preferences-v3-20261210T153012Z-2.sqlite3"
        );
        assert_eq!(fs::read(&first).unwrap(), kept);
    }

    #[test]
    fn restoring_a_backup_returns_the_previous_state() {
        let directory = tempfile::tempdir().unwrap();
        drop(schema_three(directory.path(), false));
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        store
            .set_theme(ThemeUpdate {
                theme: Theme::Light,
                expected_revision: 17,
            })
            .unwrap();
        drop(store);
        let [backup] = backups(directory.path()).try_into().unwrap();

        // Documented return: close the app and put the copy in place.
        let path = directory.path().join(DATABASE_NAME);
        fs::copy(&backup, &path).unwrap();
        assert_eq!(version_of(&path), 3);
        assert_eq!(theme_of(&path), ("dark".to_owned(), 17));

        // Opened again by this version, it migrates once more with a new copy.
        let store = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(store.get_theme().unwrap().theme, Theme::Dark);
        drop(store);
        assert_eq!(backups(directory.path()).len(), 2);
        assert_eq!(
            fs::read(&backup).unwrap(),
            fs::read(&backups(directory.path())[0]).unwrap()
        );
    }

    #[test]
    fn preferences_and_presets_survive_reopening() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let factory = store.eq_presets().unwrap();
        let preset = store
            .eq_create(alloy_core::astro::equalizer::EqPresetDraft {
                name: "Pessoal".to_owned(),
                bands: factory[0].bands,
            })
            .unwrap();
        store
            .set_home_view(HomeViewUpdate {
                view: HomeView::List,
                expected_revision: 0,
            })
            .unwrap();
        drop(store);

        let mut store = PreferenceStore::open(directory.path()).unwrap();
        assert!(store.eq_presets().unwrap().contains(&preset));
        assert_eq!(store.get_home_view().unwrap().view, HomeView::List);
        assert!(!directory.path().join(BACKUP_DIRECTORY).exists());
    }

    #[test]
    fn a_migration_touches_only_its_own_channel() {
        let root = tempfile::tempdir().unwrap();
        let stable = root.path().join("com.alloyengine.desktop");
        let dev = root.path().join("com.alloyengine.desktop.dev");
        for directory in [&stable, &dev] {
            fs::create_dir_all(directory).unwrap();
            drop(schema_three(directory, false));
        }
        let untouched = fs::read(dev.join(DATABASE_NAME)).unwrap();

        drop(PreferenceStore::open(&stable).unwrap());
        assert_eq!(backups(&stable).len(), 1);
        assert_eq!(fs::read(dev.join(DATABASE_NAME)).unwrap(), untouched);
        assert!(!dev.join(BACKUP_DIRECTORY).exists());
        assert_eq!(fs::read_dir(&dev).unwrap().count(), 1);
    }
}
