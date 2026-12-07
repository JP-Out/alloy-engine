use std::{fs, path::Path, time::Duration};

use alloy_core::{
    CommandError, ErrorCode, HomeView, HomeViewPreference, HomeViewUpdate, Theme, ThemePreference,
    ThemeUpdate,
};
use rusqlite::{Connection, TransactionBehavior};

const SCHEMA_VERSION: u32 = 4;
const EQ_PRESETS_SCHEMA: &str = include_str!("../migrations/004_eq_presets.sql");
const GLOBAL_SETTINGS_SCHEMA: &str = include_str!("../migrations/003_global_settings.sql");

mod equalizer;
mod settings;
const DATABASE_NAME: &str = "preferences.sqlite3";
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
        migrate(&mut connection, INITIAL_SCHEMA)?;
        Ok(Self(connection))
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

fn migrate(connection: &mut Connection, initial_schema: &str) -> Result<(), CommandError> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage_error)?;
    let version: u32 = transaction
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(storage_error)?;
    if version > SCHEMA_VERSION {
        return Err(ErrorCode::IncompatibleSchema.into());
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
        transaction
            .pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(storage_error)?;
    }
    transaction.commit().map_err(storage_error)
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
        connection.execute_batch("CREATE TABLE kept(value INTEGER); INSERT INTO kept VALUES (42); PRAGMA user_version=9;").unwrap();
        drop(connection);

        let before = fs::read(&path).unwrap();
        assert_eq!(
            PreferenceStore::open(directory.path()).err(),
            Some(ErrorCode::IncompatibleSchema.into())
        );
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn rolls_back_failed_initial_migration() {
        let mut connection = Connection::open_in_memory().unwrap();
        assert_eq!(
            migrate(
                &mut connection,
                "CREATE TABLE temporary_schema(x); INSERT INTO missing VALUES (1);"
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
}
