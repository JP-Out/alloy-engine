//! Intenções da tela de Iluminação e o que pode ser escrito sobre um snapshot
//! confirmado (Etapa 07.5).
//!
//! A interface envia uma [`Intent`] por gesto concluído. [`resolve`] a traduz
//! em uma única [`Change`] semântica, validada contra os bytes lidos e a
//! evidência ([`writing::plan`]). [`access`] diz à interface, para o snapshot
//! atual, quais efeitos, níveis e campos estão liberados: controles fora dessa
//! lista ficam indisponíveis.
//!
//! O interruptor de iluminação só existe onde brilho zero equivale a apagado
//! com evidência (Spectrum). Desligar grava brilho 0; religar restaura o último
//! brilho positivo confirmado nesta unidade, guardado pelo Alloy fora do
//! teclado. Sem referência válida, religar é recusado e a interface pede um
//! nível positivo liberado.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    FieldKind,
    reading::RawLighting,
    writing::{
        self, Change, Fault, Refusal, SELECTABLE_EFFECTS, WRITE_SLOT, color_writable, level_domain,
        zero_turns_off,
    },
};

/// Intenção de um gesto concluído na interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "VataIntent")]
pub enum Intent {
    Effect {
        id: u8,
    },
    Brightness {
        value: u8,
    },
    Speed {
        value: u8,
    },
    Color {
        r: u8,
        g: u8,
        b: u8,
    },
    /// Interruptor: desligar grava brilho 0, religar restaura o último
    /// brilho positivo confirmado (só onde zero equivale a apagado).
    Lighting {
        on: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataToggleAccess")]
pub struct ToggleAccess {
    /// Brilho lido acima de zero.
    pub lit: bool,
    /// Nível para religar, quando há referência válida.
    pub restore: Option<u8>,
}

/// O que pode ser escrito sobre o snapshot confirmado atual.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataWriteAccess")]
pub struct WriteAccess {
    /// Efeitos com seleção validada (inclui o atual, que não gera escrita).
    pub effects: Vec<u8>,
    /// Níveis de brilho liberados no modo atual. Vazio: indisponível.
    pub brightness: Vec<u8>,
    pub speed: Vec<u8>,
    /// Cor global das teclas no Sólido.
    pub color: bool,
    pub toggle: Option<ToggleAccess>,
}

/// Resultado da última intenção.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "VataWriteResult")]
pub enum WriteResult {
    Confirmed {
        intent: Intent,
    },
    /// Nada foi enviado ao teclado.
    Refused {
        intent: Intent,
        reason: Refusal,
    },
    /// Algo foi enviado e a confirmação falhou: a conexão fica bloqueada
    /// para escrita até a reconexão física.
    Unconfirmed {
        intent: Intent,
        fault: Fault,
    },
}

/// Estado das escritas publicado com o estado do VATA.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "VataWriteState")]
pub struct WriteState {
    /// Este processo tem a capacidade de escrita.
    pub enabled: bool,
    /// Liberado sobre o snapshot atual; `None` sem snapshot confirmado,
    /// com operação pendente ou com a conexão bloqueada.
    pub access: Option<WriteAccess>,
    pub pending: Option<Intent>,
    pub last: Option<WriteResult>,
}

fn record(raw: &RawLighting) -> Option<&[u8]> {
    (raw.active_slot.index() == WRITE_SLOT).then(|| raw.records[usize::from(WRITE_SLOT)].as_slice())
}

/// Último brilho positivo utilizável para religar.
fn valid_restore(mode: u8, restore: Option<u8>) -> Option<u8> {
    restore.filter(|value| *value > 0 && level_domain(mode, FieldKind::Brightness).contains(value))
}

/// Referência a guardar depois de uma leitura confirmada: o brilho positivo
/// do modo cujo zero apaga a iluminação.
pub fn restore_reference(raw: &RawLighting) -> Option<u8> {
    let record = record(raw)?;
    let (mode, brightness) = (record[0], record[1]);
    (zero_turns_off(mode) && brightness > 0).then_some(brightness)
}

pub fn access(raw: &RawLighting, restore: Option<u8>) -> Option<WriteAccess> {
    let record = record(raw)?;
    let mode = record[0];
    if matches!(super::fields_for(mode), super::ModeFields::Unknown { .. }) {
        return None;
    }
    Some(WriteAccess {
        effects: SELECTABLE_EFFECTS.to_vec(),
        brightness: level_domain(mode, FieldKind::Brightness).to_vec(),
        speed: level_domain(mode, FieldKind::Speed).to_vec(),
        color: color_writable(mode) && record[4] == 0,
        toggle: zero_turns_off(mode).then(|| ToggleAccess {
            lit: record[1] > 0,
            restore: if record[1] > 0 {
                None
            } else {
                valid_restore(mode, restore)
            },
        }),
    })
}

/// Traduz a intenção em uma mudança validada contra o estado lido.
pub fn resolve(intent: Intent, raw: &RawLighting, restore: Option<u8>) -> Result<Change, Refusal> {
    let record = record(raw).ok_or(Refusal::Slot)?;
    let mode = record[0];
    let change = match intent {
        Intent::Effect { id } => Change::Effect { id },
        Intent::Brightness { value } => Change::Brightness { value },
        Intent::Speed { value } => Change::Speed { value },
        Intent::Color { r, g, b } => Change::Color { r, g, b },
        Intent::Lighting { on } => {
            if !zero_turns_off(mode) {
                return Err(Refusal::NotPermitted);
            }
            match (on, record[1] > 0) {
                (false, true) => Change::Brightness { value: 0 },
                (true, false) => Change::Brightness {
                    value: valid_restore(mode, restore).ok_or(Refusal::NoRestore)?,
                },
                _ => return Err(Refusal::NoChange),
            }
        }
    };
    writing::plan(change, raw)?;
    Ok(change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vata::{fixture::BenchDevice, reading::read_raw};

    fn spectrum(brightness: u8) -> RawLighting {
        let mut raw = read_raw(&mut BenchDevice::spectrum()).unwrap();
        raw.records[0][1] = brightness;
        raw
    }

    #[test]
    fn access_lists_only_the_evidence_of_the_current_mode() {
        let lit = access(&spectrum(5), None).unwrap();
        assert_eq!(lit.effects, [4, 6, 12, 20]);
        assert_eq!(lit.brightness, [0, 1, 2, 3, 4, 5]);
        assert_eq!(lit.speed, [3, 4]);
        assert!(!lit.color);
        assert_eq!(
            lit.toggle,
            Some(ToggleAccess {
                lit: true,
                restore: None
            })
        );
        let solid = access(&read_raw(&mut BenchDevice::solid()).unwrap(), None).unwrap();
        assert!(solid.brightness.is_empty() && solid.speed.is_empty());
        assert!(solid.color);
        assert_eq!(solid.toggle, None, "o toggle não é generalizado");
        let mut unknown = spectrum(5);
        unknown.records[0][0] = 19;
        assert_eq!(access(&unknown, None), None);
        let mut other_slot = spectrum(5);
        other_slot.active_slot = crate::vata::protocol::Slot::new(1).unwrap();
        assert_eq!(access(&other_slot, None), None);
    }

    #[test]
    fn the_spectrum_toggle_writes_zero_and_restores_the_last_positive_level() {
        assert_eq!(restore_reference(&spectrum(4)), Some(4));
        assert_eq!(restore_reference(&spectrum(0)), None);
        assert_eq!(
            resolve(Intent::Lighting { on: false }, &spectrum(4), None),
            Ok(Change::Brightness { value: 0 })
        );
        assert_eq!(
            resolve(Intent::Lighting { on: true }, &spectrum(0), Some(4)),
            Ok(Change::Brightness { value: 4 })
        );
        // Sem referência, ou referência fora dos níveis liberados: não supõe 5.
        assert_eq!(
            resolve(Intent::Lighting { on: true }, &spectrum(0), None),
            Err(Refusal::NoRestore)
        );
        assert_eq!(
            resolve(Intent::Lighting { on: true }, &spectrum(0), Some(7)),
            Err(Refusal::NoRestore)
        );
        assert_eq!(
            access(&spectrum(0), Some(7)).unwrap().toggle,
            Some(ToggleAccess {
                lit: false,
                restore: None
            })
        );
        assert_eq!(
            access(&spectrum(0), Some(5)).unwrap().toggle,
            Some(ToggleAccess {
                lit: false,
                restore: Some(5)
            })
        );
        assert_eq!(
            resolve(Intent::Lighting { on: true }, &spectrum(5), Some(5)),
            Err(Refusal::NoChange)
        );
        let solid = read_raw(&mut BenchDevice::solid()).unwrap();
        assert_eq!(
            resolve(Intent::Lighting { on: false }, &solid, None),
            Err(Refusal::NotPermitted)
        );
    }

    #[test]
    fn intents_are_validated_by_the_write_plan() {
        let raw = spectrum(5);
        assert_eq!(
            resolve(Intent::Brightness { value: 25 }, &raw, None),
            Err(Refusal::OutOfDomain)
        );
        assert_eq!(
            resolve(Intent::Effect { id: 6 }, &raw, None),
            Ok(Change::Effect { id: 6 })
        );
        assert_eq!(
            resolve(Intent::Color { r: 1, g: 2, b: 3 }, &raw, None),
            Err(Refusal::NotPermitted)
        );
    }
}
