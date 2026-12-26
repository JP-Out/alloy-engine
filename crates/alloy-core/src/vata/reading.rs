//! Leitura semântica da iluminação do VATA PRO (Etapa 07.4).
//!
//! A sequência é fixa: `03` para o slot ativo e `05` para os três registros
//! de 42 bytes; no Customizável do slot 0, também os blocos `10` da cor de cada
//! tecla ([`super::keys`]). Só os oito primeiros bytes do registro (efeito, brilho,
//! velocidade, direção, flag de cor e RGB) e o da paleta do Surmount (`+0x11`)
//! têm semântica identificada; o restante e o bloco `03` inteiro são preservados em bruto e nunca
//! interpretados. Um campo só é apresentado quando o efeito o oferece, e a cor
//! só quando a leitura foi confirmada para o efeito (`fields_for`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    DIRECTION_FIRST, DIRECTION_SECOND, FieldKind, LEVEL_MAX, ModeFields, PALETTE_OFFSET,
    PALETTE_POSITIONS, ReadConfirmation, fields_for,
    keys::{self, KeyColors},
    protocol::{self, KeyBlock, Query, RECORD_LENGTH, ResponseError, SLOT_BYTE, Slot},
};
use crate::{DeviceId, safety::ReleaseChannel};

/// Falha de transporte, como a plataforma a observa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// Nenhuma resposta com o report `04` dentro do prazo.
    Timeout,
    /// O nó sumiu (`ENODEV`) ou a unidade foi reenumerada.
    Disconnected,
    PermissionDenied,
    Io,
}

/// Canal de relatórios de uma unidade já identificada. A implementação envia o
/// pedido e devolve o primeiro relatório de entrada com report ID `04`,
/// descartando sem registrar qualquer outro (inclusive teclas digitadas).
pub trait ReportTransport {
    fn exchange(
        &mut self,
        request: &[u8; protocol::REPORT_SIZE],
    ) -> Result<Vec<u8>, TransportError>;
}

/// Por que uma leitura não produziu snapshot confirmado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataReadFailure")]
pub enum ReadFailure {
    Timeout,
    Disconnected,
    PermissionDenied,
    /// Resposta truncada, com report, eco ou estrutura inesperados.
    InvalidResponse,
    /// Status de falha do firmware.
    DeviceStatus,
    /// O bloco `03` indicou um slot fora de `0..3`.
    UnknownSlot,
    /// A identidade ou a geração mudou durante a leitura.
    Stale,
    /// Outro processo detém o `flock` cooperativo do nó.
    Busy,
    Io,
}

impl From<TransportError> for ReadFailure {
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Timeout => Self::Timeout,
            TransportError::Disconnected => Self::Disconnected,
            TransportError::PermissionDenied => Self::PermissionDenied,
            TransportError::Io => Self::Io,
        }
    }
}

impl From<ResponseError> for ReadFailure {
    fn from(error: ResponseError) -> Self {
        match error {
            ResponseError::Status(_) => Self::DeviceStatus,
            _ => Self::InvalidResponse,
        }
    }
}

/// Bytes lidos, antes de qualquer interpretação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawLighting {
    pub info: Vec<u8>,
    pub active_slot: Slot,
    pub records: [Vec<u8>; 3],
    /// Paleta por tecla do slot 0, só quando ela está em uso (Customizável).
    pub keys: Option<Vec<u8>>,
}

fn query<T: ReportTransport + ?Sized>(
    transport: &mut T,
    query: Query,
) -> Result<Vec<u8>, ReadFailure> {
    let response = transport.exchange(&query.encode())?;
    Ok(protocol::decode(query, &response)?)
}

