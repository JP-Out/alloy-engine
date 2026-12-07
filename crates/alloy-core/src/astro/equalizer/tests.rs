use super::*;

#[test]
fn factory_presets_match_the_documented_captures() {
    let expected = [
        (
            "ASTRO",
            [
                (6, 90, 0),
                (-5, 406, 8192),
                (0, 783, 8192),
                (7, 4001, 8192),
                (7, 7001, 0),
            ],
        ),
        (
            "PRO",
            [
                (5, 95, 0),
                (-2, 406, 8192),
                (1, 783, 8192),
                (7, 3901, 2048),
                (1, 6339, 0),
            ],
        ),
        (
            "MEDIA",
            [
                (0, 95, 0),
                (-3, 406, 8192),
                (0, 783, 8192),
                (2, 3901, 6963),
                (4, 6339, 0),
            ],
        ),
        (
            "STUDIO",
            [
                (0, 95, 0),
                (0, 419, 4096),
                (0, 783, 8192),
                (5, 3499, 4096),
                (7, 6100, 0),
            ],
        ),
        (
            "A50 MOD KIT",
            [
                (-5, 200, 0),
                (-7, 325, 6963),
                (5, 2753, 8192),
                (-7, 6691, 2048),
                (5, 11002, 0),
            ],
        ),
    ];
    for (preset, (name, raw)) in factory_presets().into_iter().zip(expected) {
        assert_eq!(preset.name, name);
        assert_eq!(preset.origin, EqPresetOrigin::Factory);
        assert_eq!(
            preset.bands.as_array().map(|band| (
                band.gain_db,
                band.frequency_hz,
                band.bandwidth_raw
            )),
            raw
        );
        assert_eq!(
            EqBands::try_from(*preset.bands.as_array()),
            Ok(preset.bands)
        );
        let draft = EqPresetDraft {
            name: preset.name,
            bands: preset.bands,
        };
        assert_eq!(
            parse_astroeq(&export_astroeq(draft.clone()).unwrap()).unwrap(),
            draft
        );
    }
}

#[test]
fn band_limits_and_shape_are_enforced_at_deserialization() {
    let mut bands = *factory_presets()[0].bands.as_array();
    bands[1].gain_db = -7;
    bands[1].frequency_hz = 80;
    bands[1].bandwidth_raw = 409;
    bands[2].gain_db = 7;
    bands[2].frequency_hz = 15_000;
    bands[2].bandwidth_raw = 12_288;
    let valid = EqBands::try_from(bands).unwrap();
    for (position, invalid) in [
        (
            0,
            EqBand {
                bandwidth_raw: 1,
                ..bands[0]
            },
        ),
        (
            1,
            EqBand {
                frequency_hz: 79,
                ..bands[1]
            },
        ),
        (
            2,
            EqBand {
                frequency_hz: 15_001,
                ..bands[2]
            },
        ),
        (
            1,
            EqBand {
                bandwidth_raw: 408,
                ..bands[1]
            },
        ),
        (
            2,
            EqBand {
                bandwidth_raw: 12_289,
                ..bands[2]
            },
        ),
        (
            1,
            EqBand {
                gain_db: -8,
                ..bands[1]
            },
        ),
        (
            2,
            EqBand {
                gain_db: 8,
                ..bands[2]
            },
        ),
        (
            2,
            EqBand {
                index: 2,
                ..bands[2]
            },
        ),
        (
            4,
            EqBand {
                kind: EqFilterKind::Peaking,
                ..bands[4]
            },
        ),
    ] {
        let mut bad = bands;
        bad[position] = invalid;
        assert!(serde_json::from_value::<EqBands>(serde_json::json!(bad)).is_err());
    }
    let encoded = serde_json::to_value(valid).unwrap();
    assert_eq!(serde_json::from_value::<EqBands>(encoded).unwrap(), valid);
    assert!(serde_json::from_value::<EqBands>(serde_json::json!(&bands[..4])).is_err());
}

#[test]
fn astroeq_preserves_every_representable_q12_width() {
    let mut bands = *factory_presets()[0].bands.as_array();
    for width in 409..=12_288 {
        bands[1].bandwidth_raw = width;
        let draft = EqPresetDraft {
            name: "Áudio = 100% #1".to_owned(),
            bands: EqBands::try_from(bands).unwrap(),
        };
        let text = export_astroeq(draft.clone()).unwrap();
        assert_eq!(parse_astroeq(&text).unwrap(), draft);
    }
}

