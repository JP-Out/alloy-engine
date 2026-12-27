//! Resposta do auxiliar `alloy-hid-helper` ao aplicativo (Etapa 07.5).
//!
//! Uma linha JSON em `stdout`. Só carrega o bloco `03`, os três registros de
//! iluminação, a paleta por tecla, o veredito e o token da unidade. Nenhum relatório de digitação,
//! descritor de arquivo ou caminho de dispositivo atravessa esta fronteira.

use serde::{Deserialize, Serialize};

use super::{
    keys::PALETTE_BYTES,
    protocol::{INFO_LENGTH, RECORD_LENGTH, Slot},
    reading::{DirectionChoice, RawLighting, ReadFailure},
    writing::{Fault, Outcome, Refusal},
};

/// Versão do protocolo (gramática e resposta). O aplicativo recusa respostas
/// de outra versão, e o auxiliar recusa linhas de comando sem esta versão,
/// antes de qualquer acesso. A versão 2 (07.6) separa o auxiliar corrigido
/// (bloqueio pela conexão USB e desfecho registrado) dos binários da 07.5: um
/// auxiliar antigo não entende `--protocol` e nunca executa uma escrita pedida
/// por este aplicativo. Uma palavra nova na gramática, como `palette` ou `keys`,
/// não muda a versão: um auxiliar anterior a recusa antes de abrir o teclado (`usage`).
pub const VERSION: u32 = 2;

/// Prefixo comum das linhas de comando do auxiliar.
fn command(operation: &str) -> Vec<String> {
    ["vata", "--protocol", &VERSION.to_string(), operation]
        .map(str::to_owned)
        .to_vec()
}

/// Argumentos do auxiliar para uma leitura.
pub fn read_arguments() -> Vec<String> {
    command("read")
}

/// Bytes de uma leitura, em hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireRaw {
    pub info: String,
    pub slot: u8,
    pub records: [String; 3],
    /// Paleta por tecla. Um auxiliar anterior à REF-082 não a envia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str, length: usize) -> Option<Vec<u8>> {
    if text.len() != length * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..length)
        .map(|index| u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok())
        .collect()
}

impl From<&RawLighting> for WireRaw {
    fn from(raw: &RawLighting) -> Self {
        Self {
            info: hex(&raw.info),
            slot: raw.active_slot.index(),
            records: [
                hex(&raw.records[0]),
                hex(&raw.records[1]),
                hex(&raw.records[2]),
            ],
            keys: raw.keys.as_deref().map(hex),
        }
    }
}

impl WireRaw {
    /// Bytes validados: tamanhos exatos e slot `0..3` igual ao do bloco `03`.
    pub fn decode(&self) -> Option<RawLighting> {
        let info = unhex(&self.info, usize::from(INFO_LENGTH))?;
        let slot = Slot::new(self.slot)?;
        if info[super::protocol::SLOT_BYTE] != self.slot {
            return None;
        }
        let record = |index: usize| unhex(&self.records[index], usize::from(RECORD_LENGTH));
        let keys = match &self.keys {
            Some(text) => Some(unhex(text, PALETTE_BYTES)?),
            None => None,
        };
        Some(RawLighting {
            info,
            active_slot: slot,
            records: [record(0)?, record(1)?, record(2)?],
            keys,
        })
    }
}

/// Resultado de uma invocação.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "result",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Body {
    /// Leitura confirmada.
    Read {
        unit: String,
        state: String,
        raw: WireRaw,
    },
    /// A leitura falhou (nada foi escrito).
    ReadFailed { reason: ReadFailure },
    Confirmed {
        unit: String,
        state: String,
        before: WireRaw,
        after: WireRaw,
    },
    /// Recusado antes de qualquer envio modificador.
    Refused { reason: Refusal },
    /// Algo foi enviado e o resultado é desconhecido.
    Unconfirmed {
        unit: String,
        fault: Fault,
        before: WireRaw,
        after: Option<WireRaw>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub version: u32,
    #[serde(flatten)]
    pub body: Body,
}

impl Response {
    pub fn new(body: Body) -> Self {
        Self {
            version: VERSION,
            body,
        }
    }

    /// Resposta de uma escrita, com o token da unidade e o digest final.
    pub fn of_outcome(unit: &str, outcome: &Outcome) -> Self {
        Self::new(match outcome {
            Outcome::Confirmed { before, after } => Body::Confirmed {
                unit: unit.to_owned(),
                state: super::writing::state_digest(after),
                before: before.into(),
                after: after.into(),
            },
            Outcome::Refused { reason } => Body::Refused { reason: *reason },
            Outcome::Unconfirmed {
                fault,
                before,
                after,
            } => Body::Unconfirmed {
                unit: unit.to_owned(),
                fault: *fault,
                before: before.into(),
                after: after.as_ref().map(Into::into),
            },
        })
    }

    /// Interpreta uma linha do auxiliar. Versão, tamanhos e bytes são
    /// validados; qualquer divergência é `None`.
    pub fn parse(line: &[u8]) -> Option<Self> {
        if line.len() > 8192 {
            return None;
        }
        let response: Self = serde_json::from_slice(line).ok()?;
        if response.version != VERSION {
            return None;
        }
        let valid = match &response.body {
            Body::Read { unit, state, raw } => {
                valid_unit(unit)
                    && raw
                        .decode()
                        .is_some_and(|raw| super::writing::state_digest(&raw) == *state)
            }
            Body::Confirmed {
                unit,
                state,
                before,
                after,
            } => {
                valid_unit(unit)
                    && before.decode().is_some()
                    && after
                        .decode()
                        .is_some_and(|raw| super::writing::state_digest(&raw) == *state)
            }
            Body::Unconfirmed {
                unit,
                before,
                after,
                ..
            } => {
                valid_unit(unit)
                    && before.decode().is_some()
                    && after.as_ref().is_none_or(|after| after.decode().is_some())
            }
            Body::ReadFailed { .. } | Body::Refused { .. } => true,
        };
        valid.then_some(response)
    }
}