/// `03`, os três `05` e, no Customizável, os `10`, em ordem, sem repetição automática. Qualquer falha
/// encerra a leitura: nenhum dado parcial é apresentado como confirmado.
pub fn read_raw<T: ReportTransport + ?Sized>(
    transport: &mut T,
) -> Result<RawLighting, ReadFailure> {
    let info = query(transport, Query::Info)?;
    let active_slot = Slot::new(info[SLOT_BYTE]).ok_or(ReadFailure::UnknownSlot)?;
    let mut records: [Vec<u8>; 3] = Default::default();
    for slot in Slot::all() {
        records[usize::from(slot.index())] = query(transport, Query::Lighting(slot))?;
    }
    let keys = if active_slot.index() == 0 && records[0][0] == keys::EFFECT {
        let mut palette = Vec::with_capacity(keys::PALETTE_BYTES);
        for block in KeyBlock::all() {
            palette.extend(query(transport, Query::Keys(block))?);
        }
        Some(palette)
    } else {
        None
    };
    Ok(RawLighting {
        info,
        active_slot,
        records,
        keys,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "VataEffectReading")]
pub enum EffectReading {
    Known {
        id: u8,
    },
    /// Código fora do catálogo (inclusive o 19), preservado e legível.
    Unknown {
        id: u8,
    },
}

/// Nível do configurador (`0–25`). A velocidade usa o nível exibido de
/// [`super::speed_level`], invertido em relação ao byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "VataLevelReading")]
pub enum LevelReading {
    Level {
        value: u8,
    },
    /// Fora do domínio documentado do campo no efeito: mostrado como bruto,
    /// nunca recortado.
    OutOfDomain {
        raw: u8,
    },
}

impl LevelReading {
    fn of(raw: u8) -> Self {
        if raw <= LEVEL_MAX {
            Self::Level { value: raw }
        } else {
            Self::OutOfDomain { raw }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataDirectionChoice")]
pub enum DirectionChoice {
    First,
    Second,
}

impl DirectionChoice {
    /// Opção do byte `+3`; `None` fora do par documentado.
    pub fn of(raw: u8) -> Option<Self> {
        match raw {
            DIRECTION_FIRST => Some(Self::First),
            DIRECTION_SECOND => Some(Self::Second),
            _ => None,
        }
    }

    pub fn raw(self) -> u8 {
        match self {
            Self::First => DIRECTION_FIRST,
            Self::Second => DIRECTION_SECOND,
        }
    }
}

/// Direção lida. O par `0xff`/`0x00` corresponde aos rótulos do configurador,
/// vistos no teclado em cada efeito que a oferece (TESTING.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataDirectionReading")]
pub struct DirectionReading {
    pub raw: u8,
    /// `None` quando o bruto não corresponde a nenhum segmento.
    pub choice: Option<DirectionChoice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataColorReading")]
pub struct ColorReading {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Flag de cor variável em `+4`, preservada como lida.
    pub flag: u8,
}

/// Posição da paleta do Surmount (`+0x11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataPaletteReading")]
pub struct PaletteReading {
    pub raw: u8,
    /// `None` fora das quatro posições.
    pub position: Option<u8>,
}

impl PaletteReading {
    pub fn of(raw: u8) -> Self {
        Self {
            raw,
            position: (raw < PALETTE_POSITIONS).then_some(raw),
        }
    }
}

/// Estado aceso/apagado, só onde brilho zero foi validado como apagamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataLitState")]
pub enum LitState {
    On,
    Off,
    Unknown,
}

/// Campo com valor lido e a confirmação de leitura desse campo no efeito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataField")]
pub struct Field<T> {
    pub value: T,
    pub read: ReadConfirmation,
}

/// Interpretação do registro do slot ativo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataLightingReading")]
pub struct LightingReading {
    pub active_slot: u8,
    pub effect: EffectReading,
    pub brightness: Field<LevelReading>,
    pub speed: Option<Field<LevelReading>>,
    pub direction: Option<Field<DirectionReading>>,
    /// Velocidade que o firmware usa no movimento do efeito. O byte `+2` vale
    /// também onde não há controle, como no Corredor.
    pub motion_speed: LevelReading,
    /// O movimento anda no segundo sentido. Vale para os efeitos com direção e
    /// para Corredor e Spectrum, que não a oferecem mas usam o byte `+3`, que
    /// pode vir de outro efeito: só `00` inverte.
    pub motion_reversed: bool,
    /// Presente só quando o efeito oferece cor e a leitura foi confirmada.
    pub color: Option<Field<ColorReading>>,
    /// Presente só no efeito que a oferece (Surmount).
    pub palette: Option<Field<PaletteReading>>,
    /// Cor de cada tecla, só no Customizável: `rrggbb` por tecla, na ordem de
    /// `VATA_KEYBOARD_GEOMETRY`. Ausente se o auxiliar instalado não a lê.
    #[ts(type = "string | null")]
    pub keys: Option<KeyColors>,
    pub lit: LitState,
    /// Bytes brutos (hex): bloco `03` e os três registros, para diagnóstico.
    pub raw_info: String,
    pub raw_records: Vec<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Decodifica o slot ativo. Só os campos que o efeito oferece aparecem; um
/// efeito desconhecido expõe apenas o brilho, que é comum a todos os registros.
pub fn interpret(raw: &RawLighting) -> LightingReading {
    let record = &raw.records[usize::from(raw.active_slot.index())];
    debug_assert_eq!(record.len(), usize::from(RECORD_LENGTH));
    let mode = record[0];
    let known = match fields_for(mode) {
        ModeFields::Known { effect } => Some(effect),
        ModeFields::Unknown { .. } => None,
    };
    let field = |kind: FieldKind| {
        known
            .as_ref()
            .and_then(|effect| effect.fields.iter().find(|field| field.kind == kind))
    };
    let brightness = Field {
        value: LevelReading::of(record[1]),
        read: field(FieldKind::Brightness).map_or(ReadConfirmation::Unconfirmed, |f| f.read),
    };
    // A velocidade é exibida como nível que cresce com a rapidez
    // (`speed_level`); um byte sem nível no efeito fica em bruto.
    let motion_speed = super::speed_level(record[2])
        .map_or(LevelReading::OutOfDomain { raw: record[2] }, |value| {
            LevelReading::Level { value }
        });
    let speed = field(FieldKind::Speed).map(|support| Field {
        value: motion_speed,
        read: support.read,
    });
    let direction = field(FieldKind::Direction).map(|support| Field {
        value: DirectionReading {
            raw: record[3],
            choice: DirectionChoice::of(record[3]),
        },
        read: support.read,
    });
    let color = field(FieldKind::Color)
        .filter(|support| support.read == ReadConfirmation::Confirmed)
        .map(|support| Field {
            value: ColorReading {
                r: record[5],
                g: record[6],
                b: record[7],
                flag: record[4],
            },
            read: support.read,
        });
    let palette = field(FieldKind::Palette).map(|support| Field {
        value: PaletteReading::of(record[usize::from(PALETTE_OFFSET)]),
        read: support.read,
    });
    // Brilho zero só equivale a apagado onde isso foi observado nesta unidade
    // (`zero_turns_off`). Fora disso, o estado é desconhecido.
    let zero_validated = known.is_some() && super::zero_turns_off(mode);
    let lit = match (zero_validated, brightness.value) {
        (true, LevelReading::Level { value: 0 }) => LitState::Off,
        (true, LevelReading::Level { .. }) => LitState::On,
        _ => LitState::Unknown,
    };
    LightingReading {
        active_slot: raw.active_slot.index(),
        effect: if known.is_some() {
            EffectReading::Known { id: mode }
        } else {
            EffectReading::Unknown { id: mode }
        },
        brightness,
        speed,
        direction,
        motion_speed,
        motion_reversed: matches!(mode, 1..=4 | 12 | 18) && record[3] == DIRECTION_SECOND,
        color,
        palette,
        keys: raw.keys.as_deref().and_then(KeyColors::of),
        lit,
        raw_info: hex(&raw.info),
        raw_records: raw.records.iter().map(|record| hex(record)).collect(),
    }
}

/// Origem dos bytes de uma leitura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataReadingOrigin")]
pub enum ReadingOrigin {
    /// Relatórios recebidos da unidade identificada.
    Device,
    /// Transporte falso com a evidência de bancada (canal Dev, explícito).
    BenchFixture,
}

/// Snapshot confirmado: identidade da sessão, geração HID em que foi lido e
/// revisão própria, que muda a cada leitura publicada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataLightingSnapshot")]
pub struct LightingSnapshot {
    pub hid_generation: u32,
    pub revision: u32,
    pub origin: ReadingOrigin,
    pub reading: LightingReading,
}

/// Estado da leitura física para a interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "VataReadState")]
// Há um por teclado conectado: a caixa não pouparia memória que importe.
#[allow(clippy::large_enum_variant)]
pub enum ReadState {
    /// Este processo não tem a capacidade de leitura do VATA (Stable, ou Dev
    /// sem `ALLOY_VATA_READ`).
    Disabled,
    /// A identidade não permite o protocolo (veja `identity`).
    Blocked,
    /// A segurança física compartilhada ainda não está pronta ou falhou.
    SafetyUnavailable,
    /// Unidade apta, ainda não lida nesta geração.
    Idle,
    /// Outro processo do Alloy Engine detém a unidade.
    InUse {
        channel: Option<ReleaseChannel>,
    },
    Reading,
    Confirmed {
        snapshot: LightingSnapshot,
    },
    Failed {
        reason: ReadFailure,
    },
    /// O auxiliar recusou a leitura antes de abrir o nó.
    Refused {
        reason: super::writing::Refusal,
    },
    /// Uma escrita não confirmada bloqueou a conexão até a reconexão física.
    Quarantined,
}

/// Metadados de identidade efetivamente observados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VataIdentity {
    pub verdict: super::identity::IdentityVerdict,
    /// `0c45:5004`.
    pub usb_id: String,
    /// `1.05`, de `bcdDevice`, quando lido.
    pub revision: Option<String>,
    /// Interface do nó de controle, quando encontrada.
    pub interface: Option<u8>,
    /// `ff1c:0092`, quando presente no descritor observado.
    pub collection: Option<String>,
    /// O SHA-256 do descritor da interface 01 confere com o documentado.
    pub fingerprint_matches: bool,
    /// Caminho físico (`ID_PATH` do udev), só quando inequívoco.
    pub port: Option<String>,
}

/// Estado do VATA PRO numa geração de conexão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VataState {
    pub id: DeviceId,
    pub generation: u32,
    pub revision: u32,
    pub identity: VataIdentity,
    pub read: ReadState,
    pub write: super::control::WriteState,
}

#[cfg(test)]
pub(crate) mod fixture {
    //! Transporte falso com as respostas da evidência de bancada.
    use super::*;
    use std::collections::VecDeque;

    pub(crate) enum Reply {
        Ok(Vec<u8>),
        Err(TransportError),
    }

    #[derive(Default)]
    pub(crate) struct Fake {
        pub replies: VecDeque<Reply>,
        pub requests: Vec<[u8; protocol::REPORT_SIZE]>,
    }

    impl ReportTransport for Fake {
        fn exchange(
            &mut self,
            request: &[u8; protocol::REPORT_SIZE],
        ) -> Result<Vec<u8>, TransportError> {
            self.requests.push(*request);
            match self.replies.pop_front() {
                Some(Reply::Ok(bytes)) => Ok(bytes),
                Some(Reply::Err(error)) => Err(error),
                None => Err(TransportError::Timeout),
            }
        }
    }

    pub(crate) fn answer(query: Query, payload: &[u8]) -> Vec<u8> {
        let mut response = query.encode().to_vec();
        response[8..8 + payload.len()].copy_from_slice(payload);
        response
    }

    pub(crate) fn info(slot: u8) -> Vec<u8> {
        let mut info = vec![0u8; usize::from(protocol::INFO_LENGTH)];
        // Diferente da assinatura genérica `aa 55` de outra variante.
        info[0] = 0x5a;
        info[SLOT_BYTE] = slot;
        info
    }

    pub(crate) fn record(header: [u8; 8]) -> Vec<u8> {
        let mut record = vec![0u8; usize::from(RECORD_LENGTH)];
        record[..8].copy_from_slice(&header);
        record[41] = 0x7e;
        record
    }

    /// Spectrum no slot 0 e os slots 1 e 2 do ensaio de 1º de dezembro.
    pub(crate) fn bench(slot0: [u8; 8]) -> Fake {
        let other = [0x01, 0x05, 0x03, 0x00, 0xff, 0xff, 0xff, 0xff];
        Fake {
            replies: [
                answer(Query::Info, &info(0)),
                answer(Query::Lighting(Slot::new(0).unwrap()), &record(slot0)),
                answer(Query::Lighting(Slot::new(1).unwrap()), &record(other)),
                answer(Query::Lighting(Slot::new(2).unwrap()), &record(other)),
            ]
            .into_iter()
            .map(Reply::Ok)
            .collect(),
            requests: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::*;
    use super::*;

    const SPECTRUM: [u8; 8] = [0x04, 0x05, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00];

    fn read(slot0: [u8; 8]) -> LightingReading {
        interpret(&read_raw(&mut bench(slot0)).unwrap())
    }

    #[test]
    fn the_read_sequence_is_03_then_the_three_records_and_nothing_else() {
        let mut fake = bench(SPECTRUM);
        let raw = read_raw(&mut fake).unwrap();
        let sent: Vec<_> = fake.requests.iter().map(|r| (r[3], r[4], r[5])).collect();
        assert_eq!(sent, [(3, 0x2c, 0), (5, 42, 0), (5, 42, 42), (5, 42, 84)]);
        assert!(fake.requests.iter().all(|r| matches!(r[3], 0x03 | 0x05)));
        assert_eq!(raw.active_slot.index(), 0);
        assert!(raw.records.iter().all(|record| record.len() == 42));
    }

    #[test]
    fn spectrum_from_the_bench_decodes_known_fields_and_keeps_raw_bytes() {
        let reading = read(SPECTRUM);
        assert_eq!(reading.effect, EffectReading::Known { id: 4 });
        assert_eq!(reading.brightness.value, LevelReading::Level { value: 5 });
        assert_eq!(reading.brightness.read, ReadConfirmation::Confirmed);
        // Byte de velocidade 3: nível exibido 2 (5 − 3), maior é mais rápido.
        let speed = reading.speed.unwrap();
        assert_eq!(speed.value, LevelReading::Level { value: 2 });
        assert_eq!(speed.read, ReadConfirmation::Confirmed);
        // Spectrum não oferece direção nem cor: os bytes não são exibidos.
        assert_eq!(reading.direction, None);
        assert_eq!(reading.color, None);
        assert_eq!(reading.lit, LitState::On);
        assert_eq!(reading.raw_records.len(), 3);
        assert!(reading.raw_records[0].starts_with("040503ff00ff0000"));
        // O byte desconhecido do fim do registro é preservado, não interpretado.
        assert!(reading.raw_records[0].ends_with("7e"));
        assert_eq!(reading.raw_info.len(), 88);
    }

    #[test]
    fn brightness_zero_is_off_only_where_validated() {
        let off = read([0x04, 0x00, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00]);
        assert_eq!(off.lit, LitState::Off);
        let double = read([0x10, 0x00, 0x03, 0xff, 0x00, 0x00, 0xff, 0xff]);
        assert_eq!(double.lit, LitState::Off);
        // Efeito fora do catálogo: ninguém viu o que o zero faz nele.
        let unknown = read([0x13, 0x00, 0x03, 0xff, 0x00, 0x00, 0xff, 0xff]);
        assert_eq!(unknown.lit, LitState::Unknown);
        assert_eq!(unknown.brightness.value, LevelReading::Level { value: 0 });
    }

    #[test]
    fn solid_color_and_direction_follow_the_effect_and_read_confirmation() {
        let solid = read([0x06, 0x05, 0x03, 0xff, 0x00, 0x00, 0x00, 0xff]);
        let color = solid.color.unwrap();
        assert_eq!((color.value.r, color.value.g, color.value.b), (0, 0, 255));
        assert_eq!(color.value.flag, 0);
        assert_eq!(solid.speed, None);
        // Sólido: brilho 0 apagado e 5 aceso foram observados nesta unidade.
        assert_eq!(solid.lit, LitState::On);
        let dark = read([0x06, 0x00, 0x03, 0xff, 0x00, 0xff, 0xff, 0xff]);
        assert_eq!(dark.lit, LitState::Off);

        let shadows = read([0x0c, 0x05, 0x03, 0x00, 0x00, 0xff, 0x00, 0x00]);
        let direction = shadows.direction.unwrap().value;
        assert_eq!(direction.choice, Some(DirectionChoice::Second));
        assert_eq!(shadows.lit, LitState::On);
        let odd = read([0x0c, 0x05, 0x03, 0x7f, 0x00, 0xff, 0x00, 0x00]);
        let direction = odd.direction.unwrap().value;
        assert_eq!((direction.raw, direction.choice), (0x7f, None));

        // A Nuvem oferece todos os controles.
        let cloud = read([0x02, 0x05, 0x03, 0xff, 0x00, 0x10, 0x20, 0x30]);
        let color = cloud.color.unwrap().value;
        assert_eq!((color.r, color.g, color.b), (0x10, 0x20, 0x30));
        assert_eq!(cloud.speed.unwrap().read, ReadConfirmation::Confirmed);
        assert!(cloud.direction.is_some());
    }

    #[test]
    fn the_palette_is_read_only_in_surmount_and_only_in_its_four_positions() {
        let mut raw = read_raw(&mut bench([17, 5, 3, 0xff, 0, 0xff, 0, 0])).unwrap();
        for (byte, position) in [(0, Some(0)), (3, Some(3)), (4, None), (0xff, None)] {
            raw.records[0][0x11] = byte;
            let palette = interpret(&raw).palette.unwrap();
            assert_eq!(
                palette.value,
                PaletteReading {
                    raw: byte,
                    position
                }
            );
            assert_eq!(palette.read, ReadConfirmation::Confirmed);
        }
        for mode in [4, 6, 0x13] {
            raw.records[0][0] = mode;
            assert_eq!(interpret(&raw).palette, None, "{mode}");
        }
    }

    /// REF-042: conferido no teclado com `00` em 24/12/2026.
    #[test]
    fn the_movement_follows_the_speed_and_direction_bytes_of_the_active_slot() {
        for (mode, byte, reversed) in [
            (4, 0x00, true),
            (4, 0xff, false),
            (4, 0x7f, false),
            (12, 0x00, true),
            (12, 0xff, false),
            // Corredor não oferece direção nem velocidade, mas usa os bytes.
            (1, 0x00, true),
            // Respiração não usa a direção.
            (5, 0x00, false),
        ] {
            let reading = read([mode, 0x05, 0x03, byte, 0x00, 0xff, 0x00, 0x00]);
            assert_eq!(reading.motion_reversed, reversed, "{mode} {byte:02x}");
            assert_eq!(reading.direction.is_some(), mode == 12);
            assert_eq!(reading.motion_speed, LevelReading::Level { value: 2 });
        }
        let mut raw = read_raw(&mut bench(SPECTRUM)).unwrap();
        raw.active_slot = Slot::new(1).unwrap();
        raw.records[1][..4].copy_from_slice(&[4, 5, 3, 0x00]);
        assert_eq!(raw.records[0][3], 0xff);
        assert!(interpret(&raw).motion_reversed);
    }

    #[test]
    fn unknown_effects_and_out_of_domain_levels_are_preserved() {
        for mode in [0x00, 0x13, 0x15, 0xff] {
            let reading = read([mode, 0x05, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00]);
            assert_eq!(reading.effect, EffectReading::Unknown { id: mode });
            assert_eq!(reading.speed, None);
            assert_eq!(reading.direction, None);
            assert_eq!(reading.color, None);
            assert_eq!(reading.lit, LitState::Unknown);
            assert_eq!(reading.brightness.read, ReadConfirmation::Unconfirmed);
        }
        let high = read([0x04, 26, 0xc8, 0xff, 0x00, 0xff, 0x00, 0x00]);
        assert_eq!(high.brightness.value, LevelReading::OutOfDomain { raw: 26 });
        assert_eq!(
            high.speed.unwrap().value,
            LevelReading::OutOfDomain { raw: 0xc8 }
        );
        assert_eq!(high.lit, LitState::Unknown);
    }

    #[test]
    fn spectrum_speed_is_shown_faster_upwards_and_frozen_bytes_stay_raw() {
        for (byte, level) in [(0, 5), (1, 4), (2, 3), (3, 2), (4, 1), (5, 0)] {
            let reading = read([0x04, 0x05, byte, 0xff, 0x00, 0xff, 0x00, 0x00]);
            assert_eq!(
                reading.speed.unwrap().value,
                LevelReading::Level { value: level },
                "{byte}"
            );
        }
        // De 6 em diante o firmware congela o ciclo: não há nível.
        for byte in [6, 25] {
            let reading = read([0x04, 0x05, byte, 0xff, 0x00, 0xff, 0x00, 0x00]);
            assert_eq!(
                reading.speed.unwrap().value,
                LevelReading::OutOfDomain { raw: byte }
            );
        }
        // Os demais efeitos têm o mesmo sentido, visto no teclado.
        for mode in [2, 3, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15] {
            let reading = read([mode, 0x05, 0x01, 0xff, 0x00, 0xff, 0x00, 0x00]);
            assert_eq!(
                reading.speed.unwrap().value,
                LevelReading::Level { value: 4 },
                "{mode}"
            );
        }
    }

    #[test]
    fn an_unknown_slot_stops_before_reading_records() {
        let mut fake = Fake::default();
        fake.replies
            .push_back(Reply::Ok(answer(Query::Info, &info(3))));
        assert_eq!(read_raw(&mut fake), Err(ReadFailure::UnknownSlot));
        assert_eq!(fake.requests.len(), 1);
    }

    #[test]
    fn active_slot_selects_the_record_to_interpret() {
        let mut fake = bench(SPECTRUM);
        fake.replies[0] = Reply::Ok(answer(Query::Info, &info(1)));
        let reading = interpret(&read_raw(&mut fake).unwrap());
        assert_eq!(reading.active_slot, 1);
        assert_eq!(reading.effect, EffectReading::Known { id: 1 });
    }

    #[test]
    fn truncated_invalid_timeout_and_disconnection_never_produce_a_reading() {
        let cases: [(Reply, ReadFailure); 5] = [
            (
                Reply::Ok(answer(Query::Info, &info(0))[..40].to_vec()),
                ReadFailure::InvalidResponse,
            ),
            (
                Reply::Ok(answer(Query::Lighting(Slot::new(0).unwrap()), &[])),
                ReadFailure::InvalidResponse,
            ),
            (Reply::Err(TransportError::Timeout), ReadFailure::Timeout),
            (
                Reply::Err(TransportError::Disconnected),
                ReadFailure::Disconnected,
            ),
            (
                Reply::Err(TransportError::PermissionDenied),
                ReadFailure::PermissionDenied,
            ),
        ];
        for (reply, expected) in cases {
            let mut fake = Fake::default();
            fake.replies.push_back(reply);
            assert_eq!(read_raw(&mut fake), Err(expected));
        }
        // Falha no meio: nada parcial é devolvido.
        let mut fake = bench(SPECTRUM);
        fake.replies.truncate(2);
        assert_eq!(read_raw(&mut fake), Err(ReadFailure::Timeout));
        let mut status = bench(SPECTRUM);
        let mut failed = answer(Query::Lighting(Slot::new(1).unwrap()), &[]);
        failed[7] = 0xfe;
        status.replies[2] = Reply::Ok(failed);
        assert_eq!(read_raw(&mut status), Err(ReadFailure::DeviceStatus));
    }
}