#[test]
fn astroeq_accepts_documented_ini_and_rejects_invalid_formats() {
    let preset = &factory_presets()[0];
    let base = export_astroeq(EqPresetDraft {
        name: preset.name.clone(),
        bands: preset.bands,
    })
    .unwrap()
    .replace("\r\n", "\n");
    let compatible = base
        .replace("Eq_Bandwidth_2=2", "eq_bandwidth_2=0.10")
        .replace("Eq_Band_1=6", "Eq_Band_1=6.0");
    let parsed = parse_astroeq(&format!("\u{feff}; preset\n{compatible}")).unwrap();
    assert_eq!(parsed.bands.as_array()[1].bandwidth_raw, 409);
    for (find, replacement) in [
        ("Name=ASTRO", "Name="),
        ("Name=ASTRO", "Name=x\nGeneration=5"),
        ("Eq_Band_1=6", "Eq_Band_1=NaN"),
        ("Eq_Band_1=6", "Eq_Band_1=8"),
        ("Eq_Band_1=6", "Eq_Band_1=6.2"),
        ("Eq_Band_1=6", "Eq_Band_1=6\neq_band_1=6"),
        ("Eq_Freq_Band_1=90", "Eq_Freq_Band_1=inf"),
        ("Eq_Freq_Band_1=90", "Eq_Freq_Band_1=15001"),
        ("Eq_Bandwidth_2=2", "Eq_Bandwidth_2=2,0"),
        ("Eq_Bandwidth_2=2", "Eq_Bandwidth_2=0.09"),
        ("Eq_Bandwidth_2=2", "Eq_Bandwidth_2=3.1"),
        ("Eq_Bandwidth_2=2", "Eq_Bandwidth_1=2\nEq_Bandwidth_2=2"),
        ("Eq_Bandwidth_2=2", ""),
        ("[Eq_Bands]", "[Eq_Bands]\n[Eq_Bands]"),
    ] {
        assert!(
            parse_astroeq(&base.replace(find, replacement)).is_err(),
            "{replacement}"
        );
    }
    assert!(parse_astroeq(&" ".repeat(16_385)).is_err());
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-7,
        "{actual} versus {expected}"
    );
}

#[test]
fn visual_model_is_flat_at_zero_and_log_spaced() {
    let flat = fixture(
        [0; 5],
        [80, 100, 1000, 5000, 15_000],
        [0, 409, 6963, 12_288, 0],
    );
    let points = calculate_response(EqResponseRequest {
        bands: flat,
        sample_count: 4,
    })
    .unwrap();
    for (point, expected) in points.iter().zip([20.0, 200.0, 2000.0, 20_000.0]) {
        assert_close(point.frequency_hz, expected);
        assert_eq!(point.calculated_gain_db, 0.0);
    }
    assert!(
        calculate_response(EqResponseRequest {
            bands: flat,
            sample_count: 1
        })
        .is_err()
    );
}

#[test]
fn visual_model_combines_shelves_and_peaks_without_clipping() {
    // Sample 2 is 200 Hz: both shelves are at their half-gain points and the
    // two enabled peaking filters are at full gain.
    let widths = [0, 409, 6963, 12_288, 0];
    let combined = fixture([6, 7, 5, 0, -2], [200; 5], widths);
    let response = |bands| {
        calculate_response(EqResponseRequest {
            bands,
            sample_count: 4,
        })
        .unwrap()
    };
    let points = response(combined);
    assert_close(points[1].calculated_gain_db, 14.0);
    let low = response(fixture([6, 0, 0, 0, 0], [200; 5], widths));
    let high = response(fixture([0, 0, 0, 0, -2], [200; 5], widths));
    assert_close(low[1].calculated_gain_db, 3.0);
    assert_close(high[1].calculated_gain_db, -1.0);
    assert!(low[0].calculated_gain_db > low[3].calculated_gain_db);
    assert!(high[0].calculated_gain_db > high[3].calculated_gain_db);
    for preset in factory_presets() {
        assert!(
            response(preset.bands)
                .iter()
                .all(|point| point.calculated_gain_db.is_finite())
        );
    }
}
