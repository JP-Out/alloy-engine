use std::collections::HashSet;

use alloy_core::{
    CommandError, DeviceId, ErrorCode,
    settings::{
        DiagnosticEntry, GlobalSettings, ImportAssociation, LocalDevicePreference,
        PortableException, SessionRoute, SettingsSnapshot, SettingsUpdate, preview_import,
        validated_name,
    },
};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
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

fn get_devices(connection: &Connection) -> Result<Vec<LocalDevicePreference>, CommandError> {
    let mut statement = connection
        .prepare(
            "SELECT i.id, p.custom_display_name, p.battery_json, p.keyboard_json, a.last_access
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

    pub fn rename_device(
        &mut self,
        id: &DeviceId,
        name: Option<&str>,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        let name = name.map(validated_name).transpose()?;
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        prepare_device(&transaction, id)?;
        transaction
            .execute(
                "UPDATE device_preferences SET custom_display_name = ?1 WHERE id = ?2",
                (name, id.as_str()),
            )
            .map_err(storage_error)?;
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn set_device_battery(
        &mut self,
        id: &DeviceId,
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
        prepare_device(&transaction, id)?;
        transaction
            .execute(
                "UPDATE device_preferences SET battery_json = ?1 WHERE id = ?2",
                (json!(battery).to_string(), id.as_str()),
            )
            .map_err(storage_error)?;
        write_global(&transaction, &global, revision)?;
        let result = snapshot(&transaction)?;
        transaction.commit().map_err(storage_error)?;
        Ok(result)
    }

    pub fn set_device_keyboard(
        &mut self,
        id: &DeviceId,
        keyboard: alloy_core::settings::KeyboardPreference,
        revision: u32,
    ) -> Result<SettingsSnapshot, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let global = check_revision(&transaction, revision)?;
        prepare_device(&transaction, id)?;
        transaction
            .execute(
                "UPDATE device_preferences SET keyboard_json = ?1 WHERE id = ?2",
                (json!(keyboard).to_string(), id.as_str()),
            )
            .map_err(storage_error)?;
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
            });
        let exceptions: Vec<_> = defaults
            .enumerate()
            .map(|(index, device)| PortableException {
                reference: format!("unit-{}", index + 1),
                custom_name: device.custom_name.map(Value::String),
                battery: (device.battery != Default::default()).then_some(device.battery),
                keyboard: (device.keyboard != Default::default()).then_some(device.keyboard),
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

    pub fn reset_settings(
        &mut self,
        revision: u32,
        identities: &[&str],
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
    use crate::persistence::{DATABASE_NAME, HOME_VIEW_SCHEMA, INITIAL_SCHEMA};
    use alloy_core::{
        Theme,
        settings::{BatteryPreference, DevicePage, KeyboardPreference, Language},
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
            layout: KeyboardLayout::Abnt2,
            format: KeyboardFormat::FullSize,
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
            .reset_settings(3, crate::simulation::IDENTITIES)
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
        store.reset_settings(settings.revision, &[]).unwrap();
        drop(store);
        let reopened = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(
            reopened.settings().unwrap().devices[0]
                .custom_name
                .as_deref(),
            Some("Demo")
        );
    }
}
