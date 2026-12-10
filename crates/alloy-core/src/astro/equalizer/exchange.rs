use std::fmt::Write;

use super::{EqBand, EqBands, EqPresetDraft, Q12_SCALE};
use crate::{CommandError, ErrorCode};

pub const ASTROEQ_MAX_BYTES: usize = 16 * 1024;

enum Section {
    General,
    Bands,
}

pub fn parse_astroeq(text: &str) -> Result<EqPresetDraft, CommandError> {
    if text.len() > ASTROEQ_MAX_BYTES {
        return Err(ErrorCode::InvalidValue.into());
    }
    parse(text).ok_or_else(|| ErrorCode::InvalidValue.into())
}

fn parse(text: &str) -> Option<EqPresetDraft> {
    let mut section = None;
    let mut seen_general = false;
    let mut seen_bands = false;
    let mut name = None;
    let mut gains = [None; 5];
    let mut frequencies = [None; 5];
    let mut widths = [Some(0), None, None, None, Some(0)];
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);

    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with([';', '#']) {
            continue;
        }
        if line.eq_ignore_ascii_case("[General]") && !seen_general {
            seen_general = true;
            section = Some(Section::General);
            continue;
        }
        if line.eq_ignore_ascii_case("[Eq_Bands]") && !seen_bands {
            seen_bands = true;
            section = Some(Section::Bands);
            continue;
        }

        let (key, value) = line.split_once('=')?;
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match section {
            Some(Section::General) if key == "name" && name.is_none() => {
                name = Some(value.to_owned());
            }
            Some(Section::Bands) => {
                let (field, index) = key.rsplit_once('_')?;
                let position = match index {
                    "1" => 0,
                    "2" => 1,
                    "3" => 2,
                    "4" => 3,
                    "5" => 4,
                    _ => return None,
                };
                let number: f64 = value.parse().ok()?;
                match field {
                    "eq_band"
                        if gains[position].is_none()
                            && (-7.0..=7.0).contains(&number)
                            && number.fract() == 0.0 =>
                    {
                        gains[position] = Some(number as i8);
                    }
                    "eq_freq_band"
                        if frequencies[position].is_none()
                            && (80.0..=15_000.0).contains(&number)
                            && number.fract() == 0.0 =>
                    {
                        frequencies[position] = Some(number as u16);
                    }
                    "eq_bandwidth"
                        if widths[position].is_none()
                            && (409.0 / f64::from(Q12_SCALE)..=3.0).contains(&number) =>
                    {
                        // The Alloy Gen 4 domain reserves the documented minimum for raw 409.
                        let raw = if number <= 0.10 {
                            409
                        } else {
                            (number * f64::from(Q12_SCALE)).round_ties_even() as u16
                        };
                        widths[position] = Some(raw);
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    let mut bands = Vec::with_capacity(5);
    for position in 0..5 {
        let index = (position + 1) as u8;
        bands.push(EqBand {
            index,
            kind: EqBand::kind_at(index),
            gain_db: gains[position]?,
            frequency_hz: frequencies[position]?,
            bandwidth_raw: widths[position]?,
        });
    }
    EqPresetDraft {
        name: name?,
        bands: EqBands::try_from(<[EqBand; 5]>::try_from(bands).ok()?).ok()?,
    }
    .validated()
    .ok()
}

pub fn export_astroeq(draft: EqPresetDraft) -> Result<String, CommandError> {
    let draft = draft.validated()?;
    let mut text = format!("[General]\r\nName={}\r\n\r\n[Eq_Bands]\r\n", draft.name);
    let bands = draft.bands.as_array();
    for band in bands {
        write!(text, "Eq_Band_{}={}\r\n", band.index, band.gain_db).unwrap();
    }
    for band in bands {
        write!(
            text,
            "Eq_Freq_Band_{}={}\r\n",
            band.index, band.frequency_hz
        )
        .unwrap();
    }
    for band in &bands[1..4] {
        let raw = u64::from(band.bandwidth_raw);
        // 0.1 is the Command Center minimum and quantizes to 409.
        let width = if raw == 409 {
            "0.1".to_owned()
        } else {
            let scale = u64::from(Q12_SCALE);
            let fraction = (raw % scale) * (1_000_000_000_000 / scale);
            format!("{}.{fraction:012}", raw / scale)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        };
        write!(text, "Eq_Bandwidth_{}={width}\r\n", band.index).unwrap();
    }
    Ok(text)
}
