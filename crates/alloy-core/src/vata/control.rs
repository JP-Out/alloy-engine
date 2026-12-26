//! Intenções da tela de Iluminação e o que pode ser escrito sobre um snapshot
//! confirmado (Etapa 07.5).
//!
//! A interface envia uma [`Intent`] por gesto concluído. [`access`] é o
//! contrato: diz, para o snapshot atual e a referência de religar, quais
//! efeitos, níveis e campos estão liberados e se a iluminação está apagada e
//! bloqueada. [`resolve`] impõe o mesmo contrato antes de traduzir a intenção
//! em uma única [`Change`] validada contra os bytes lidos ([`writing::plan`]).
//! A interface só desenha o que [`access`] devolve; não há regra paralela.
//!
//! **Interruptor.** Existe onde brilho zero equivale a apagado com evidência
//! ([`zero_turns_off`]: todos os do catálogo). Desligar grava brilho 0; religar
//! grava a referência, o último brilho positivo confirmado do slot 0, guardado
//! pelo Alloy fora do teclado. O brilho é um byte por slot no firmware (a troca
//! de efeito o preserva), por isso a referência também é por slot.
//!
//! **Brilho mínimo (REF-039).** Onde zero apaga, o controle de brilho começa no
//! menor nível positivo ([`offered_levels`]): apagar é só do interruptor, e
//! [`resolve`] recusa uma intenção de brilho zero.
//!
//! **Bloqueio.** Apagada e religável, só o interruptor altera o teclado: os
//! demais campos ficam visíveis e desabilitados (especificação do toggle). O
//! bloqueio só existe quando o interruptor pode religar; sem referência válida
//! o brilho continua editável. Assim nenhum estado apagado é um beco sem
//! saída, e qualquer estado liberado (inclusive o original, Sólido apagado)
//! é alcançável pela própria interface: religar, ajustar, desligar.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    FieldKind, PALETTE_OFFSET,
    keys::KeyColors,
    reading::{DirectionChoice, RawLighting},
    speed_level, speed_raw,
    writing::{
        self, Change, Fault, Refusal, SELECTABLE_EFFECTS, WRITE_SLOT, color_writable,
        direction_writable, keys_writable, level_domain, palette_writable, zero_turns_off,
    },
};

/// Intenção de um gesto concluído na interface.
// `Copy` vale mais que os 300 bytes: há uma intenção por vez.
#[allow(clippy::large_enum_variant)]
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
    /// Nível exibido, que cresce com a rapidez ([`super::speed_level`]); o
    /// núcleo o converte no byte bruto antes de validar.
    Speed {
        value: u8,
    },
    Direction {
        choice: DirectionChoice,
    },
    Color {
        r: u8,
        g: u8,
        b: u8,
    },
    /// Posição da paleta do Surmount.
    Palette {
        position: u8,
    },
    /// Cor de todas as teclas, do botão "Gravar no teclado".
    Keys {
        #[ts(type = "string")]
        colors: KeyColors,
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
    /// Níveis de velocidade exibidos, crescentes com a rapidez. Vazio:
    /// indisponível.
    pub speed: Vec<u8>,
    /// Direção, onde o efeito a oferece.
    pub direction: bool,
    /// Cor global das teclas, onde o efeito a oferece.
    pub color: bool,
    /// Paleta do Surmount.
    pub palette: bool,
    /// Cor de cada tecla, no Customizável.
    pub keys: bool,
    pub toggle: Option<ToggleAccess>,
    /// Apagada e religável: só o interruptor está liberado; os demais campos
    /// ficam visíveis e desabilitados, com o brilho exibindo a referência.
    pub locked: bool,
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
    /// Cores das teclas de antes da primeira gravação pelo Alloy.
    #[ts(type = "string | null")]
    pub original_keys: Option<KeyColors>,
}

fn record(raw: &RawLighting) -> Option<&[u8]> {
    (raw.active_slot.index() == WRITE_SLOT).then(|| raw.records[usize::from(WRITE_SLOT)].as_slice())
}

/// Último brilho positivo utilizável para religar.
fn valid_restore(mode: u8, restore: Option<u8>) -> Option<u8> {
    restore.filter(|value| *value > 0 && level_domain(mode, FieldKind::Brightness).contains(value))
}

