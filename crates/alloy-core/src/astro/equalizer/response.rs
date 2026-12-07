use std::f64::consts::TAU;

use serde::Serialize;
use ts_rs::TS;

use super::{EqBand, EqFilterKind, EqResponseRequest, Q12_SCALE};
use crate::{CommandError, ErrorCode};

const SAMPLE_RATE_HZ: f64 = 48_000.0;

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EqResponsePoint {
    pub frequency_hz: f64,
    pub calculated_gain_db: f64,
}

/// Visual model from the Audio EQ Cookbook. It does not measure or process audio.
pub fn calculate_response(
    request: EqResponseRequest,
) -> Result<Vec<EqResponsePoint>, CommandError> {
    if !(2..=2048).contains(&request.sample_count) {
        return Err(ErrorCode::InvalidValue.into());
    }
    let filters: Vec<_> = request
        .bands
        .as_array()
        .iter()
        .filter(|band| band.gain_db != 0)
        .map(Biquad::from_band)
        .collect();

    Ok((0..request.sample_count)
        .map(|index| {
            let fraction = f64::from(index) / f64::from(request.sample_count - 1);
            let frequency_hz = 20.0 * 1000.0_f64.powf(fraction);
            let omega = TAU * frequency_hz / SAMPLE_RATE_HZ;
            let first = omega.sin_cos();
            let second = (2.0 * omega).sin_cos();
            EqResponsePoint {
                frequency_hz,
                calculated_gain_db: filters
                    .iter()
                    .map(|filter| filter.magnitude_db(first, second))
                    .sum(),
            }
        })
        .collect())
}

struct Biquad {
    numerator: [f64; 3],
    denominator: [f64; 3],
}

impl Biquad {
    fn from_band(band: &EqBand) -> Self {
        let (sin, cos) = (TAU * f64::from(band.frequency_hz) / SAMPLE_RATE_HZ).sin_cos();
        let amplitude = 10.0_f64.powf(f64::from(band.gain_db) / 40.0);
        if band.kind == EqFilterKind::Peaking {
            let q = f64::from(band.bandwidth_raw) / f64::from(Q12_SCALE);
            let alpha = sin / (2.0 * q);
            return Self {
                numerator: [1.0 + alpha * amplitude, -2.0 * cos, 1.0 - alpha * amplitude],
                denominator: [1.0 + alpha / amplitude, -2.0 * cos, 1.0 - alpha / amplitude],
            };
        }

        // The model uses shelf slope S = 1, so 2 * sqrt(A) * alpha = sin(omega) * sqrt(2A).
        let slope = sin * (2.0 * amplitude).sqrt();
        let plus = amplitude + 1.0;
        let minus = amplitude - 1.0;
        let sign = if band.kind == EqFilterKind::LowShelf {
            1.0
        } else {
            -1.0
        };
        let b = plus - sign * minus * cos;
        let a = plus + sign * minus * cos;
        Self {
            numerator: [
                amplitude * (b + slope),
                2.0 * sign * amplitude * (minus - sign * plus * cos),
                amplitude * (b - slope),
            ],
            denominator: [
                a + slope,
                -2.0 * sign * (minus + sign * plus * cos),
                a - slope,
            ],
        }
    }

    fn magnitude_db(&self, (sin, cos): (f64, f64), (sin2, cos2): (f64, f64)) -> f64 {
        let power = |[zero, one, two]: [f64; 3]| {
            (zero + one * cos + two * cos2).powi(2) + (one * sin + two * sin2).powi(2)
        };
        10.0 * (power(self.numerator) / power(self.denominator)).log10()
    }
}
