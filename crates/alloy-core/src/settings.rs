use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    CommandError, DeviceId, DeviceModel, DeviceSnapshot, ErrorCode, HomeView, Recognition, Theme,
};

macro_rules! options {
    ($name:ident { $default:ident $(, $other:ident)* }) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { #[default] $default $(, $other)* }
    };
}

options!(Language {
    System,
    Portuguese,
    English
});
options!(CloseAction { Quit, Tray });
// No longer offered or applied (REF-073). It stays so that databases and exported
// files, including those the previous version reads, keep their format.
options!(WindowControls {
    Automatic,
    AlwaysShow,
    Hide
});
options!(DeviceOrder {
    NameAsc,
    NameDesc,
    Category,
    LastAccess,
    Custom
});
options!(KeyboardLayout { Abnt2, Ansi, Iso });
options!(KeyboardFormat {
    FullSize,
    Tkl,
    Percent75,
    Percent65,
    Percent60
});
options!(PreviewRate {
    Balanced,
    Economy,
    High
});
options!(DevicePage {
    Controls,
    Equalizer,
    Lighting,
    Settings
});

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlobalSettings {
    pub theme: Theme,
    pub language: Language,
    pub autostart: bool,
    pub start_minimized: bool,
    pub close_action: CloseAction,
    pub restore_view: bool,
    pub default_home_view: HomeView,
    pub animations: bool,
    pub window_controls: WindowControls,
    pub detect_devices: bool,
    pub show_disconnected: bool,
    pub show_unsupported: bool,
    pub device_order: DeviceOrder,
    pub detect_keyboard: bool,
    pub keyboard_layout: KeyboardLayout,
    pub keyboard_format: KeyboardFormat,
    pub animate_rgb: bool,
    pub preview_rate: PreviewRate,
    pub alert_battery: bool,
    pub battery_threshold: u8,
    pub alert_connection: bool,
    pub alert_communication: bool,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            language: Language::System,
            autostart: false,
            start_minimized: false,
            close_action: CloseAction::Quit,
            restore_view: true,
            default_home_view: HomeView::Grid,
            animations: true,
            window_controls: WindowControls::Automatic,
            detect_devices: true,
            show_disconnected: false,
            show_unsupported: false,
            device_order: DeviceOrder::NameAsc,
            detect_keyboard: true,
            keyboard_layout: KeyboardLayout::Abnt2,
            keyboard_format: KeyboardFormat::FullSize,
            animate_rgb: true,
            preview_rate: PreviewRate::Balanced,
            alert_battery: false,
            battery_threshold: 20,
            alert_connection: false,
            alert_communication: true,
        }
    }
}

impl GlobalSettings {
    pub fn patched(&self, patch: &Map<String, Value>) -> Result<Self, CommandError> {
        let mut value = json!(self);
        let fields = value
            .as_object_mut()
            .expect("preferências serializam como objeto");
        fields.extend(patch.clone());
        let next: Self = crate::decode_request(value)?;
        valid_threshold(next.battery_threshold)?;
        Ok(next)
    }
}

pub fn valid_threshold(value: u8) -> Result<u8, CommandError> {
    if (5..=50).contains(&value) && value.is_multiple_of(5) {
        Ok(value)
    } else {
        Err(ErrorCode::InvalidValue.into())
    }
}

pub fn validated_name(value: &str) -> Result<String, CommandError> {
    let trimmed = value.trim();
    if value.len() > 4096
        || trimmed.is_empty()
        || trimmed.graphemes(true).take(65).count() > 64
        || trimmed
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(ErrorCode::InvalidValue.into());
    }
    Ok(trimmed.to_owned())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "mode", content = "threshold", rename_all = "snake_case")]
pub enum BatteryPreference {
    #[default]
    Global,
    Custom(u8),
    Disabled,
}

