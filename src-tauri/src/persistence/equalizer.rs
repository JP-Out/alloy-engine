use alloy_core::{
    CommandError, ErrorCode,
    astro::equalizer::{
        EqBand, EqBands, EqPreset, EqPresetDraft, EqPresetKey, EqPresetOrigin,
        PRESET_SCHEMA_VERSION, factory_presets,
    },
    settings::{PreferenceOwner, validated_name},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use super::{PreferenceStore, settings::model_key, storage_error};

fn slot_owner(owner: &PreferenceOwner) -> Result<String, CommandError> {
    Ok(match owner {
        PreferenceOwner::Unit(id) => format!("unit:{}", id.as_str()),
        PreferenceOwner::Model(model) => format!("model:{}", model_key(*model)?),
    })
}

impl PreferenceStore {
    /// Names given in the Alloy to the headset slots. They never reach the device.
    pub fn eq_slot_names(
        &self,
        owner: &PreferenceOwner,
    ) -> Result<[Option<String>; 3], CommandError> {
        let mut statement = self
            .0
            .prepare("SELECT slot, name FROM eq_slot_names WHERE owner = ?1")
            .map_err(storage_error)?;
        let rows = statement
            .query_map([slot_owner(owner)?], |row| {
                Ok((row.get::<_, u8>(0)?, row.get(1)?))
            })
            .map_err(storage_error)?;
        let mut names = [const { None }; 3];
        for row in rows {
            let (slot, name) = row.map_err(storage_error)?;
            if let Some(entry) = names.get_mut(usize::from(slot).wrapping_sub(1)) {
                *entry = Some(name);
            }
        }
        Ok(names)
    }

    /// Without a name, the slot shows again the one read from the headset.
    pub fn eq_rename_slot(
        &mut self,
        owner: &PreferenceOwner,
        slot: u8,
        name: Option<&str>,
    ) -> Result<[Option<String>; 3], CommandError> {
        if !(1..=3).contains(&slot) {
            return Err(ErrorCode::InvalidValue.into());
        }
        let key = slot_owner(owner)?;
        match name.map(validated_name).transpose()? {
            Some(name) => self.0.execute(
                "INSERT INTO eq_slot_names (owner, slot, name) VALUES (?1, ?2, ?3)
                 ON CONFLICT (owner, slot) DO UPDATE SET name = excluded.name",
                (key, slot, name),
            ),
            None => self.0.execute(
                "DELETE FROM eq_slot_names WHERE owner = ?1 AND slot = ?2",
                (key, slot),
            ),
        }
        .map_err(storage_error)?;
        self.eq_slot_names(owner)
    }

    pub fn eq_presets(&mut self) -> Result<Vec<EqPreset>, CommandError> {
        let transaction = self.0.transaction().map_err(storage_error)?;
        let mut presets = Vec::from(factory_presets());
        {
            let mut statement = transaction
                .prepare("SELECT id FROM eq_presets ORDER BY created_at, id")
                .map_err(storage_error)?;
            let ids = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(storage_error)?;
            for id in ids {
                presets.push(read_custom(&transaction, &id.map_err(storage_error)?)?);
            }
        }
        transaction.commit().map_err(storage_error)?;
        Ok(presets)
    }

    pub fn eq_create(&mut self, draft: EqPresetDraft) -> Result<EqPreset, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let preset = insert_preset(&transaction, draft.validated()?)?;
        transaction.commit().map_err(storage_error)?;
        Ok(preset)
    }

    pub fn eq_edit(&mut self, key: EqPresetKey, bands: EqBands) -> Result<EqPreset, CommandError> {
        self.eq_update(key, |preset| {
            preset.bands = bands;
            Ok(())
        })
    }

    pub fn eq_rename(&mut self, key: EqPresetKey, name: &str) -> Result<EqPreset, CommandError> {
        self.eq_update(key, |preset| {
            preset.name = validated_name(name)?;
            Ok(())
        })
    }

    fn eq_update(
        &mut self,
        key: EqPresetKey,
        update: impl FnOnce(&mut EqPreset) -> Result<(), CommandError>,
    ) -> Result<EqPreset, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let previous = read_at_revision(&transaction, &key, false)?;
        let mut preset = previous.clone();
        update(&mut preset)?;
        if preset == previous {
            return Ok(preset);
        }
        preset.revision = preset
            .revision
            .checked_add(1)
            .ok_or(ErrorCode::StorageFailure)?;
        transaction
            .execute(
                "UPDATE eq_presets SET name = ?2, revision = ?3,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
                (&preset.id, &preset.name, preset.revision),
            )
            .map_err(storage_error)?;
        if preset.bands != previous.bands {
            transaction
                .execute("DELETE FROM eq_bands WHERE preset_id = ?1", [&preset.id])
                .map_err(storage_error)?;
            insert_bands(&transaction, &preset)?;
        }
        transaction.commit().map_err(storage_error)?;
        Ok(preset)
    }

    pub fn eq_duplicate(&mut self, key: EqPresetKey, name: &str) -> Result<EqPreset, CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let source = read_at_revision(&transaction, &key, true)?;
        let preset = insert_preset(
            &transaction,
            EqPresetDraft {
                name: validated_name(name)?,
                bands: source.bands,
            },
        )?;
        transaction.commit().map_err(storage_error)?;
        Ok(preset)
    }

    pub fn eq_delete(&mut self, key: EqPresetKey) -> Result<(), CommandError> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let preset = read_at_revision(&transaction, &key, false)?;
        transaction
            .execute("DELETE FROM eq_presets WHERE id = ?1", [&preset.id])
            .map_err(storage_error)?;
        transaction.commit().map_err(storage_error)
    }

    pub fn eq_get(&mut self, key: EqPresetKey) -> Result<EqPreset, CommandError> {
        let transaction = self.0.transaction().map_err(storage_error)?;
        let preset = read_at_revision(&transaction, &key, true)?;
        transaction.commit().map_err(storage_error)?;
        Ok(preset)
    }
}

