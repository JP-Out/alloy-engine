use std::collections::HashSet;

use alloy_core::{
    CommandError, DeviceId, DeviceModel, ErrorCode,
    settings::{
        BatteryEpisode, DeviceAppearance, DevicePicture, DiagnosticEntry, GlobalSettings,
        ImportAssociation, LocalDevicePreference, ModelPreference, PortableException,
        PreferenceOwner, PreferenceScope, SessionRoute, SettingsSnapshot, SettingsUpdate,
        preview_import, validated_name,
    },
};
use rusqlite::{
    Connection, OptionalExtension, Row, ToSql, Transaction, TransactionBehavior, params,
};
use serde_json::{Value, json};

use super::{PreferenceStore, read_theme, storage_error, theme_key};

fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, CommandError> {
    serde_json::from_str(text).map_err(|_| ErrorCode::StorageFailure.into())
}

fn current(connection: &Connection) -> Result<(GlobalSettings, u32), CommandError> {
    let theme = read_theme(connection)?;
    let payload: String = connection
        .query_row(
            "SELECT settings_json FROM app_preferences WHERE singleton = 1",
            [],
            |row| row.get(0),
        )
        .map_err(storage_error)?;
    let patch = from_json(&payload)?;
    let mut settings = GlobalSettings::default()
        .patched(&patch)
        .map_err(|_| ErrorCode::StorageFailure)?;
    settings.theme = theme.theme;
    Ok((settings, theme.revision))
}

fn write_global(
    transaction: &Transaction<'_>,
    settings: &GlobalSettings,
    revision: u32,
) -> Result<(), CommandError> {
    let revision = revision.checked_add(1).ok_or(ErrorCode::StorageFailure)?;
    let mut payload = json!(settings);
    payload
        .as_object_mut()
        .expect("objeto de preferências")
        .remove("theme");
    transaction.execute(
        "UPDATE app_preferences SET theme = ?1, revision = ?2, settings_json = ?3 WHERE singleton = 1",
        params![theme_key(settings.theme), revision, payload.to_string()],
    ).map_err(storage_error)?;
    Ok(())
}

fn check_revision(connection: &Connection, expected: u32) -> Result<GlobalSettings, CommandError> {
    let (settings, revision) = current(connection)?;
    if revision != expected {
        return Err(ErrorCode::StaleRevision.into());
    }
    Ok(settings)
}

fn id_from_database(value: &str) -> Result<DeviceId, CommandError> {
    DeviceId::from_verified_key(value).ok_or(ErrorCode::StorageFailure.into())
}

fn remember_device(connection: &Connection, id: &DeviceId) -> Result<(), CommandError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO device_identity(id) VALUES (?1)",
            [id.as_str()],
        )
        .map_err(storage_error)?;
    Ok(())
}

fn prepare_device(connection: &Connection, id: &DeviceId) -> Result<(), CommandError> {
    remember_device(connection, id)?;
    connection
        .execute(
            "INSERT OR IGNORE INTO device_preferences(id) VALUES (?1)",
            [id.as_str()],
        )
        .map_err(storage_error)?;
    Ok(())
}

/// Colunas das preferências de apresentação; nomes fixos, nunca do usuário.
#[derive(Clone, Copy)]
enum Column {
    Name,
    Battery,
    Keyboard,
    HighlightKeys,
    Appearance,
    Picture,
}

impl Column {
    fn sql(self) -> &'static str {
        match self {
            Self::Name => "custom_display_name",
            Self::Battery => "battery_json",
            Self::Keyboard => "keyboard_json",
            Self::HighlightKeys => "highlight_keys",
            Self::Appearance => "appearance_json",
            Self::Picture => "picture_json",
        }
    }
}

/// Chave do modelo na tabela: o mesmo identificador do catálogo usado no IPC.
pub(super) fn model_key(model: DeviceModel) -> Result<String, CommandError> {
    match serde_json::to_value(model) {
        Ok(Value::String(key)) if model != DeviceModel::Unknown => Ok(key),
        _ => Err(ErrorCode::InvalidValue.into()),
    }
}

/// Chave do episódio de bateria: o mesmo dono das preferências.
fn episode_key(owner: &PreferenceOwner) -> Result<String, CommandError> {
    Ok(match owner {
        PreferenceOwner::Unit(id) => format!("unit:{}", id.as_str()),
        PreferenceOwner::Model(model) => format!("model:{}", model_key(*model)?),
    })
}

/// Grava uma preferência no dono resolvido: unidade com identidade
/// persistente (`device_preferences`) ou modelo (`model_preferences`).
fn write_preference(
    transaction: &Transaction<'_>,
    owner: &PreferenceOwner,
    column: Column,
    value: impl ToSql,
) -> Result<(), CommandError> {
    match owner {
        PreferenceOwner::Unit(id) => {
            prepare_device(transaction, id)?;
            transaction.execute(
                &format!(
                    "UPDATE device_preferences SET {} = ?1 WHERE id = ?2",
                    column.sql()
                ),
                (value, id.as_str()),
            )
        }
        PreferenceOwner::Model(model) => {
            let key = model_key(*model)?;
            transaction
                .execute(
                    "INSERT OR IGNORE INTO model_preferences(model) VALUES (?1)",
                    [&key],
                )
                .map_err(storage_error)?;
            transaction.execute(
                &format!(
                    "UPDATE model_preferences SET {} = ?1 WHERE model = ?2",
                    column.sql()
                ),
                (value, key),
            )
        }
    }
    .map_err(storage_error)?;
    Ok(())
}

/// Coluna JSON anulável.
fn optional<T: serde::de::DeserializeOwned>(
    row: &Row<'_>,
    index: usize,
) -> Result<Option<T>, CommandError> {
    row.get::<_, Option<String>>(index)
        .map_err(storage_error)?
        .as_deref()
        .map(from_json)
        .transpose()
}

