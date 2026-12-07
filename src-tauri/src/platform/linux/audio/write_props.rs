//! The sole representation of ASTRO audio effects at the SPA boundary.

use std::io::Cursor;

use alloy_core::astro::audio::{RouteReading, same_gains, valid_channels};
use pipewire::spa::{
    pod::{Object, Pod, Property, Value, ValueArray, serialize::PodSerializer},
    sys,
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Effect {
    Gains(Vec<f64>),
    MicMute(bool),
}

impl Effect {
    pub(super) fn encode(&self, original: &RouteReading) -> Option<Vec<u8>> {
        let property = match self {
            Self::Gains(gains)
                if gains.len() == original.gains.len()
                    && valid_channels(gains)
                    && gains.iter().all(|v| *v <= f64::from(f32::MAX)) =>
            {
                Property::new(
                    sys::SPA_PROP_channelVolumes,
                    Value::ValueArray(ValueArray::Float(
                        gains.iter().map(|gain| *gain as f32).collect(),
                    )),
                )
            }
            Self::Gains(_) => return None,
            Self::MicMute(value) => Property::new(sys::SPA_PROP_mute, Value::Bool(*value)),
        };
        let object = Value::Object(Object {
            type_: sys::SPA_TYPE_OBJECT_Props,
            id: sys::SPA_PARAM_Props,
            properties: vec![property],
        });
        let (data, _) = PodSerializer::serialize(Cursor::new(Vec::new()), &object).ok()?;
        let data = data.into_inner();
        Pod::from_bytes(&data)?;
        Some(data)
    }

    pub(super) fn confirmed(&self, original: &RouteReading, readback: &RouteReading) -> bool {
        if readback.instance != original.instance {
            return false;
        }
        match self {
            Self::Gains(gains) => {
                readback.muted == original.muted && same_gains(&readback.gains, gains)
            }
            Self::MicMute(muted) => {
                readback.muted == *muted && same_gains(&readback.gains, &original.gains)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pipewire::spa::utils::Id;

    #[test]
    fn props_only_include_the_requested_field_and_reject_a_different_readback() {
        let original = RouteReading {
            instance: 12,
            revision: 1,
            gains: vec![0.6, 0.8],
            muted: true,
        };
        let volume = Effect::Gains(vec![0.45, 0.6]);
        let gain_bytes = volume.encode(&original).unwrap();
        let props = Pod::from_bytes(&gain_bytes).unwrap().as_object().unwrap();
        assert!(props.find_prop(Id(sys::SPA_PROP_channelVolumes)).is_some());
        assert!(props.find_prop(Id(sys::SPA_PROP_mute)).is_none());
        let mic_bytes = Effect::MicMute(false).encode(&original).unwrap();
        let props = Pod::from_bytes(&mic_bytes).unwrap().as_object().unwrap();
        assert!(props.find_prop(Id(sys::SPA_PROP_mute)).is_some());
        assert!(props.find_prop(Id(sys::SPA_PROP_channelVolumes)).is_none());
        assert!(Effect::Gains(vec![0.4]).encode(&original).is_none());
        assert!(
            Effect::Gains(vec![0.4, f64::NAN])
                .encode(&original)
                .is_none()
        );
        let received = RouteReading {
            gains: vec![0.45, 0.6],
            revision: 2,
            ..original.clone()
        };
        assert!(volume.confirmed(&original, &received));
        assert!(!volume.confirmed(
            &original,
            &RouteReading {
                instance: 13,
                ..received.clone()
            }
        ));
        assert!(!volume.confirmed(
            &original,
            &RouteReading {
                muted: false,
                ..received
            }
        ));
    }
}