/// Referência a guardar depois de uma leitura confirmada: o brilho positivo
/// do slot 0 num modo cujo zero apaga a iluminação.
pub fn restore_reference(raw: &RawLighting) -> Option<u8> {
    let record = record(raw)?;
    let (mode, brightness) = (record[0], record[1]);
    (zero_turns_off(mode) && level_domain(mode, FieldKind::Brightness).contains(&brightness))
        .then_some(brightness)
        .filter(|value| *value > 0)
}

/// Interruptor do registro, só onde zero apaga.
fn switch(record: &[u8], restore: Option<u8>) -> Option<ToggleAccess> {
    let mode = record[0];
    let lit = record[1] > 0;
    zero_turns_off(mode).then(|| ToggleAccess {
        lit,
        restore: if lit {
            None
        } else {
            valid_restore(mode, restore)
        },
    })
}

/// Apagada e religável: só o interruptor altera o teclado.
fn locked(toggle: Option<ToggleAccess>) -> bool {
    toggle.is_some_and(|toggle| !toggle.lit && toggle.restore.is_some())
}

/// Níveis que o controle de um campo oferece, em ordem crescente: os liberados
/// por [`level_domain`], com a velocidade no nível exibido e sem o brilho zero
/// onde ele apaga a iluminação (isso cabe ao interruptor).
pub fn offered_levels(mode: u8, kind: FieldKind) -> Vec<u8> {
    let mut levels: Vec<u8> = level_domain(mode, kind)
        .iter()
        .filter_map(|raw| match kind {
            FieldKind::Speed => speed_level(*raw),
            FieldKind::Brightness if *raw == 0 && zero_turns_off(mode) => None,
            _ => Some(*raw),
        })
        .collect();
    levels.sort_unstable();
    levels
}

pub fn access(raw: &RawLighting, restore: Option<u8>) -> Option<WriteAccess> {
    let record = record(raw)?;
    let mode = record[0];
    if matches!(super::fields_for(mode), super::ModeFields::Unknown { .. }) {
        return None;
    }
    let toggle = switch(record, restore);
    Some(WriteAccess {
        effects: SELECTABLE_EFFECTS.to_vec(),
        brightness: offered_levels(mode, FieldKind::Brightness),
        speed: offered_levels(mode, FieldKind::Speed),
        direction: direction_writable(mode, record[3]),
        color: color_writable(mode) && record[4] == 0,
        palette: palette_writable(mode, record[usize::from(PALETTE_OFFSET)]),
        keys: keys_writable(raw),
        toggle,
        locked: locked(toggle),
    })
}