/// Preferências por modelo. Uma chave fora do catálogo atual é ignorada, sem
/// invalidar as demais preferências.
fn get_models(connection: &Connection) -> Result<Vec<ModelPreference>, CommandError> {
    let mut statement = connection
        .prepare(
            "SELECT model, custom_display_name, battery_json, keyboard_json, highlight_keys,
            appearance_json, picture_json
        FROM model_preferences ORDER BY model",
        )
        .map_err(storage_error)?;
    let mut rows = statement.query([]).map_err(storage_error)?;
    let mut models = Vec::new();
    while let Some(row) = rows.next().map_err(storage_error)? {
        let key: String = row.get(0).map_err(storage_error)?;
        let Ok(model) = serde_json::from_value::<DeviceModel>(Value::String(key)) else {
            continue;
        };
        if model == DeviceModel::Unknown {
            continue;
        }
        let battery: String = row.get(2).map_err(storage_error)?;
        let keyboard: String = row.get(3).map_err(storage_error)?;
        models.push(ModelPreference {
            model,
            custom_name: row.get(1).map_err(storage_error)?,
            battery: from_json(&battery)?,
            keyboard: from_json(&keyboard)?,
            highlight_keys: row.get(4).map_err(storage_error)?,
            appearance: optional(row, 5)?,
            picture: optional(row, 6)?,
        });
    }
    Ok(models)
}

fn get_devices(connection: &Connection) -> Result<Vec<LocalDevicePreference>, CommandError> {
    let mut statement = connection
        .prepare(
            "SELECT i.id, p.custom_display_name, p.battery_json, p.keyboard_json, a.last_access,
            p.highlight_keys, p.appearance_json, p.picture_json
        FROM device_identity i LEFT JOIN device_preferences p ON p.id = i.id
        LEFT JOIN device_access a ON a.id = i.id ORDER BY i.id",
        )
        .map_err(storage_error)?;
    let mut rows = statement.query([]).map_err(storage_error)?;
    let mut devices = Vec::new();
    while let Some(row) = rows.next().map_err(storage_error)? {
        let id: String = row.get(0).map_err(storage_error)?;
        let battery: Option<String> = row.get(2).map_err(storage_error)?;
        let keyboard: Option<String> = row.get(3).map_err(storage_error)?;
        devices.push(LocalDevicePreference {
            id: id_from_database(&id)?,
            scope: PreferenceScope::Unit,
            custom_name: row.get(1).map_err(storage_error)?,
            battery: battery
                .as_deref()
                .map(from_json)
                .transpose()?
                .unwrap_or_default(),
            keyboard: keyboard
                .as_deref()
                .map(from_json)
                .transpose()?
                .unwrap_or_default(),
            last_access: row
                .get::<_, Option<i64>>(4)
                .map_err(storage_error)?
                .map(|value| value as u64),
            highlight_keys: row
                .get::<_, Option<bool>>(5)
                .map_err(storage_error)?
                .unwrap_or_default(),
            appearance: optional(row, 6)?,
            picture: optional(row, 7)?,
        });
    }
    Ok(devices)
}

fn snapshot(connection: &Connection) -> Result<SettingsSnapshot, CommandError> {
    let (settings, revision) = current(connection)?;
    let route: Option<String> = connection
        .query_row(
            "SELECT route_json FROM window_session WHERE singleton = 1",
            [],
            |row| row.get(0),
        )
        .map_err(storage_error)?;
    let session_route = route.as_deref().map(from_json).transpose()?;
    let mut statement = connection
        .prepare("SELECT id FROM home_custom_order ORDER BY position")
        .map_err(storage_error)?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(storage_error)?;
    let custom_order = ids
        .map(|id| id_from_database(&id.map_err(storage_error)?))
        .collect::<Result<_, _>>()?;
    Ok(SettingsSnapshot {
        settings,
        revision,
        session_route,
        custom_order,
        devices: get_devices(connection)?,
        models: get_models(connection)?,
    })
}

fn apply_exception(
    transaction: &Transaction<'_>,
    id: &DeviceId,
    exception: &PortableException,
) -> Result<(), CommandError> {
    prepare_device(transaction, id)?;
    if let Some(name) = &exception.custom_name {
        transaction
            .execute(
                "UPDATE device_preferences SET custom_display_name = ?1 WHERE id = ?2",
                (name.as_str(), id.as_str()),
            )
            .map_err(storage_error)?;
    }
    if let Some(battery) = exception.battery {
        transaction
            .execute(
                "UPDATE device_preferences SET battery_json = ?1 WHERE id = ?2",
                (json!(battery).to_string(), id.as_str()),
            )
            .map_err(storage_error)?;
    }
    if let Some(keyboard) = exception.keyboard {
        transaction
            .execute(
                "UPDATE device_preferences SET keyboard_json = ?1 WHERE id = ?2",
                (json!(keyboard).to_string(), id.as_str()),
            )
            .map_err(storage_error)?;
    }
    if let Some(highlight) = exception.highlight_keys {
        transaction
            .execute(
                "UPDATE device_preferences SET highlight_keys = ?1 WHERE id = ?2",
                (highlight, id.as_str()),
            )
            .map_err(storage_error)?;
    }
    Ok(())
}