fn read_at_revision(
    connection: &Connection,
    key: &EqPresetKey,
    allow_factory: bool,
) -> Result<EqPreset, CommandError> {
    let preset = if key.id.starts_with("factory-") {
        if !allow_factory {
            return Err(ErrorCode::InvalidValue.into());
        }
        factory_presets()
            .into_iter()
            .find(|item| item.id == key.id)
            .ok_or(ErrorCode::InvalidValue)?
    } else {
        if key.id.len() != 36 || Uuid::parse_str(&key.id).is_err() {
            return Err(ErrorCode::InvalidValue.into());
        }
        read_custom(connection, &key.id)?
    };
    if preset.revision != key.expected_revision {
        return Err(ErrorCode::StaleRevision.into());
    }
    Ok(preset)
}

fn read_custom(connection: &Connection, id: &str) -> Result<EqPreset, CommandError> {
    let (name, schema_version, revision) = connection
        .query_row(
            "SELECT name, schema_version, revision FROM eq_presets WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(storage_error)?
        .ok_or(ErrorCode::InvalidValue)?;
    if schema_version != PRESET_SCHEMA_VERSION {
        return Err(ErrorCode::IncompatibleSchema.into());
    }
    let mut statement = connection
        .prepare(
            "SELECT band_index, gain_db, frequency_hz, bandwidth_raw
         FROM eq_bands WHERE preset_id = ?1 ORDER BY band_index",
        )
        .map_err(storage_error)?;
    let bands = statement
        .query_map([id], |row| {
            let index = row.get(0)?;
            Ok(EqBand {
                index,
                kind: EqBand::kind_at(index),
                gain_db: row.get(1)?,
                frequency_hz: row.get(2)?,
                bandwidth_raw: row.get(3)?,
            })
        })
        .map_err(storage_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage_error)?;
    let bands =
        EqBands::try_from(<[EqBand; 5]>::try_from(bands).map_err(|_| ErrorCode::StorageFailure)?)
            .map_err(|_| ErrorCode::StorageFailure)?;
    Ok(EqPreset {
        id: id.to_owned(),
        origin: EqPresetOrigin::Custom,
        name,
        schema_version,
        revision,
        bands,
    })
}

fn insert_preset(connection: &Connection, draft: EqPresetDraft) -> Result<EqPreset, CommandError> {
    let preset = EqPreset {
        id: Uuid::new_v4().to_string(),
        origin: EqPresetOrigin::Custom,
        name: draft.name,
        schema_version: PRESET_SCHEMA_VERSION,
        revision: 0,
        bands: draft.bands,
    };
    connection
        .execute(
            "INSERT INTO eq_presets (id, name, schema_version, revision) VALUES (?1, ?2, ?3, ?4)",
            (
                &preset.id,
                &preset.name,
                preset.schema_version,
                preset.revision,
            ),
        )
        .map_err(storage_error)?;
    insert_bands(connection, &preset)?;
    Ok(preset)
}

fn insert_bands(connection: &Connection, preset: &EqPreset) -> Result<(), CommandError> {
    let mut statement = connection
        .prepare(
            "INSERT INTO eq_bands (preset_id, band_index, gain_db, frequency_hz, bandwidth_raw)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(storage_error)?;
    for band in preset.bands.as_array() {
        statement
            .execute((
                &preset.id,
                band.index,
                band.gain_db,
                band.frequency_hz,
                band.bandwidth_raw,
            ))
            .map_err(storage_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::astro::equalizer::{export_astroeq, parse_astroeq};

    fn key(preset: &EqPreset) -> EqPresetKey {
        EqPresetKey {
            id: preset.id.clone(),
            expected_revision: preset.revision,
        }
    }

    #[test]
    fn eq_library_persists_mutations_and_rejects_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(dir.path()).unwrap();
        let mut concurrent = PreferenceStore::open(dir.path()).unwrap();
        let factory = factory_presets();
        assert_eq!(store.eq_presets().unwrap(), factory);
        let original = store
            .eq_create(EqPresetDraft {
                name: "  Pessoal  ".to_owned(),
                bands: factory[0].bands,
            })
            .unwrap();
        assert_eq!(original.name, "Pessoal");
        assert_eq!(original.origin, EqPresetOrigin::Custom);

        let updated = store.eq_edit(key(&original), factory[2].bands).unwrap();
        assert_eq!(updated.revision, 1);
        assert_eq!(
            store.eq_edit(key(&updated), updated.bands).unwrap(),
            updated
        );
        let stale = Err(ErrorCode::StaleRevision.into());
        assert_eq!(concurrent.eq_edit(key(&original), original.bands), stale);
        assert_eq!(concurrent.eq_rename(key(&original), "Stale"), stale);
        assert_eq!(concurrent.eq_duplicate(key(&original), "Stale"), stale);
        assert_eq!(concurrent.eq_get(key(&original)), stale);
        assert_eq!(
            concurrent.eq_delete(key(&original)),
            Err(ErrorCode::StaleRevision.into())
        );

        let renamed = concurrent.eq_rename(key(&updated), "Música").unwrap();
        assert_eq!(renamed.id, original.id);
        assert_eq!(renamed.revision, 2);
        let copied = store.eq_duplicate(key(&renamed), &renamed.name).unwrap();
        assert_ne!(renamed.id, copied.id);
        assert_eq!(renamed.bands, copied.bands);
        assert_eq!(copied.revision, 0);
        store.eq_delete(key(&copied)).unwrap();
        assert_eq!(
            store
                .0
                .query_row(
                    "SELECT count(*) FROM eq_bands WHERE preset_id = ?1",
                    [&copied.id],
                    |row| row.get::<_, u32>(0)
                )
                .unwrap(),
            0
        );
        assert_eq!(
            store.eq_get(key(&copied)),
            Err(ErrorCode::InvalidValue.into())
        );

        drop(store);
        drop(concurrent);
        let mut reopened = PreferenceStore::open(dir.path()).unwrap();
        assert_eq!(reopened.eq_presets().unwrap().last(), Some(&renamed));
        let text = export_astroeq(EqPresetDraft {
            name: renamed.name.clone(),
            bands: renamed.bands,
        })
        .unwrap();
        let imported = reopened.eq_create(parse_astroeq(&text).unwrap()).unwrap();
        assert_eq!(imported.name, renamed.name);
        assert_eq!(imported.bands, renamed.bands);
        assert_ne!(imported.id, renamed.id);
    }

    #[test]
    fn eq_factory_presets_are_immutable_but_can_be_duplicated() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(dir.path()).unwrap();
        let factory = factory_presets();
        for preset in &factory {
            let invalid = Err(ErrorCode::InvalidValue.into());
            assert_eq!(store.eq_rename(key(preset), "altered"), invalid);
            assert_eq!(store.eq_edit(key(preset), factory[0].bands), invalid);
            assert_eq!(
                store.eq_delete(key(preset)),
                Err(ErrorCode::InvalidValue.into())
            );
            assert_eq!(store.eq_get(key(preset)).unwrap(), *preset);
            let copy = store.eq_duplicate(key(preset), &preset.name).unwrap();
            assert_eq!(copy.bands, preset.bands);
            assert_eq!(copy.origin, EqPresetOrigin::Custom);
        }
        assert_eq!(store.eq_presets().unwrap()[..5], factory);
    }

    #[test]
    fn eq_store_rolls_back_the_entire_preset_if_a_band_fails() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(dir.path()).unwrap();
        let factory = factory_presets();
        let preset = store.eq_duplicate(key(&factory[0]), "Personal").unwrap();
        store
            .0
            .execute_batch(
                "CREATE TEMP TRIGGER reject_band BEFORE INSERT ON eq_bands WHEN NEW.band_index = 3
             BEGIN SELECT RAISE(ABORT, 'test failure'); END;",
            )
            .unwrap();
        assert_eq!(
            store.eq_edit(key(&preset), factory[2].bands),
            Err(ErrorCode::StorageFailure.into())
        );
        assert_eq!(
            store.eq_duplicate(key(&factory[2]), "Second"),
            Err(ErrorCode::StorageFailure.into())
        );
        assert_eq!(store.eq_get(key(&preset)).unwrap(), preset);
        assert_eq!(store.eq_presets().unwrap().len(), 6);
    }

    #[test]
    fn eq_migration_upgrades_schema_three_without_touching_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let connection = Connection::open(dir.path().join(super::super::DATABASE_NAME)).unwrap();
        for migration in [
            super::super::INITIAL_SCHEMA,
            super::super::HOME_VIEW_SCHEMA,
            super::super::GLOBAL_SETTINGS_SCHEMA,
        ] {
            connection.execute_batch(migration).unwrap();
        }
        connection.execute_batch(
            "UPDATE app_preferences SET theme = 'dark', revision = 17; PRAGMA user_version = 3;",
        ).unwrap();
        drop(connection);

        let mut store = PreferenceStore::open(dir.path()).unwrap();
        assert_eq!(
            store.get_theme().unwrap(),
            alloy_core::ThemePreference {
                theme: alloy_core::Theme::Dark,
                revision: 17,
            }
        );
        assert_eq!(store.eq_presets().unwrap(), factory_presets());
        assert_eq!(
            store
                .0
                .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
                .unwrap(),
            crate::persistence::SCHEMA_VERSION
        );
    }

    #[test]
    fn slot_names_belong_to_their_owner_and_survive_reopening() {
        use alloy_core::{DeviceId, DeviceModel};
        let directory = tempfile::tempdir().unwrap();
        let mut store = PreferenceStore::open(directory.path()).unwrap();
        let model = PreferenceOwner::Model(DeviceModel::AstroA50Gen4PcXbox);
        let unit = PreferenceOwner::Unit(DeviceId::from_verified_key("unit").unwrap());
        store.eq_rename_slot(&model, 3, Some("  Jogos ")).unwrap();
        store.eq_rename_slot(&unit, 1, Some("Outro")).unwrap();
        assert!(store.eq_rename_slot(&model, 1, Some("  ")).is_err());
        assert!(store.eq_rename_slot(&model, 0, Some("X")).is_err());
        assert!(store.eq_rename_slot(&model, 4, None).is_err());
        drop(store);

        let mut store = PreferenceStore::open(directory.path()).unwrap();
        assert_eq!(
            store.eq_slot_names(&model).unwrap(),
            [None, None, Some("Jogos".into())]
        );
        assert_eq!(
            store.eq_rename_slot(&model, 3, Some("Filmes")).unwrap()[2].as_deref(),
            Some("Filmes")
        );
        // Each mode restores only what is its own.
        store.reset_settings(0, &["unit"], false).unwrap();
        assert_eq!(store.eq_slot_names(&unit).unwrap(), [None, None, None]);
        assert!(store.eq_slot_names(&model).unwrap()[2].is_some());
        assert_eq!(
            store.eq_rename_slot(&model, 3, None).unwrap(),
            [None, None, None]
        );
        store.eq_rename_slot(&model, 2, Some("X")).unwrap();
        store.reset_settings(1, &[], true).unwrap();
        assert_eq!(store.eq_slot_names(&model).unwrap(), [None, None, None]);
    }
}