/// Traduz a intenção em uma mudança validada contra o estado lido e contra o
/// contrato de [`access`].
pub fn resolve(intent: Intent, raw: &RawLighting, restore: Option<u8>) -> Result<Change, Refusal> {
    let record = record(raw).ok_or(Refusal::Slot)?;
    let toggle = switch(record, restore);
    let change = match intent {
        Intent::Lighting { on } => {
            let toggle = toggle.ok_or(Refusal::NotPermitted)?;
            match (on, toggle.lit) {
                (false, true) => Change::Brightness { value: 0 },
                (true, false) => Change::Brightness {
                    value: toggle.restore.ok_or(Refusal::NoRestore)?,
                },
                _ => return Err(Refusal::NoChange),
            }
        }
        _ if locked(toggle) => return Err(Refusal::LightingOff),
        Intent::Effect { id } => Change::Effect { id },
        Intent::Brightness { value: 0 } if toggle.is_some() => return Err(Refusal::OutOfDomain),
        Intent::Brightness { value } => Change::Brightness { value },
        Intent::Speed { value } => Change::Speed {
            value: speed_raw(value).ok_or(Refusal::OutOfDomain)?,
        },
        Intent::Direction { choice } => Change::Direction { choice },
        Intent::Color { r, g, b } => Change::Color { r, g, b },
        Intent::Palette { position } => Change::Palette { position },
        Intent::Keys { colors } => Change::Keys { colors },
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
        assert_eq!(lit.effects, crate::vata::EFFECT_IDS);
        assert_eq!(lit.brightness, [1, 2, 3, 4, 5]);
        assert_eq!(lit.speed, [0, 1, 2, 3, 4, 5]);
        assert!(!lit.color);
        assert_eq!(
            lit.toggle,
            Some(ToggleAccess {
                lit: true,
                restore: None
            })
        );
        assert!(!lit.locked);
        let solid = access(&read_raw(&mut BenchDevice::solid()).unwrap(), None).unwrap();
        assert_eq!(solid.brightness, [1, 2, 3, 4, 5]);
        assert!(solid.speed.is_empty());
        assert!(solid.color);
        assert_eq!(
            solid.toggle,
            Some(ToggleAccess {
                lit: true,
                restore: None
            }),
            "zero apaga também no Sólido"
        );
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
    }

    /// Sólido, brilho 0, velocidade 3, direção `ff`, flag 0, branco: o
    /// estado original desta unidade.
    fn original() -> RawLighting {
        let mut raw = read_raw(&mut BenchDevice::solid()).unwrap();
        raw.records[0][..8].copy_from_slice(&[0x06, 0x00, 0x03, 0xff, 0x00, 0xff, 0xff, 0xff]);
        raw
    }

    fn with(base: &RawLighting, bytes: [u8; 8]) -> RawLighting {
        let mut raw = base.clone();
        raw.records[0][..8].copy_from_slice(&bytes);
        raw
    }

    #[test]
    fn while_dark_and_restorable_only_the_switch_writes() {
        for raw in [
            spectrum(0),
            with(&original(), [6, 0, 3, 0xff, 0, 0xff, 0, 0]),
        ] {
            let access = access(&raw, Some(5)).unwrap();
            assert!(access.locked);
            for intent in [
                Intent::Effect { id: 12 },
                Intent::Brightness { value: 3 },
                Intent::Speed { value: 4 },
                Intent::Direction {
                    choice: DirectionChoice::Second,
                },
                Intent::Color { r: 1, g: 2, b: 3 },
                Intent::Palette { position: 1 },
            ] {
                assert_eq!(
                    resolve(intent, &raw, Some(5)),
                    Err(Refusal::LightingOff),
                    "{intent:?}"
                );
            }
            assert_eq!(
                resolve(Intent::Lighting { on: true }, &raw, Some(5)),
                Ok(Change::Brightness { value: 5 })
            );
        }
        // Sem referência: não bloqueia, e o brilho escolhe um nível positivo.
        let raw = original();
        let free = access(&raw, None).unwrap();
        assert!(!free.locked);
        assert_eq!(free.toggle.unwrap().restore, None);
        assert_eq!(
            resolve(Intent::Brightness { value: 5 }, &raw, None),
            Ok(Change::Brightness { value: 5 })
        );
    }

    #[test]
    fn the_lock_exists_only_when_the_switch_can_turn_the_lighting_on() {
        let base = original();
        for mode in crate::vata::EFFECT_IDS {
            for brightness in 0..=6 {
                for restore in [None, Some(0), Some(1), Some(3), Some(5), Some(7)] {
                    let raw = with(&base, [mode, brightness, 3, 0xff, 0, 0xff, 0xff, 0xff]);
                    let Some(access) = access(&raw, restore) else {
                        continue;
                    };
                    let on = resolve(Intent::Lighting { on: true }, &raw, restore);
                    assert_eq!(access.locked, on.is_ok(), "{mode} {brightness} {restore:?}");
                    if access.toggle.is_some_and(|t| !t.lit) && !access.locked {
                        // Apagado sem referência: um nível positivo continua liberado.
                        assert!(
                            access.brightness.iter().any(|level| *level > 0),
                            "{mode} {brightness} {restore:?}"
                        );
                    }
                }
            }
        }
    }

    /// Percorre os estados alcançáveis só pelas intenções da interface, com a
    /// referência atualizada a cada estado confirmado, como faz o aplicativo.
    fn reachable(start: &RawLighting, restore: Option<u8>, target: &RawLighting) -> bool {
        use std::collections::{HashSet, VecDeque};
        let mut intents = vec![
            Intent::Lighting { on: true },
            Intent::Lighting { on: false },
            Intent::Color {
                r: 0xff,
                g: 0xff,
                b: 0xff,
            },
        ];
        intents.extend(SELECTABLE_EFFECTS.map(|id| Intent::Effect { id }));
        intents.extend((0..=5).map(|value| Intent::Brightness { value }));
        intents.extend((0..=5).map(|value| Intent::Speed { value }));
        intents.extend(
            [DirectionChoice::First, DirectionChoice::Second]
                .map(|choice| Intent::Direction { choice }),
        );
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([(start.clone(), restore)]);
        while let Some((raw, restore)) = queue.pop_front() {
            if writing::same_state(&raw, target) {
                return true;
            }
            if !seen.insert((raw.records[0].clone(), restore)) {
                continue;
            }
            for intent in &intents {
                if let Ok(change) = resolve(*intent, &raw, restore) {
                    let after = writing::plan(change, &raw).unwrap().expected(&raw);
                    let restore = restore_reference(&after).or(restore);
                    queue.push_back((after, restore));
                }
            }
        }
        false
    }

    #[test]
    fn the_original_dark_state_is_reachable_from_every_released_state() {
        let target = original();
        let starts = [
            // Spectrum apagado com referência (o bloqueio do achado).
            (with(&target, [4, 0, 3, 0xff, 0, 0xff, 0xff, 0xff]), Some(5)),
            // Spectrum apagado sem referência (perfil novo).
            (with(&target, [4, 0, 3, 0xff, 0, 0xff, 0xff, 0xff]), None),
            (with(&target, [4, 2, 4, 0xff, 0, 0xff, 0xff, 0xff]), Some(2)),
            (with(&target, [6, 5, 3, 0xff, 0, 0x80, 0x80, 0x80]), Some(5)),
            (with(&target, [6, 0, 3, 0xff, 0, 0, 0, 0xff]), Some(3)),
            (with(&target, [12, 0, 3, 0xff, 0, 0xff, 0xff, 0xff]), None),
            (with(&target, [20, 5, 3, 0xff, 0, 0xff, 0xff, 0xff]), None),
            // Direção trocada na Corrida das Sombras, ainda nela ou já fora.
            (with(&target, [12, 5, 3, 0, 0, 0xff, 0xff, 0xff]), None),
            (with(&target, [4, 5, 3, 0, 0, 0xff, 0xff, 0xff]), Some(5)),
            // O próprio original, com e sem referência.
            (target.clone(), Some(5)),
            (target.clone(), None),
        ];
        for (start, restore) in starts {
            assert!(
                reachable(&start, restore, &target),
                "{:02x?} {restore:?}",
                &start.records[0][..8]
            );
        }
    }

    #[test]
    fn spectrum_speed_intents_are_levels_faster_upwards() {
        // Bancada: byte 3. Nível 5 grava o byte 0 (mais rápido) e nível 0 o
        // byte 5 (mais lento); o nível atual (2) não gera escrita.
        let raw = spectrum(5);
        for (level, byte) in [(0, 5), (1, 4), (3, 2), (4, 1)] {
            assert_eq!(
                resolve(Intent::Speed { value: level }, &raw, None),
                Ok(Change::Speed { value: byte }),
                "{level}"
            );
        }
        let five = resolve(Intent::Speed { value: 5 }, &raw, None);
        assert_eq!(five, Ok(Change::Speed { value: 0 }));
        assert_eq!(
            resolve(Intent::Speed { value: 2 }, &raw, None),
            Err(Refusal::NoChange)
        );
        // Níveis sem byte no Spectrum nunca chegam ao plano.
        for level in [6, 25, 255] {
            assert_eq!(
                resolve(Intent::Speed { value: level }, &raw, None),
                Err(Refusal::OutOfDomain),
                "{level}"
            );
        }
    }

    #[test]
    fn brightness_never_turns_the_lighting_off_only_the_switch_does() {
        for mode in crate::vata::EFFECT_IDS {
            for restore in [None, Some(3)] {
                let raw = with(&original(), [mode, 5, 3, 0xff, 0, 0xff, 0xff, 0xff]);
                assert_eq!(
                    resolve(Intent::Brightness { value: 0 }, &raw, restore),
                    Err(Refusal::OutOfDomain)
                );
                assert_eq!(
                    resolve(Intent::Lighting { on: false }, &raw, restore),
                    Ok(Change::Brightness { value: 0 })
                );
            }
        }
    }

    /// O contrato publicado e a validação aceitam os mesmos níveis, e o
    /// catálogo informa a mesma escala.
    #[test]
    fn every_offered_level_resolves_and_no_other_does() {
        for id in crate::vata::EFFECT_IDS {
            let raw = with(&original(), [id, 25, 25, 0xff, 0, 0xff, 0xff, 0xff]);
            let access = access(&raw, None).unwrap();
            for field in &crate::vata::effect(id).unwrap().fields {
                let offered = match field.kind {
                    FieldKind::Brightness => &access.brightness,
                    FieldKind::Speed => &access.speed,
                    _ => {
                        assert!(field.levels.is_empty());
                        continue;
                    }
                };
                assert_eq!(&field.levels, offered, "{id} {:?}", field.kind);
                assert!(offered.is_sorted());
                for value in 0..=u8::MAX {
                    let intent = match field.kind {
                        FieldKind::Speed => Intent::Speed { value },
                        _ => Intent::Brightness { value },
                    };
                    assert_eq!(
                        resolve(intent, &raw, None).is_ok(),
                        offered.contains(&value),
                        "{id} {intent:?}"
                    );
                }
            }
        }
    }

    /// REF-041: cada efeito libera só os controles que oferece, todos vistos no
    /// teclado; a direção, só a partir de um byte que a interface sabe devolver.
    #[test]
    fn every_effect_releases_exactly_the_controls_it_offers() {
        use DirectionChoice::{First, Second};
        let toward = |choice| Intent::Direction { choice };
        for id in crate::vata::EFFECT_IDS {
            let raw = with(&original(), [id, 5, 3, 0xff, 0, 0xff, 0, 0]);
            let access = access(&raw, None).unwrap();
            let effect = crate::vata::effect(id).unwrap();
            let offers = |kind| effect.fields.iter().any(|field| field.kind == kind);
            assert_eq!(access.brightness, [1, 2, 3, 4, 5], "{id}");
            assert_eq!(!access.speed.is_empty(), offers(FieldKind::Speed), "{id}");
            assert_eq!(access.color, offers(FieldKind::Color), "{id}");
            assert_eq!(access.direction, offers(FieldKind::Direction), "{id}");
            assert_eq!(access.palette, offers(FieldKind::Palette), "{id}");
            assert_eq!(
                resolve(Intent::Palette { position: 3 }, &raw, None),
                if id == 17 {
                    Ok(Change::Palette { position: 3 })
                } else {
                    Err(Refusal::NotPermitted)
                },
                "{id}"
            );
            assert!(access.toggle.is_some_and(|toggle| toggle.lit), "{id}");
            assert_eq!(
                resolve(toward(Second), &raw, None),
                if access.direction {
                    Ok(Change::Direction { choice: Second })
                } else {
                    Err(Refusal::NotPermitted)
                },
                "{id}"
            );
        }
        let up = with(&original(), [12, 5, 3, 0xff, 0, 0xff, 0, 0]);
        assert_eq!(resolve(toward(First), &up, None), Err(Refusal::NoChange));
        let odd = with(&original(), [12, 5, 3, 0x7f, 0, 0xff, 0, 0]);
        assert!(!access(&odd, None).unwrap().direction);
        assert_eq!(
            resolve(toward(First), &odd, None),
            Err(Refusal::NotPermitted)
        );
        // O byte 0 é a velocidade mais rápida.
        let access = access(&up, Some(5)).unwrap();
        assert_eq!(access.brightness, [1, 2, 3, 4, 5]);
        assert_eq!(access.speed, [0, 1, 2, 3, 4, 5]);
        assert!(access.toggle.is_some_and(|toggle| toggle.lit));
        assert_eq!(
            resolve(Intent::Speed { value: 5 }, &up, None),
            Ok(Change::Speed { value: 0 })
        );
        assert_eq!(
            resolve(Intent::Lighting { on: false }, &up, None),
            Ok(Change::Brightness { value: 0 })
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

    /// Roteiro da paleta pela tela (TESTING.md): sete gravações, uma por
    /// gesto, e o registro volta ao original.
    #[test]
    fn the_palette_session_returns_the_original_in_seven_writes() {
        let start = with(&original(), [6, 5, 0, 0, 0, 0x5b, 0x38, 0x0a]);
        let gestures = [
            Intent::Effect { id: 17 },
            Intent::Palette { position: 3 },
            Intent::Palette { position: 0 },
            Intent::Effect { id: 3 },
            Intent::Speed { value: 0 },
            Intent::Speed { value: 5 },
            Intent::Effect { id: 6 },
        ];
        assert_eq!(start.records[0][usize::from(PALETTE_OFFSET)], 0);
        let mut raw = start.clone();
        for intent in gestures {
            let change = resolve(intent, &raw, Some(5)).unwrap();
            raw = writing::plan(change, &raw).unwrap().expected(&raw);
        }
        assert_eq!(raw, start);
    }
}