impl PreferenceStore {
    pub fn settings(&self) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self.0.unchecked_transaction().map_err(storage_error)?;
        snapshot(&transaction)
    }

    pub fn update_settings(
        &mut self,
        update: SettingsUpdate,
    ) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let old = check_revision(&transaction, update.expected_revision)?;
        let next = old.patched(&update.patch)?;
        if next != old {
            write_global(&transaction, &next, update.expected_revision)?;
        }
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn battery_episode(&self, owner: &PreferenceOwner) -> Result<BatteryEpisode, CommandError> {
        let stored: Option<String> = self
            .0
            .query_row(
                "SELECT episode_json FROM battery_episodes WHERE owner = ?1",
                [episode_key(owner)?],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        Ok(stored
            .as_deref()
            .map(from_json)
            .transpose()?
            .unwrap_or_default())
    }

    /// Não é uma preferência: a revisão das configurações não muda.
    pub fn save_battery_episode(
        &self,
        owner: &PreferenceOwner,
        episode: BatteryEpisode,
    ) -> Result<(), CommandError> {
        self.0
            .execute(
                "INSERT INTO battery_episodes(owner, episode_json) VALUES (?1, ?2)
                ON CONFLICT(owner) DO UPDATE SET episode_json = excluded.episode_json",
                (episode_key(owner)?, json!(episode).to_string()),
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Imagem guardada para o dono, em uso ou não.
    pub fn picture(&self, owner: &PreferenceOwner) -> Result<Option<DevicePicture>, CommandError> {
        let (table, column, key) = match owner {
            PreferenceOwner::Unit(id) => ("device_preferences", "id", id.as_str().to_owned()),
            PreferenceOwner::Model(model) => ("model_preferences", "model", model_key(*model)?),
        };
        self.0
            .query_row(
                &format!("SELECT picture_json FROM {table} WHERE {column} = ?1"),
                [key],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(storage_error)?
            .flatten()
            .as_deref()
            .map(from_json)
            .transpose()
    }

    /// Cópias em uso por qualquer dono, também os do outro modo.
    pub fn picture_ids(&self) -> Result<HashSet<String>, CommandError> {
        let mut statement = self
            .0
            .prepare(
                "SELECT picture_json FROM device_preferences WHERE picture_json IS NOT NULL
                UNION ALL
                SELECT picture_json FROM model_preferences WHERE picture_json IS NOT NULL",
            )
            .map_err(storage_error)?;
        let mut rows = statement.query([]).map_err(storage_error)?;
        let mut ids = HashSet::new();
        while let Some(row) = rows.next().map_err(storage_error)? {
            if let Some(picture) = optional::<DevicePicture>(row, 0)? {
                ids.insert(picture.id);
            }
        }
        Ok(ids)
    }

    /// Nome, desenho e imagem numa transação só: valem todos ou nenhum
    /// (REFs 065 e 066).
    pub fn personalize_device(
        &mut self,
        owner: impl Into<PreferenceOwner>,
        name: Option<&str>,
        appearance: Option<DeviceAppearance>,
        picture: Option<&DevicePicture>,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        let name = name.map(validated_name).transpose()?;
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        let owner = owner.into();
        write_preference(&transaction, &owner, Column::Name, name)?;
        write_preference(
            &transaction,
            &owner,
            Column::Appearance,
            appearance.map(|value| json!(value).to_string()),
        )?;
        write_preference(
            &transaction,
            &owner,
            Column::Picture,
            picture.map(|value| json!(value).to_string()),
        )?;
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    #[cfg(test)]
    pub fn rename_device(
        &mut self,
        owner: impl Into<PreferenceOwner>,
        name: Option<&str>,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        self.personalize_device(owner, name, None, None, revision)
    }

    pub fn set_device_battery(
        &mut self,
        owner: impl Into<PreferenceOwner>,
        battery: alloy_core::settings::BatteryPreference,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        if let alloy_core::settings::BatteryPreference::Custom(value) = battery {
            alloy_core::settings::valid_threshold(value)?;
        }
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        write_preference(
            &transaction,
            &owner.into(),
            Column::Battery,
            Some(json!(battery).to_string()),
        )?;
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn set_device_keyboard(
        &mut self,
        owner: impl Into<PreferenceOwner>,
        keyboard: alloy_core::settings::KeyboardPreference,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        write_preference(
            &transaction,
            &owner.into(),
            Column::Keyboard,
            Some(json!(keyboard).to_string()),
        )?;
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn set_device_highlight_keys(
        &mut self,
        owner: impl Into<PreferenceOwner>,
        enabled: bool,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        write_preference(&transaction, &owner.into(), Column::HighlightKeys, enabled)?;
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn record_route(
        &mut self,
        route: &SessionRoute,
        accessed: bool,
    ) -> Result<Vec<LocalDevicePreference>, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        if accessed && let SessionRoute::Device { id, .. } = route {
            remember_device(&transaction, id)?;
            transaction
                .execute(
                    "INSERT INTO device_access(id, last_access) VALUES (?1, max(
                    CAST(unixepoch('subsec') * 1000 AS INTEGER),
                    coalesce((SELECT max(last_access) + 1 FROM device_access), 0)))
                ON CONFLICT(id) DO UPDATE SET last_access = excluded.last_access",
                    [id.as_str()],
                )
                .map_err(storage_error)?;
        }
        transaction
            .execute(
                "UPDATE window_session SET route_json = ?1 WHERE singleton = 1",
                [json!(route).to_string()],
            )
            .map_err(storage_error)?;
        let devices = get_devices(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(devices)
    }

    pub fn reorder(
        &mut self,
        order: &[DeviceId],
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        if order.len() > 64
            || order
                .iter()
                .map(DeviceId::as_str)
                .collect::<HashSet<_>>()
                .len()
                != order.len()
        {
            return Err(ErrorCode::InvalidValue.into());
        }
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        let previous = snapshot(&transaction)?.custom_order;
        let listed: HashSet<_> = order.iter().map(DeviceId::as_str).collect();
        let mut replacement = order.iter();
        let mut next = Vec::new();
        for stored in &previous {
            next.push(if listed.contains(stored.as_str()) {
                replacement.next().expect("posição solicitada")
            } else {
                stored
            });
        }
        next.extend(replacement);
        transaction
            .execute("DELETE FROM home_custom_order", [])
            .map_err(storage_error)?;
        for (position, id) in next.into_iter().enumerate() {
            remember_device(&transaction, id)?;
            transaction
                .execute(
                    "INSERT INTO home_custom_order(id, position) VALUES (?1, ?2)",
                    params![id.as_str(), position as i64],
                )
                .map_err(storage_error)?;
        }
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn export_settings(
        &self,
        include: impl Fn(&DeviceId) -> bool,
    ) -> Result<Value, CommandError> {
        let existing = self.settings()?;
        let defaults = existing
            .devices
            .into_iter()
            .filter(|device| include(&device.id))
            .filter(|device| {
                device.custom_name.is_some()
                    || device.battery != Default::default()
                    || device.keyboard != Default::default()
                    || device.highlight_keys
            });
        let exceptions: Vec<_> = defaults
            .enumerate()
            .map(|(index, device)| PortableException {
                reference: format!("unit-{}", index + 1),
                custom_name: device.custom_name.map(Value::String),
                battery: (device.battery != Default::default()).then_some(device.battery),
                keyboard: (device.keyboard != Default::default()).then_some(device.keyboard),
                highlight_keys: device.highlight_keys.then_some(true),
            })
            .collect();
        Ok(
            json!({ "product": "alloy-engine", "version": 1, "preferences": existing.settings, "exceptions": exceptions }),
        )
    }

    pub fn import_settings(
        &mut self,
        content: &[u8],
        associations: &[ImportAssociation],
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let existing = check_revision(&transaction, revision)?;
        let preview = preview_import(content, &existing)?;
        let updated = existing.patched(&preview.patch)?;
        let mut references = HashSet::new();
        let mut ids = HashSet::new();
        for item in associations {
            if !references.insert(item.reference.as_str()) || !ids.insert(item.id.as_str()) {
                return Err(ErrorCode::InvalidValue.into());
            }
            let exception = preview
                .exceptions
                .iter()
                .find(|candidate| candidate.reference == item.reference)
                .ok_or(ErrorCode::InvalidValue)?;
            apply_exception(&transaction, &item.id, exception)?;
        }
        write_global(&transaction, &updated, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    /// `identities` lista as unidades cujas exceções saem; `models` remove
    /// também as preferências por modelo (só a restauração do modo real).
    pub fn reset_settings(
        &mut self,
        revision: u32,
        identities: &[&str],
        models: bool,
    ) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        check_revision(&transaction, revision)?;
        for id in identities {
            transaction
                .execute("DELETE FROM device_preferences WHERE id = ?1", [id])
                .map_err(storage_error)?;
            transaction
                .execute("DELETE FROM home_custom_order WHERE id = ?1", [id])
                .map_err(storage_error)?;
            transaction
                .execute(
                    "DELETE FROM eq_slot_names WHERE owner = 'unit:' || ?1",
                    [id],
                )
                .map_err(storage_error)?;
        }
        if models {
            transaction
                .execute("DELETE FROM model_preferences", [])
                .map_err(storage_error)?;
            transaction
                .execute("DELETE FROM eq_slot_names WHERE owner LIKE 'model:%'", [])
                .map_err(storage_error)?;
        }
        write_global(&transaction, &GlobalSettings::default(), revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn record(
        &self,
        level: &'static str,
        component: &'static str,
        code: &'static str,
    ) -> Result<(), CommandError> {
        self.0
            .execute(
                "INSERT INTO diagnostic_log(level, component, code) VALUES (?1, ?2, ?3)",
                (level, component, code),
            )
            .map_err(storage_error)?;
        self.prune_records()
    }

    fn prune_records(&self) -> Result<(), CommandError> {
        self.0
            .execute(
                "DELETE FROM diagnostic_log WHERE occurred_at < unixepoch() - 2592000
                OR id IN (SELECT id FROM diagnostic_log ORDER BY id DESC LIMIT -1 OFFSET 256)",
                [],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    pub fn records(&self, days: u8) -> Result<Vec<DiagnosticEntry>, CommandError> {
        if ![1, 7, 30].contains(&days) {
            return Err(ErrorCode::InvalidValue.into());
        }
        self.prune_records()?;
        let mut query = self
            .0
            .prepare(
                "SELECT occurred_at, level, component, code FROM diagnostic_log
            WHERE occurred_at >= unixepoch() - 86400 * ?1 ORDER BY id DESC",
            )
            .map_err(storage_error)?;
        query
            .query_map([days], |row| {
                Ok(DiagnosticEntry {
                    occurred_at: row.get(0)?,
                    level: row.get(1)?,
                    component: row.get(2)?,
                    code: row.get(3)?,
                })
            })
            .map_err(storage_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(storage_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::{DATABASE_NAME, HOME_VIEW_SCHEMA, INITIAL_SCHEMA, SCHEMA_VERSION};
    use alloy_core::{
        Theme,
        settings::{BatteryPreference, DevicePage, Finish, KeyboardPreference, Language},
    };

    fn fixtures() -> (DeviceId, DeviceId) {
        (
            DeviceId::from_verified_key("sim-astro-a50-01").unwrap(),
            DeviceId::from_verified_key("sim-vata-pro-01").unwrap(),
        )
    }

    #[test]
    fn migration_preserves_theme_view_and_revisions_and_roundtrips() {
        let temp = tempfile::tempdir().unwrap();
        let connection = Connection::open(temp.path().join(DATABASE_NAME)).unwrap();
        connection.execute_batch(INITIAL_SCHEMA).unwrap();
        connection.execute_batch(HOME_VIEW_SCHEMA).unwrap();
        connection
            .execute_batch(
                "UPDATE app_preferences SET theme='light', revision=7;
             UPDATE window_session SET home_view='list', revision=4;
             PRAGMA user_version=2;",
            )
            .unwrap();
        drop(connection);

        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let before = store.settings().unwrap();
        assert_eq!(before.revision, 7);
        assert_eq!(before.settings.theme, Theme::Light);
        assert_eq!(
            store.get_home_view().unwrap().view,
            alloy_core::HomeView::List
        );
        assert_eq!(store.get_home_view().unwrap().revision, 4);

        let patch = json!({"language":"english","restoreView":false,"defaultHomeView":"grid"});
        store
            .update_settings(SettingsUpdate {
                expected_revision: 7,
                patch: patch.as_object().unwrap().clone(),
            })
            .unwrap();
        let (id, _) = fixtures();
        store
            .record_route(
                &SessionRoute::Device {
                    id: id.clone(),
                    view: DevicePage::Controls,
                },
                true,
            )
            .unwrap();
        drop(store);

        let reopened = PreferenceStore::open(temp.path())
            .unwrap()
            .settings()
            .unwrap();
        assert_eq!(reopened.settings.language, Language::English);
        assert_eq!(reopened.settings.theme, Theme::Light);
        assert_eq!(reopened.revision, 8);
        assert!(!reopened.settings.restore_view);
        assert_eq!(
            reopened.session_route,
            Some(SessionRoute::Device {
                id,
                view: DevicePage::Controls
            })
        );
    }

    #[test]
    fn aliases_access_and_order_are_independent_and_preserved_on_failure() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let (a, b) = fixtures();
        store.rename_device(&a, Some("  Áudio 🎧 "), 0).unwrap();
        store.rename_device(&b, Some("Áudio 🎧"), 1).unwrap();
        assert_eq!(
            store.rename_device(&a, None, 1).unwrap_err().code,
            ErrorCode::StaleRevision
        );
        assert!(store.rename_device(&a, Some(""), 2).is_err());
        let a_route = SessionRoute::Device {
            id: a.clone(),
            view: DevicePage::Controls,
        };
        let b_route = SessionRoute::Device {
            id: b.clone(),
            view: DevicePage::Lighting,
        };
        store.record_route(&a_route, true).unwrap();
        store.record_route(&b_route, true).unwrap();
        store.record_route(&a_route, false).unwrap();
        let snapshot = store.reorder(&[b.clone(), a.clone()], 2).unwrap();
        assert_eq!(snapshot.custom_order, [b.clone(), a.clone()]);
        assert_eq!(snapshot.devices[0].custom_name.as_deref(), Some("Áudio 🎧"));
        assert_eq!(
            snapshot.devices[1].custom_name,
            snapshot.devices[0].custom_name
        );
        assert!(snapshot.devices[0].last_access < snapshot.devices[1].last_access);
        let after_reset = store.rename_device(&a, None, 3).unwrap();
        assert_eq!(after_reset.devices[0].custom_name, None);
        assert_eq!(
            after_reset.devices[1].custom_name.as_deref(),
            Some("Áudio 🎧")
        );
    }

    #[test]
    fn individual_battery_policy_uses_the_existing_revision_and_interchange() {
        use alloy_core::settings::BatteryPreference;
        let temp = tempfile::tempdir().unwrap();
        let (astro, _) = fixtures();
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            assert_eq!(
                store
                    .set_device_battery(&astro, BatteryPreference::Custom(26), 0)
                    .unwrap_err()
                    .code,
                ErrorCode::InvalidValue
            );
            let updated = store
                .set_device_battery(&astro, BatteryPreference::Custom(25), 0)
                .unwrap();
            assert_eq!(updated.devices[0].battery, BatteryPreference::Custom(25));
            assert_eq!(
                store
                    .set_device_battery(&astro, BatteryPreference::Disabled, 0)
                    .unwrap_err()
                    .code,
                ErrorCode::StaleRevision
            );
            let exported = store.export_settings(|_| true).unwrap().to_string();
            assert!(exported.contains("\"threshold\":25"));
            assert!(!exported.contains(astro.as_str()));
        }
        let reopened = PreferenceStore::open(temp.path())
            .unwrap()
            .settings()
            .unwrap();
        assert_eq!(reopened.devices[0].battery, BatteryPreference::Custom(25));
    }

    #[test]
    fn individual_keyboard_preference_uses_the_existing_revision_and_survives_reopening() {
        use alloy_core::settings::{KeyboardFormat, KeyboardLayout, KeyboardPreference};
        let temp = tempfile::tempdir().unwrap();
        let (_, vata) = fixtures();
        let custom = KeyboardPreference::Custom {
            layout: KeyboardLayout::Iso,
            format: KeyboardFormat::Percent75,
        };
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            let updated = store.set_device_keyboard(&vata, custom, 0).unwrap();
            assert_eq!(updated.devices[0].keyboard, custom);
            assert_eq!(
                store
                    .set_device_keyboard(&vata, KeyboardPreference::Global, 0)
                    .unwrap_err()
                    .code,
                ErrorCode::StaleRevision
            );
            let back = store
                .set_device_keyboard(&vata, KeyboardPreference::Global, 1)
                .unwrap();
            assert_eq!(back.devices[0].keyboard, KeyboardPreference::Global);
            store.set_device_keyboard(&vata, custom, 2).unwrap();
        }
        let reopened = PreferenceStore::open(temp.path())
            .unwrap()
            .settings()
            .unwrap();
        assert_eq!(reopened.devices[0].keyboard, custom);
    }

    // REF-043: destaque das teclas pressionadas.
    #[test]
    fn highlighting_pressed_keys_is_off_by_default_and_independent_from_the_representation() {
        let temp = tempfile::tempdir().unwrap();
        let (_, vata) = fixtures();
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let named = store.rename_device(&vata, Some("Teclado"), 0).unwrap();
        assert!(!named.devices[0].highlight_keys);
        let on = store.set_device_highlight_keys(&vata, true, 1).unwrap();
        assert!(on.devices[0].highlight_keys);
        assert_eq!(on.devices[0].keyboard, KeyboardPreference::Global);
        assert_eq!(on.devices[0].custom_name.as_deref(), Some("Teclado"));
        assert_eq!(
            store
                .set_device_highlight_keys(&vata, false, 1)
                .unwrap_err()
                .code,
            ErrorCode::StaleRevision
        );
        drop(store);

        let mut store = PreferenceStore::open(temp.path()).unwrap();
        assert!(store.settings().unwrap().devices[0].highlight_keys);
        let exported = store.export_settings(|_| true).unwrap();
        assert_eq!(exported["exceptions"][0]["highlightKeys"], json!(true));
        let reset = store.reset_settings(2, &[vata.as_str()], false).unwrap();
        assert!(!reset.devices[0].highlight_keys);

        let association = [ImportAssociation {
            reference: "unit-1".into(),
            id: vata.clone(),
        }];
        let imported = store
            .import_settings(exported.to_string().as_bytes(), &association, 3)
            .unwrap();
        assert!(imported.devices[0].highlight_keys);
        // Ausente preserva; `false` desliga; outro tipo invalida o arquivo.
        let import = |store: &mut PreferenceStore, item: &str, revision| {
            let file = format!(
                r#"{{"product":"alloy-engine","version":1,"preferences":{{}},"exceptions":[{{"reference":"unit-1"{item}}}]}}"#
            );
            store.import_settings(file.as_bytes(), &association, revision)
        };
        let kept = import(&mut store, "", 4).unwrap();
        assert!(kept.devices[0].highlight_keys);
        assert!(import(&mut store, r#","highlightKeys":"sim""#, 5).is_err());
        let off = import(&mut store, r#","highlightKeys":false"#, 5).unwrap();
        assert!(!off.devices[0].highlight_keys);
    }

    const GREEN_HEADSET: DeviceAppearance = DeviceAppearance::Headset {
        finish: Finish::Green,
        wireless: false,
        microphone: false,
    };

    #[test]
    fn name_and_appearance_are_saved_together_per_owner() {
        let temp = tempfile::tempdir().unwrap();
        let (astro, vata) = fixtures();
        let model = model_owner(DeviceModel::AstroA50Gen4PcXbox);
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            let saved = store
                .personalize_device(&astro, Some("Fone"), Some(GREEN_HEADSET), None, 0)
                .unwrap();
            assert_eq!(saved.revision, 1);
            store.rename_device(&vata, Some("Teclado"), 1).unwrap();
            store
                .personalize_device(model.clone(), None, Some(GREEN_HEADSET), None, 2)
                .unwrap();
            // Revisão antiga e nome inválido não gravam nenhum dos dois.
            for (name, revision, code) in [
                (Some("Outro"), 2, ErrorCode::StaleRevision),
                (Some(" "), 3, ErrorCode::InvalidValue),
            ] {
                assert_eq!(
                    store
                        .personalize_device(&astro, name, None, None, revision)
                        .unwrap_err()
                        .code,
                    code
                );
            }
        }
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let settings = store.settings().unwrap();
        assert_eq!(settings.revision, 3);
        assert_eq!(settings.devices[0].custom_name.as_deref(), Some("Fone"));
        assert_eq!(settings.devices[0].appearance, Some(GREEN_HEADSET));
        assert_eq!(settings.devices[1].appearance, None);
        assert_eq!(settings.models[0].custom_name, None);
        assert_eq!(settings.models[0].appearance, Some(GREEN_HEADSET));
        // Fora do JSON portátil, e a importação não a altera.
        let exported = store.export_settings(|_| true).unwrap();
        assert!(!exported.to_string().contains("appearance"));
        let imported = store
            .import_settings(exported.to_string().as_bytes(), &[], 3)
            .unwrap();
        assert_eq!(imported.devices[0].appearance, Some(GREEN_HEADSET));
        // A restauração do modo real não toca nas unidades de demonstração.
        let reset = store.reset_settings(4, &[], true).unwrap();
        assert!(reset.models.is_empty());
        assert_eq!(reset.devices[0].appearance, Some(GREEN_HEADSET));
        let reset = store.reset_settings(5, &[astro.as_str()], false).unwrap();
        assert_eq!(reset.devices[0].appearance, None);
    }

    #[test]
    fn a_failure_between_name_and_appearance_keeps_both() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let (astro, _) = fixtures();
        store
            .personalize_device(&astro, Some("Antes"), Some(GREEN_HEADSET), None, 0)
            .unwrap();
        store
            .0
            .execute_batch(
                "CREATE TRIGGER falha BEFORE UPDATE OF appearance_json ON device_preferences
                 BEGIN SELECT RAISE(ABORT, 'falha'); END;",
            )
            .unwrap();
        assert_eq!(
            store
                .personalize_device(&astro, Some("Depois"), None, None, 1)
                .unwrap_err()
                .code,
            ErrorCode::StorageFailure
        );
        let settings = store.settings().unwrap();
        assert_eq!(settings.revision, 1);
        assert_eq!(settings.devices[0].custom_name.as_deref(), Some("Antes"));
        assert_eq!(settings.devices[0].appearance, Some(GREEN_HEADSET));
    }

    #[test]
    fn migration_to_pictures_preserves_the_drawing_of_schema_9() {
        let temp = tempfile::tempdir().unwrap();
        let (_, vata) = fixtures();
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            store
                .personalize_device(&vata, Some("Unidade"), Some(GREEN_HEADSET), None, 0)
                .unwrap();
            store
                .0
                .execute_batch(
                    "ALTER TABLE device_preferences DROP COLUMN picture_json;
                     ALTER TABLE model_preferences DROP COLUMN picture_json;
                     PRAGMA user_version = 9;",
                )
                .unwrap();
        }
        let settings = PreferenceStore::open(temp.path())
            .unwrap()
            .settings()
            .unwrap();
        assert_eq!(settings.devices[0].custom_name.as_deref(), Some("Unidade"));
        assert_eq!(settings.devices[0].appearance, Some(GREEN_HEADSET));
        assert_eq!(settings.devices[0].picture, None);
    }

    #[test]
    fn migration_to_appearance_preserves_the_preferences_of_schema_8() {
        let temp = tempfile::tempdir().unwrap();
        let (_, vata) = fixtures();
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            store.rename_device(&vata, Some("Unidade"), 0).unwrap();
            store.set_device_highlight_keys(&vata, true, 1).unwrap();
            store
                .0
                .execute_batch(
                    "ALTER TABLE device_preferences DROP COLUMN appearance_json;
                     ALTER TABLE device_preferences DROP COLUMN picture_json;
                     ALTER TABLE model_preferences DROP COLUMN appearance_json;
                     ALTER TABLE model_preferences DROP COLUMN picture_json;
                     PRAGMA user_version = 8;",
                )
                .unwrap();
        }
        let settings = PreferenceStore::open(temp.path())
            .unwrap()
            .settings()
            .unwrap();
        assert_eq!(settings.revision, 2);
        assert_eq!(settings.devices[0].custom_name.as_deref(), Some("Unidade"));
        assert!(settings.devices[0].highlight_keys);
        assert_eq!(settings.devices[0].appearance, None);
    }

    #[test]
    fn migration_to_highlight_keys_preserves_the_preferences_of_schema_7() {
        let temp = tempfile::tempdir().unwrap();
        let (_, vata) = fixtures();
        let model = model_owner(DeviceModel::RedragonVataProAbnt2);
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            store.rename_device(&vata, Some("Unidade"), 0).unwrap();
            store
                .rename_device(model.clone(), Some("Modelo"), 1)
                .unwrap();
            store
                .0
                .execute_batch(
                    "ALTER TABLE device_preferences DROP COLUMN highlight_keys;
                     ALTER TABLE device_preferences DROP COLUMN appearance_json;
                     ALTER TABLE device_preferences DROP COLUMN picture_json;
                     ALTER TABLE model_preferences DROP COLUMN highlight_keys;
                     ALTER TABLE model_preferences DROP COLUMN appearance_json;
                     ALTER TABLE model_preferences DROP COLUMN picture_json;
                     PRAGMA user_version = 7;",
                )
                .unwrap();
        }
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let settings = store.settings().unwrap();
        assert_eq!(settings.revision, 2);
        assert_eq!(settings.devices[0].custom_name.as_deref(), Some("Unidade"));
        assert_eq!(settings.models[0].custom_name.as_deref(), Some("Modelo"));
        assert!(!settings.devices[0].highlight_keys && !settings.models[0].highlight_keys);
        let on = store.set_device_highlight_keys(model, true, 2).unwrap();
        assert!(on.models[0].highlight_keys && !on.devices[0].highlight_keys);
    }

    #[test]
    fn portable_exchange_validates_whole_transaction_and_preserves_unrelated_state() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let (a, b) = fixtures();
        store.rename_device(&a, Some("Fone Açúcar 🧑‍💻"), 0).unwrap();
        store
            .record_route(
                &SessionRoute::Device {
                    id: a.clone(),
                    view: DevicePage::Controls,
                },
                true,
            )
            .unwrap();
        store.record("info", "test", "kept").unwrap();
        let exported = store.export_settings(|_| true).unwrap();
        let text = exported.to_string();
        assert!(text.contains("Açúcar"));
        assert!(!text.contains(a.as_str()));
        assert!(!text.contains("lastAccess") && !text.contains("diagnostic"));
        let text = text.as_bytes();

        let duplicate = [
            ImportAssociation {
                reference: "unit-1".into(),
                id: b.clone(),
            },
            ImportAssociation {
                reference: "unit-1".into(),
                id: a.clone(),
            },
        ];
        assert!(store.import_settings(text, &duplicate, 1).is_err());
        assert_eq!(store.settings().unwrap().devices.len(), 1);

        let result = store.import_settings(text, &duplicate[..1], 1).unwrap();
        assert_eq!(
            result.devices[1].custom_name.as_deref(),
            Some("Fone Açúcar 🧑‍💻")
        );
        assert_eq!(result.devices[0].battery, BatteryPreference::Global);
        assert_eq!(result.devices[0].keyboard, KeyboardPreference::Global);

        let clear = br#"{"product":"alloy-engine","version":1,"preferences":{"alertBattery":true},"exceptions":[{"reference":"unit-1","customName":null,"battery":{"mode":"custom","threshold":30},"keyboard":{"mode":"custom","layout":"abnt2","format":"full_size"}}]}"#;
        let result = store.import_settings(clear, &duplicate[..1], 2).unwrap();
        assert!(result.settings.alert_battery);
        assert_eq!(result.devices[1].custom_name, None);
        assert_eq!(
            result.devices[1].battery.threshold(&result.settings),
            Some(30)
        );
        assert_eq!(
            result.devices[1]
                .keyboard
                .effective(&result.settings, None, None),
            (
                alloy_core::settings::KeyboardLayout::Abnt2,
                alloy_core::settings::KeyboardFormat::FullSize
            )
        );

        let restored = store
            .reset_settings(3, crate::simulation::IDENTITIES, false)
            .unwrap();
        assert_eq!(restored.settings, GlobalSettings::default());
        assert_eq!(restored.devices[0].id, a);
        assert!(restored.devices[0].last_access.is_some());
        assert!(
            restored
                .devices
                .iter()
                .all(|device| device.custom_name.is_none())
        );
        assert_eq!(store.records(1).unwrap().len(), 1);
    }

    #[test]
    fn diagnostics_are_bounded_by_age_and_count() {
        let temp = tempfile::tempdir().unwrap();
        let store = PreferenceStore::open(temp.path()).unwrap();
        store
            .0
            .execute(
                "INSERT INTO diagnostic_log(occurred_at, level, component, code)
             VALUES (unixepoch() - 2592001, 'info', 'test', 'expired')",
                [],
            )
            .unwrap();
        for _ in 0..280 {
            store.record("info", "test", "bounded").unwrap();
        }
        let records = store.records(30).unwrap();
        assert_eq!(records.len(), 256);
        assert!(records.iter().all(|entry| entry.code == "bounded"));
        assert!(store.records(255).is_err());
    }
    #[test]
    fn restoring_real_mode_does_not_remove_fixture_preferences() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let id = DeviceId::from_verified_key("sim-astro-a50-01").unwrap();
        let settings = store.rename_device(&id, Some("Demo"), 0).unwrap();
        let real = store.export_settings(|_| false).unwrap();
        assert_eq!(real["exceptions"], json!([]));
        store.reset_settings(settings.revision, &[], true).unwrap();
        drop(store);
        let reopened = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(
            reopened.settings().unwrap().devices[0]
                .custom_name
                .as_deref(),
            Some("Demo")
        );
    }

    // REF-020: preferências por modelo para unidades sem identificador único.
    fn model_owner(model: DeviceModel) -> PreferenceOwner {
        PreferenceOwner::Model(model)
    }

    #[test]
    fn model_preferences_are_independent_from_units_and_survive_reopening() {
        use alloy_core::settings::{KeyboardFormat, KeyboardLayout};
        let temp = tempfile::tempdir().unwrap();
        let (astro, _) = fixtures();
        let custom = KeyboardPreference::Custom {
            layout: KeyboardLayout::Abnt2,
            format: KeyboardFormat::FullSize,
        };
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            store.rename_device(&astro, Some("Demo"), 0).unwrap();
            let named = store
                .rename_device(
                    model_owner(DeviceModel::AstroA50Gen4PcXbox),
                    Some("  Fone do João "),
                    1,
                )
                .unwrap();
            assert_eq!(named.devices.len(), 1, "o modelo não cria identidade");
            assert_eq!(named.devices[0].custom_name.as_deref(), Some("Demo"));
            store
                .set_device_battery(
                    model_owner(DeviceModel::AstroA50Gen4PcXbox),
                    BatteryPreference::Custom(25),
                    2,
                )
                .unwrap();
            store
                .set_device_keyboard(model_owner(DeviceModel::RedragonVataProAbnt2), custom, 3)
                .unwrap();
            store
                .set_device_highlight_keys(model_owner(DeviceModel::RedragonVataProAbnt2), true, 4)
                .unwrap();
            assert_eq!(
                store
                    .rename_device(model_owner(DeviceModel::Unknown), Some("X"), 5)
                    .unwrap_err()
                    .code,
                ErrorCode::InvalidValue
            );
            assert_eq!(
                store
                    .rename_device(model_owner(DeviceModel::AstroA50Gen4PcXbox), Some("Y"), 3)
                    .unwrap_err()
                    .code,
                ErrorCode::StaleRevision
            );
        }
        let reopened = PreferenceStore::open(temp.path())
            .unwrap()
            .settings()
            .unwrap();
        assert_eq!(
            reopened.models,
            vec![
                ModelPreference {
                    model: DeviceModel::AstroA50Gen4PcXbox,
                    custom_name: Some("Fone do João".into()),
                    battery: BatteryPreference::Custom(25),
                    keyboard: KeyboardPreference::Global,
                    highlight_keys: false,
                    appearance: None,
                    picture: None,
                },
                ModelPreference {
                    model: DeviceModel::RedragonVataProAbnt2,
                    custom_name: None,
                    battery: BatteryPreference::Global,
                    keyboard: custom,
                    highlight_keys: true,
                    appearance: None,
                    picture: None,
                },
            ]
        );
        assert_eq!(reopened.devices[0].custom_name.as_deref(), Some("Demo"));
    }

    #[test]
    fn restoring_model_name_and_unknown_keys_keep_other_preferences() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let astro = model_owner(DeviceModel::AstroA50Gen4PcXbox);
        store.rename_device(astro.clone(), Some("Fone"), 0).unwrap();
        store
            .set_device_battery(astro.clone(), BatteryPreference::Disabled, 1)
            .unwrap();
        let restored = store.rename_device(astro, None, 2).unwrap();
        assert_eq!(restored.models[0].custom_name, None);
        assert_eq!(restored.models[0].battery, BatteryPreference::Disabled);
        store
            .0
            .execute(
                "INSERT INTO model_preferences(model, custom_display_name) VALUES ('modelo_futuro', 'X')",
                [],
            )
            .unwrap();
        assert_eq!(store.settings().unwrap().models.len(), 1);
    }

    #[test]
    fn each_mode_restores_only_its_own_preferences() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let (astro, _) = fixtures();
        store.rename_device(&astro, Some("Demo"), 0).unwrap();
        let named = store
            .rename_device(
                model_owner(DeviceModel::AstroA50Gen4PcXbox),
                Some("Real"),
                1,
            )
            .unwrap();
        let simulated = store
            .reset_settings(named.revision, crate::simulation::IDENTITIES, false)
            .unwrap();
        assert_eq!(simulated.devices[0].custom_name, None);
        assert_eq!(simulated.models[0].custom_name.as_deref(), Some("Real"));
        store
            .rename_device(&astro, Some("Demo"), simulated.revision)
            .unwrap();
        let real = store
            .reset_settings(simulated.revision + 1, &[], true)
            .unwrap();
        assert!(real.models.is_empty());
        assert_eq!(real.devices[0].custom_name.as_deref(), Some("Demo"));
    }

    #[test]
    fn migration_to_model_preferences_preserves_existing_unit_preferences() {
        let temp = tempfile::tempdir().unwrap();
        let (astro, _) = fixtures();
        {
            let mut store = PreferenceStore::open(temp.path()).unwrap();
            store.rename_device(&astro, Some("Antes"), 0).unwrap();
            store
                .0
                .execute_batch(
                    "DROP TABLE eq_slot_names; DROP TABLE battery_episodes;
                     DROP TABLE model_preferences;
                     ALTER TABLE device_preferences DROP COLUMN highlight_keys;
                     ALTER TABLE device_preferences DROP COLUMN appearance_json;
                     ALTER TABLE device_preferences DROP COLUMN picture_json;
                     PRAGMA user_version = 4;",
                )
                .unwrap();
        }
        let mut store = PreferenceStore::open(temp.path()).unwrap();
        let settings = store.settings().unwrap();
        assert_eq!(settings.devices[0].custom_name.as_deref(), Some("Antes"));
        assert!(settings.models.is_empty());
        store
            .rename_device(
                model_owner(DeviceModel::AstroA50Gen4PcXbox),
                Some("Depois"),
                1,
            )
            .unwrap();
        assert!(
            std::fs::read_dir(temp.path().join("backups"))
                .unwrap()
                .any(|entry| entry.unwrap().file_name().to_string_lossy().contains("v4")),
            "cópia de segurança antes da migração"
        );
    }

    #[test]
    fn a_battery_episode_survives_a_restart_and_keeps_the_revision() {
        let directory = tempfile::tempdir().unwrap();
        let model = PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox);
        let unit = PreferenceOwner::Unit(DeviceId::from_verified_key("unit").unwrap());
        let store = PreferenceStore::open(directory.path()).unwrap();
        let revision = store.settings().unwrap().revision;
        assert_eq!(
            store.battery_episode(&model).unwrap(),
            BatteryEpisode::default()
        );
        let mut episode = BatteryEpisode::default();
        episode.accepted(20);
        store.save_battery_episode(&model, episode).unwrap();
        assert_eq!(store.settings().unwrap().revision, revision);
        drop(store);

        let store = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(store.battery_episode(&model).unwrap(), episode);
        assert_eq!(
            store.battery_episode(&unit).unwrap(),
            BatteryEpisode::default()
        );
        store
            .save_battery_episode(&model, BatteryEpisode::default())
            .unwrap();
        assert_eq!(
            store.battery_episode(&model).unwrap(),
            BatteryEpisode::default()
        );
    }

    #[test]
    fn migration_to_slot_names_preserves_the_battery_episodes_of_schema_6() {
        let directory = tempfile::tempdir().unwrap();
        let model = PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox);
        let mut episode = BatteryEpisode::default();
        episode.accepted(20);
        let revision = {
            let mut store = PreferenceStore::open(directory.path()).unwrap();
            let named = store
                .rename_device(model.clone(), Some("Antes"), 0)
                .unwrap();
            store.save_battery_episode(&model, episode).unwrap();
            store
                .0
                .execute_batch(
                    "DROP TABLE eq_slot_names;
                     ALTER TABLE device_preferences DROP COLUMN highlight_keys;
                     ALTER TABLE device_preferences DROP COLUMN appearance_json;
                     ALTER TABLE device_preferences DROP COLUMN picture_json;
                     ALTER TABLE model_preferences DROP COLUMN highlight_keys;
                     ALTER TABLE model_preferences DROP COLUMN appearance_json;
                     ALTER TABLE model_preferences DROP COLUMN picture_json;
                     PRAGMA user_version = 6;",
                )
                .unwrap();
            named.revision
        };
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let version: u32 = store
            .0
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(store.battery_episode(&model).unwrap(), episode);
        let settings = store.settings().unwrap();
        assert_eq!(settings.revision, revision);
        assert_eq!(settings.models[0].custom_name.as_deref(), Some("Antes"));
        assert_eq!(store.eq_slot_names(&model).unwrap(), [None, None, None]);
        store.eq_rename_slot(&model, 1, Some("Jogos")).unwrap();
        assert_eq!(store.battery_episode(&model).unwrap(), episode);
        assert!(
            std::fs::read_dir(directory.path().join("backups"))
                .unwrap()
                .any(|entry| entry.unwrap().file_name().to_string_lossy().contains("v6"))
        );
    }
}