/// Argumentos do auxiliar para uma mudança (gramática em `alloy-hid-helper`).
pub fn arguments(unit: &str, state: &str, change: super::writing::Change) -> Vec<String> {
    use super::writing::Change;
    let (kind, value) = match change {
        Change::Effect { id } => ("effect", id.to_string()),
        Change::Brightness { value } => ("brightness", value.to_string()),
        Change::Speed { value } => ("speed", value.to_string()),
        Change::Direction { choice } => (
            "direction",
            match choice {
                DirectionChoice::First => "first",
                DirectionChoice::Second => "second",
            }
            .to_owned(),
        ),
        Change::Color { r, g, b } => ("color", format!("{r:02x}{g:02x}{b:02x}")),
        Change::Palette { position } => ("palette", position.to_string()),
        Change::Keys { colors } => ("keys", colors.text()),
    };
    let mut arguments = command("apply");
    arguments.extend(["--unit", unit, "--state", state, kind, &value].map(str::to_owned));
    arguments
}

/// Token de unidade do auxiliar: barramento, endereço, porta USB e nó.
pub fn valid_unit(unit: &str) -> bool {
    !unit.is_empty()
        && unit.len() <= 96
        && unit
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vata::{
        fixture::BenchDevice,
        keys,
        reading::read_raw,
        writing::{Change, apply, state_digest},
    };

    #[test]
    fn a_confirmed_write_round_trips_through_json() {
        let mut device = BenchDevice::spectrum();
        let before = read_raw(&mut device).unwrap();
        let outcome = apply(
            &mut device,
            &state_digest(&before),
            Change::Speed { value: 4 },
            &mut |_| {},
        );
        let line = serde_json::to_vec(&Response::of_outcome("b3d5:3-4:241:2", &outcome)).unwrap();
        let parsed = Response::parse(&line).unwrap();
        let Body::Confirmed { after, before, .. } = parsed.body else {
            panic!();
        };
        assert_eq!(before.decode().unwrap().records[0][2], 3);
        assert_eq!(after.decode().unwrap().records[0][2], 4);
    }

    #[test]
    fn the_key_colors_cross_the_boundary_and_an_older_helper_omits_them() {
        let mut device = BenchDevice::spectrum();
        device.records[0][0] = keys::EFFECT;
        let raw = read_raw(&mut device).unwrap();
        let response = |raw: &RawLighting| {
            serde_json::to_vec(&Response::new(Body::Read {
                unit: "b3d5:3-4:241:2".into(),
                state: state_digest(raw),
                raw: raw.into(),
            }))
            .unwrap()
        };
        let parsed = |line: &[u8]| match Response::parse(line).map(|r| r.body) {
            Some(Body::Read { raw, .. }) => raw.decode(),
            _ => None,
        };
        assert!(raw.keys.is_some());
        assert_eq!(parsed(&response(&raw)), Some(raw.clone()));
        let older = RawLighting { keys: None, ..raw };
        let line = response(&older);
        assert!(!String::from_utf8_lossy(&line).contains("keys"));
        assert_eq!(parsed(&line), Some(older));
        let mut short = WireRaw::from(&read_raw(&mut device).unwrap());
        short.keys.as_mut().unwrap().pop();
        assert_eq!(short.decode(), None);
        // Duas leituras e o desfecho cabem no limite de uma linha.
        assert!(line.len() + 2 * PALETTE_BYTES * 2 < 8192);
    }

    #[test]
    fn malformed_or_foreign_lines_are_rejected() {
        let raw = WireRaw::from(&read_raw(&mut BenchDevice::spectrum()).unwrap());
        let good = Response::new(Body::Read {
            unit: "b3d5:3-4:241:2".into(),
            state: state_digest(&raw.decode().unwrap()),
            raw: raw.clone(),
        });
        assert!(Response::parse(&serde_json::to_vec(&good).unwrap()).is_some());
        let mut wrong_digest = good.clone();
        if let Body::Read { state, .. } = &mut wrong_digest.body {
            state.replace_range(0..1, "x");
        }
        let mut short = good.clone();
        if let Body::Read { raw, .. } = &mut short.body {
            raw.records[1].pop();
        }
        let mut slot = good.clone();
        if let Body::Read { raw, .. } = &mut slot.body {
            raw.slot = 1;
        }
        let mut unit = good.clone();
        if let Body::Read { unit, .. } = &mut unit.body {
            *unit = "../../dev/hidraw0".into();
        }
        // Resposta de um auxiliar da 07.5 (protocolo 1): recusada.
        let mut version = good;
        version.version = 1;
        for bad in [wrong_digest, short, slot, unit, version] {
            assert!(Response::parse(&serde_json::to_vec(&bad).unwrap()).is_none());
        }
        for line in [&b""[..], b"{}", b"not json", &[b' '; 9000]] {
            assert!(Response::parse(line).is_none());
        }
        let old = br#"{"version":1,"result":"refused","reason":"rate_limited"}"#;
        assert!(Response::parse(old).is_none());
        let refused = br#"{"version":2,"result":"refused","reason":"rate_limited"}"#;
        assert_eq!(
            Response::parse(refused).unwrap().body,
            Body::Refused {
                reason: Refusal::RateLimited
            }
        );
    }
}