impl BatteryPreference {
    pub fn threshold(self, global: &GlobalSettings) -> Option<u8> {
        if !global.alert_battery {
            return None;
        }
        match self {
            Self::Global => Some(global.battery_threshold),
            Self::Custom(value) => valid_threshold(value).ok(),
            Self::Disabled => None,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryEpisode {
    latched: bool,
    notified_threshold: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct BatterySample {
    pub recent: bool,
    pub connected: bool,
    pub charging: Option<bool>,
    pub percent: Option<u8>,
}

impl BatteryEpisode {
    pub fn eligible(&mut self, sample: BatterySample, threshold: Option<u8>) -> bool {
        if !sample.recent || !sample.connected {
            return false;
        }
        if sample.charging == Some(true) {
            self.latched = false;
            return false;
        }
        let (Some(false), Some(percent)) = (sample.charging, sample.percent) else {
            return false;
        };
        if percent > 100 {
            return false;
        }
        if self.recovers(percent) {
            self.latched = false;
        }
        !self.latched && threshold.is_some_and(|limit| percent <= limit)
    }

    /// This percentage would end an episode already announced.
    pub fn recovers(&self, percent: u8) -> bool {
        self.latched && percent >= self.notified_threshold.saturating_add(5)
    }

    pub fn accepted(&mut self, threshold: u8) {
        self.latched = true;
        self.notified_threshold = threshold;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum KeyboardPreference {
    #[default]
    Global,
    Custom {
        layout: KeyboardLayout,
        format: KeyboardFormat,
    },
}

impl KeyboardPreference {
    pub fn effective(
        self,
        global: &GlobalSettings,
        detected_layout: Option<KeyboardLayout>,
        detected_format: Option<KeyboardFormat>,
    ) -> (KeyboardLayout, KeyboardFormat) {
        match self {
            Self::Custom { layout, format } => (layout, format),
            Self::Global if global.detect_keyboard => (
                detected_layout.unwrap_or(global.keyboard_layout),
                detected_format.unwrap_or(global.keyboard_format),
            ),
            Self::Global => (global.keyboard_layout, global.keyboard_format),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionRoute {
    Home,
    Device { id: DeviceId, view: DevicePage },
}

/// Acabamento dos desenhos Alloy Core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    Teal,
    Green,
    Black,
    White,
    Blue,
    Red,
    Yellow,
}

/// Desenho escolhido para representar o periférico (REF-065). Só apresentação:
/// `wireless`, `microphone` e `numpad` descrevem o desenho, nunca o aparelho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DeviceAppearance {
    Headset {
        finish: Finish,
        wireless: bool,
        microphone: bool,
    },
    Mouse {
        finish: Finish,
        wireless: bool,
    },
    Keyboard {
        finish: Finish,
        wireless: bool,
        numpad: bool,
    },
}

impl DeviceAppearance {
    /// O desenho é da categoria do modelo.
    pub fn fits(self, model: DeviceModel) -> bool {
        matches!(
            (self, model),
            (Self::Headset { .. }, DeviceModel::AstroA50Gen4PcXbox)
                | (Self::Mouse { .. }, DeviceModel::LogitechSuperlight2Dex)
                | (Self::Keyboard { .. }, DeviceModel::RedragonVataProAbnt2)
        )
    }
}

/// Imagem do usuário para o periférico (REF-066). `id` identifica a cópia do
/// Alloy; o arquivo original e o caminho dele não são guardados. Um campo novo
/// é ignorado, sem invalidar as preferências.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DevicePicture {
    pub id: String,
    /// Nome do arquivo escolhido, sem o caminho.
    pub name: String,
    /// Em uso no lugar do desenho; senão, só continua guardada.
    pub active: bool,
    /// Ausente nas imagens guardadas antes da REF-067.
    #[serde(default)]
    pub framing: PictureFraming,
}

/// Enquadramento da imagem no recorte (REF-067). São números, não uma
/// imagem recortada: servem a qualquer tamanho e podem ser refeitos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PictureFraming {
    /// Em porcentagem; em 100, a imagem inteira cabe no recorte.
    pub scale: u16,
    /// Graus no sentido horário, em torno do centro da imagem.
    pub rotation: i16,
    /// Distância entre os centros, em milésimos do lado maior do recorte.
    pub x: i16,
    pub y: i16,
}

impl Default for PictureFraming {
    fn default() -> Self {
        Self {
            scale: 100,
            rotation: 0,
            x: 0,
            y: 0,
        }
    }
}

impl PictureFraming {
    /// Com a escala máxima, a diagonal do quadrado limita a posição. A
    /// interface aplica o limite exato, que depende da proporção da imagem.
    const REACH: i16 = 1415;

    pub fn is_valid(self) -> bool {
        let reach = -Self::REACH..=Self::REACH;
        (50..=200).contains(&self.scale)
            && (-180..=180).contains(&self.rotation)
            && reach.contains(&self.x)
            && reach.contains(&self.y)
    }
}

/// Motivo para não aceitar o arquivo escolhido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DevicePictureRefusal {
    /// O conteúdo não é PNG, JPEG nem WebP, seja qual for a extensão.
    Format,
    /// Passa do limite de bytes ou de pixels.
    TooLarge,
    /// O arquivo não abre, está incompleto ou corrompido.
    Unreadable,
    /// Mais de um arquivo solto de uma vez.
    Multiple,
}

/// Andamento da escolha de uma imagem. A interface nunca recebe o caminho.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DevicePictureEvent {
    /// Um arquivo passa sobre a janela.
    Over,
    Leave,
    Importing,
    Imported {
        id: String,
        name: String,
    },
    Refused {
        reason: DevicePictureRefusal,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LocalDevicePreference {
    pub id: DeviceId,
    /// Onde a preferência está guardada: na unidade ou no modelo.
    pub scope: PreferenceScope,
    pub custom_name: Option<String>,
    #[ts(type = "number | null")]
    pub last_access: Option<u64>,
    pub battery: BatteryPreference,
    pub keyboard: KeyboardPreference,
    /// Destacar na prévia a tecla pressionada (REF-043). Só a escolha é guardada.
    pub highlight_keys: bool,
    /// Desenho escolhido; `None` é o padrão inicial do modelo.
    pub appearance: Option<DeviceAppearance>,
    /// Imagem do usuário, em uso ou só guardada.
    pub picture: Option<DevicePicture>,
}

/// Escopo das preferências de apresentação (nome, bateria, teclado). Unidade
/// com identidade persistente guarda as suas; unidade de modelo reconhecido que
/// não informa identificador único usa as do modelo, sem presumir identidade
/// física. Unidades idênticas sem identificador compartilham as do modelo.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PreferenceScope {
    #[default]
    Unit,
    Model,
}

/// Dono resolvido das preferências de um dispositivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreferenceOwner {
    Unit(DeviceId),
    Model(DeviceModel),
}

impl PreferenceOwner {
    /// Ponto único de decisão. Sem reconhecimento válido de um modelo do
    /// catálogo, nenhuma preferência, mesmo com identidade persistente; com
    /// ele, identidade persistente → unidade, sem identidade → modelo.
    pub fn of(device: &DeviceSnapshot) -> Option<Self> {
        if !device.model.supports_preferences(false, false)
            || device.recognition != Recognition::Recognized
        {
            return None;
        }
        Some(if device.persistent_identity {
            Self::Unit(device.id.clone())
        } else {
            Self::Model(device.model)
        })
    }
}

impl From<&DeviceId> for PreferenceOwner {
    fn from(id: &DeviceId) -> Self {
        Self::Unit(id.clone())
    }
}

/// Preferências guardadas por modelo (migração 005).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPreference {
    pub model: DeviceModel,
    pub custom_name: Option<String>,
    pub battery: BatteryPreference,
    pub keyboard: KeyboardPreference,
    /// Destacar na prévia a tecla pressionada (REF-043). Só a escolha é guardada.
    pub highlight_keys: bool,
    /// Desenho escolhido; `None` é o padrão inicial do modelo.
    pub appearance: Option<DeviceAppearance>,
    /// Imagem do usuário, em uso ou só guardada.
    pub picture: Option<DevicePicture>,
}

/// Publica as preferências de modelo com o ID de sessão de cada unidade sem
/// identidade persistente, para a interface procurar sempre pelo ID do
/// inventário. Reconexão ou troca de porta geram outro ID de sessão, mas o
/// modelo é o mesmo, então a preferência volta sem confirmação.
pub fn project_model_preferences(snapshot: &mut SettingsSnapshot, devices: &[DeviceSnapshot]) {
    for device in devices {
        let Some(PreferenceOwner::Model(model)) = PreferenceOwner::of(device) else {
            continue;
        };
        let stored = snapshot.models.iter().find(|item| item.model == model);
        snapshot.devices.push(LocalDevicePreference {
            id: device.id.clone(),
            scope: PreferenceScope::Model,
            custom_name: stored.and_then(|item| item.custom_name.clone()),
            last_access: None,
            battery: stored.map(|item| item.battery).unwrap_or_default(),
            keyboard: stored.map(|item| item.keyboard).unwrap_or_default(),
            highlight_keys: stored.is_some_and(|item| item.highlight_keys),
            appearance: stored.and_then(|item| item.appearance),
            picture: stored.and_then(|item| item.picture.clone()),
        });
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    pub settings: GlobalSettings,
    pub revision: u32,
    pub devices: Vec<LocalDevicePreference>,
    pub custom_order: Vec<DeviceId>,
    pub session_route: Option<SessionRoute>,
    /// Preferências por modelo, só no backend: a interface as recebe
    /// projetadas em `devices` (veja `project_model_preferences`).
    #[serde(skip)]
    #[ts(skip)]
    pub models: Vec<ModelPreference>,
}

impl SettingsSnapshot {
    /// Some notification depends on the headset telemetry, so it stays being
    /// read, sparsely, while no view of the window asks for it (REF-026).
    /// Physical units have no persistent identity: their policy is the model's.
    pub fn monitors_headset(&self) -> bool {
        let battery = self
            .models
            .iter()
            .find(|item| item.model == DeviceModel::AstroA50Gen4PcXbox)
            .map(|item| item.battery)
            .unwrap_or_default();
        self.settings.alert_communication || battery.threshold(&self.settings).is_some()
    }

    /// Preferences of a resolved owner: custom name and battery policy.
    pub fn owned_by(&self, owner: &PreferenceOwner) -> (Option<&str>, BatteryPreference) {
        match owner {
            PreferenceOwner::Unit(id) => self
                .devices
                .iter()
                .find(|item| item.id == *id && item.scope == PreferenceScope::Unit)
                .map(|item| (item.custom_name.as_deref(), item.battery)),
            PreferenceOwner::Model(model) => self
                .models
                .iter()
                .find(|item| item.model == *model)
                .map(|item| (item.custom_name.as_deref(), item.battery)),
        }
        .unwrap_or_default()
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsUpdate {
    pub expected_revision: u32,
    #[ts(type = "Partial<GlobalSettings>")]
    pub patch: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PortableException {
    pub reference: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub custom_name: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub battery: Option<BatteryPreference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub keyboard: Option<KeyboardPreference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub highlight_keys: Option<bool>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    #[ts(type = "Partial<GlobalSettings>")]
    pub patch: Map<String, Value>,
    pub ignored_fields: Vec<String>,
    pub exceptions: Vec<PortableException>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportAssociation {
    pub reference: String,
    pub id: DeviceId,
}

pub const IMPORT_LIMIT: usize = 128 * 1024;

pub fn preview_import(
    content: &[u8],
    current: &GlobalSettings,
) -> Result<ImportPreview, CommandError> {
    if content.len() > IMPORT_LIMIT {
        return Err(ErrorCode::InvalidValue.into());
    }
    let mut file: Map<String, Value> =
        serde_json::from_slice(content).map_err(|_| ErrorCode::InvalidValue)?;
    if file.remove("product") != Some(json!("alloy-engine")) {
        return Err(ErrorCode::InvalidValue.into());
    }
    match file.remove("version").and_then(|version| version.as_u64()) {
        Some(1) => {}
        Some(version) if version > 1 => return Err(ErrorCode::IncompatibleSchema.into()),
        _ => return Err(ErrorCode::InvalidValue.into()),
    }

    let Some(Value::Object(mut patch)) = file.remove("preferences") else {
        return Err(ErrorCode::InvalidValue.into());
    };
    let mut ignored_fields = Vec::new();
    let exceptions = match file.remove("exceptions") {
        None => Vec::new(),
        Some(Value::Array(values)) if values.len() <= 64 => {
            let mut parsed = Vec::<PortableException>::new();
            for value in values {
                let Value::Object(mut item) = value else {
                    return Err(ErrorCode::InvalidValue.into());
                };
                let Some(Value::String(reference)) = item.remove("reference") else {
                    return Err(ErrorCode::InvalidValue.into());
                };
                if DeviceId::from_verified_key(&reference).is_none()
                    || parsed.iter().any(|other| other.reference == reference)
                {
                    return Err(ErrorCode::InvalidValue.into());
                }
                let custom_name = match item.remove("customName") {
                    Some(Value::String(value)) => Some(json!(validated_name(&value)?)),
                    value @ (Some(Value::Null) | None) => value,
                    _ => return Err(ErrorCode::InvalidValue.into()),
                };
                let battery = item
                    .remove("battery")
                    .map(crate::decode_request)
                    .transpose()?;
                if let Some(BatteryPreference::Custom(threshold)) = battery {
                    valid_threshold(threshold)?;
                }
                let keyboard = item
                    .remove("keyboard")
                    .map(crate::decode_request)
                    .transpose()?;
                let highlight_keys = item
                    .remove("highlightKeys")
                    .map(crate::decode_request)
                    .transpose()?;
                ignored_fields.extend(
                    item.into_iter()
                        .map(|(key, _)| key)
                        .map(|key| format!("exceptions.{key}")),
                );
                parsed.push(PortableException {
                    reference,
                    custom_name,
                    battery,
                    keyboard,
                    highlight_keys,
                });
            }
            parsed
        }
        _ => return Err(ErrorCode::InvalidValue.into()),
    };
    ignored_fields.extend(file.into_iter().map(|(key, _)| key));
    let known = json!(GlobalSettings::default());
    patch.retain(|key, _| {
        if known.get(key).is_some() {
            true
        } else {
            ignored_fields.push(format!("preferences.{key}"));
            false
        }
    });
    current.patched(&patch)?;
    Ok(ImportPreview {
        patch,
        ignored_fields,
        exceptions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_limits_are_exact_and_an_older_picture_gets_the_initial_one() {
        let initial = PictureFraming::default();
        assert!(initial.is_valid());
        for (scale, rotation, x, y) in [(50, -180, -1415, 1415), (200, 180, 1415, -1415)] {
            assert!(
                PictureFraming {
                    scale,
                    rotation,
                    x,
                    y
                }
                .is_valid()
            );
        }
        for refused in [
            PictureFraming {
                scale: 49,
                ..initial
            },
            PictureFraming {
                scale: 201,
                ..initial
            },
            PictureFraming {
                rotation: -181,
                ..initial
            },
            PictureFraming {
                rotation: 181,
                ..initial
            },
            PictureFraming { x: 1416, ..initial },
            PictureFraming {
                y: i16::MIN,
                ..initial
            },
        ] {
            assert!(!refused.is_valid(), "{refused:?}");
        }
        let older = r#"{"id":"a","name":"a.png","active":true}"#;
        let picture: DevicePicture = serde_json::from_str(older).unwrap();
        assert_eq!(picture.framing, initial);
    }

    #[test]
    fn a_drawing_only_fits_the_model_of_its_category() {
        let drawings = [
            (
                json!({"kind":"headset","finish":"teal","wireless":true,"microphone":true}),
                DeviceModel::AstroA50Gen4PcXbox,
            ),
            (
                json!({"kind":"mouse","finish":"white","wireless":false}),
                DeviceModel::LogitechSuperlight2Dex,
            ),
            (
                json!({"kind":"keyboard","finish":"red","wireless":false,"numpad":true}),
                DeviceModel::RedragonVataProAbnt2,
            ),
        ];
        for (value, own) in &drawings {
            let drawing: DeviceAppearance = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(&json!(drawing), value);
            for model in [
                DeviceModel::AstroA50Gen4PcXbox,
                DeviceModel::LogitechSuperlight2Dex,
                DeviceModel::RedragonVataProAbnt2,
                DeviceModel::Unknown,
            ] {
                assert_eq!(drawing.fits(model), model == *own, "{value} {model:?}");
            }
        }
        for invalid in [
            json!({"kind":"mouse","finish":"white","wireless":false,"microphone":true}),
            json!({"kind":"mouse","finish":"pink","wireless":false}),
            json!({"kind":"headset","finish":"teal","wireless":true}),
        ] {
            assert!(serde_json::from_value::<DeviceAppearance>(invalid).is_err());
        }
    }

    #[test]
    fn names_use_graphemes_and_preserve_unicode() {
        let name = "e\u{301}🧑‍💻".repeat(32);
        assert_eq!(
            validated_name(&format!("\u{2003}{name} ")),
            Ok(name.clone())
        );
        assert!(validated_name(&(name + "é")).is_err());
        for invalid in ["  ", "a\nb", "a\u{2028}b"] {
            assert!(validated_name(invalid).is_err());
        }
    }

    #[test]
    fn import_preserves_absence_and_distinguishes_explicit_null() {
        let source = br#"{"product":"alloy-engine","version":1,"preferences":{"theme":"dark","future":9},"exceptions":[{"reference":"unit-1","customName":null},{"reference":"unit-2"}]}"#;
        let mut prior = GlobalSettings {
            battery_threshold: 35,
            ..Default::default()
        };
        let preview = preview_import(source, &prior).unwrap();
        prior = prior.patched(&preview.patch).unwrap();
        assert_eq!(prior.theme, Theme::Dark);
        assert_eq!(prior.battery_threshold, 35);
        assert_eq!(preview.ignored_fields, ["preferences.future"]);
        assert_eq!(preview.exceptions[0].custom_name, Some(Value::Null));
        assert_eq!(preview.exceptions[1].custom_name, None);
        for bad in [
            br#"{"product":"alloy-engine","version":1,"preferences":{"batteryThreshold":8}}"#.as_slice(),
            br#"{"product":"alloy-engine","version":1,"preferences":{"animations":null}}"#,
            br#"{"product":"alloy-engine","version":99,"preferences":{}}"#,
            br#"{"product":"alloy-engine","version":1,"preferences":{"keyboardLayout":"jis"}}"#,
            br#"{"product":"alloy-engine","version":1,"preferences":{},"exceptions":[{"reference":"unit-1","battery":{"mode":"custom","threshold":99}}]}"#,
        ] {
            assert!(preview_import(bad, &prior).is_err());
        }
    }

    #[test]
    fn the_retired_window_controls_keep_the_format_the_previous_version_reads() {
        for value in ["automatic", "always_show", "hide"] {
            let source = json!({
                "product": "alloy-engine",
                "version": 1,
                "preferences": { "windowControls": value }
            });
            let current = GlobalSettings::default();
            let preview = preview_import(source.to_string().as_bytes(), &current).unwrap();
            assert!(preview.ignored_fields.is_empty());
            let saved = serde_json::to_value(current.patched(&preview.patch).unwrap()).unwrap();
            assert_eq!(saved["windowControls"], value);
        }
    }

    #[test]
    fn battery_requires_a_valid_sample_and_rearms_only_after_recovery() {
        let mut global = GlobalSettings::default();
        let rule = BatteryPreference::Custom(25);
        assert_eq!(rule.threshold(&global), None);
        global.alert_battery = true;
        assert_eq!(rule.threshold(&global), Some(25));
        assert_eq!(BatteryPreference::Global.threshold(&global), Some(20));
        assert_eq!(BatteryPreference::Disabled.threshold(&global), None);
        let mut episode = BatteryEpisode::default();
        let mut sample = BatterySample {
            recent: true,
            connected: true,
            charging: None,
            percent: Some(0),
        };
        assert!(!episode.eligible(sample, rule.threshold(&global)));
        sample.charging = Some(false);
        assert!(episode.eligible(sample, rule.threshold(&global)));
        episode.accepted(25);
        sample.connected = false;
        assert!(!episode.eligible(sample, Some(45)));
        sample.connected = true;
        sample.percent = Some(28);
        assert!(!episode.eligible(sample, Some(45)));
        sample.percent = Some(30);
        sample.recent = false;
        assert!(!episode.eligible(sample, Some(45)));
        sample.recent = true;
        assert!(episode.eligible(sample, Some(45)));
        episode.accepted(45);
        sample.charging = Some(true);
        assert!(!episode.eligible(sample, None));
        sample.charging = Some(false);
        assert!(episode.eligible(sample, Some(45)));
    }
}

// What turning autostart on still requires in this session (REF-069).
options!(AutostartSupport {
    // Not the installed Stable: nothing is registered.
    Unavailable,
    // The session starts the application by itself.
    Ready,
    // Hyprland that ignores the autostart folder and was not given the line yet.
    Hyprland,
    // Unknown session that may ignore the autostart folder.
    Unconfirmed
});

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DesktopInfo {
    pub version: String,
    /// Short commit the build came from, or `None` when it is unknown.
    pub commit: Option<String>,
    pub system: String,
    pub architecture: String,
    pub session: String,
    pub tray_available: bool,
    pub tray_effective: bool,
    pub autostart: AutostartSupport,
    /// Whether the application is registered to start with the session.
    pub autostart_enabled: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticEntry {
    pub occurred_at: u32,
    pub level: String,
    pub component: String,
    pub code: String,
}

/// What happened to the photo of a device in the window (REF-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceImageOutcome {
    /// The resource did not arrive.
    LoadFailed,
    /// It arrived, with the right size, but its data does not decode.
    DecodeFailed,
    /// It decodes, but the frame kept by the web view has no photo in it.
    FrameIncomplete,
    /// Neither loaded nor failed within the limit.
    TimedOut,
    /// A later attempt worked.
    Recovered,
    /// Every attempt failed and the placeholder took its place.
    Unavailable,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PendingImport {
    pub token: u32,
    pub revision: u32,
    pub preview: ImportPreview,
}
