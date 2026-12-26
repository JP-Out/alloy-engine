//! Escritas semânticas da iluminação do VATA PRO (Etapa 07.5).
//!
//! Só existem sete mudanças ([`Change`]): seleção de efeito, brilho,
//! velocidade, direção, cor global das teclas, paleta do Surmount e
//! cor de cada tecla no Customizável. Cada uma é validada contra o estado
//! **lido** do teclado e contra a evidência de bancada do modo, do campo e do
//! valor ([`plan`]). Não há construtor de relatório a partir de bytes livres:
//! o único caminho de escrita é a transação documentada `01 → 06 → 02`, com o
//! intervalo de 10 ms antes de `02` (`11` no lugar de `06` para as teclas), restrita ao slot 0 (o único ensaiado).
//!
//! [`apply`] lê o estado, confere a expectativa do chamador, monta o plano,
//! executa a transação uma única vez (sem repetição automática), relê e
//! compara: os campos planejados precisam ter mudado e todos os demais bytes
//! dos três registros, da paleta por tecla e o slot ativo precisam continuar iguais. Toda escrita
//! é tratada como potencialmente persistente.
//!
//! Domínios: somente valores com evidência nesta unidade
//! (`diagnosticos/redragon/testes/RESULTADOS.md`). O intervalo 0–25 do
//! configurador oficial não amplia o domínio físico.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::{
    FieldKind, ModeFields, PALETTE_OFFSET, PALETTE_POSITIONS, fields_for,
    identity::REPORT_ID,
    keys::{self, KeyColors},
    protocol::{RECORD_LENGTH, REPORT_SIZE},
    reading::{DirectionChoice, PaletteReading, RawLighting, ReportTransport, read_raw},
};

/// Único slot com escrita ensaiada.
pub const WRITE_SLOT: u8 = 0;
/// Efeitos cuja seleção foi confirmada por escrita e releitura: todos os do
/// catálogo (ensaio de 24/12/2026, TESTING.md).
pub const SELECTABLE_EFFECTS: [u8; 19] = super::EFFECT_IDS;
/// Pausa do configurador oficial antes de encerrar a transação.
pub const CLOSE_DELAY: Duration = Duration::from_millis(10);

const OPEN: u8 = 0x01;
const CLOSE: u8 = 0x02;
const SET: u8 = 0x06;
const SET_KEYS: u8 = 0x11;

const EFFECT: u8 = 0;
const BRIGHTNESS: u8 = 1;
const SPEED: u8 = 2;
const DIRECTION: u8 = 3;
const COLOR_FLAG: u8 = 4;
const COLOR: u8 = 5;

/// Mudança semântica pedida. Nenhuma outra existe.
// `Copy` vale mais que os 300 bytes: há uma mudança por vez.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "VataChange")]
pub enum Change {
    Effect {
        id: u8,
    },
    Brightness {
        value: u8,
    },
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
    Palette {
        position: u8,
    },
    /// Todas as teclas de uma vez: o firmware grava na flash a cada relatório,
    /// então só vão os blocos que mudam.
    Keys {
        #[ts(type = "string")]
        colors: KeyColors,
    },
}

/// Níveis com escrita e releitura confirmadas, por modo e campo.
///
/// - Spectrum (4): brilho 0–5 por releitura, 5 → 0 → 5 visto (apagou e
///   restaurou); velocidade nos bytes 0–5 do firmware 0105 (de 6 em diante o
///   ciclo congela), extremos escritos, relidos e vistos a olho. Os bytes são brutos;
///   a interface os vê como nível invertido ([`super::speed_level`]).
/// - Sólido (6): brilho 0–5 escrito e relido no gate 6, com 0 apagado e a
///   mudança de nível vista a olho; mesma tabela de brilho no firmware.
/// - Os outros 17: brilho 0, 1 e 5 e, onde existe, velocidade 0 e 5 escritos,
///   relidos e vistos em 24/12/2026. Brilho 2 a 4 vem da tabela única do
///   firmware; velocidade 1 a 4, do intervalo entre os extremos.
pub fn level_domain(mode: u8, kind: FieldKind) -> &'static [u8] {
    let released = match kind {
        FieldKind::Brightness => super::name(mode).is_some(),
        FieldKind::Speed => super::controls(mode).speed,
        _ => false,
    };
    if released { &[0, 1, 2, 3, 4, 5] } else { &[] }
}

/// Cor global das teclas, onde o efeito a oferece, com flag de cor variável `0`
/// (o caminho de cor fixa do configurador, visto com vermelho e azul em cada
/// efeito).
pub fn color_writable(mode: u8) -> bool {
    super::controls(mode).color
}

/// Direção, onde o efeito a oferece: o par `0xff`/`0x00` foi escrito, relido e
/// visto em cada um (TESTING.md). Um byte lido fora do par não é substituído,
/// porque a interface não saberia devolvê-lo.
pub fn direction_writable(mode: u8, raw: u8) -> bool {
    super::controls(mode).direction.is_some() && DirectionChoice::of(raw).is_some()
}

/// Paleta, só no Surmount: as quatro posições foram escritas, relidas e vistas
/// (TESTING.md). Como na direção, um byte lido fora delas não é substituído.
pub fn palette_writable(mode: u8, raw: u8) -> bool {
    super::controls(mode).palette && PaletteReading::of(raw).position.is_some()
}

/// Cor por tecla, só no Customizável e com a paleta atual lida. A troca do Esc
/// foi escrita, relida e vista; as outras teclas esperam o ensaio (TESTING.md).
pub fn keys_writable(raw: &RawLighting) -> bool {
    raw.records[usize::from(WRITE_SLOT)][usize::from(EFFECT)] == keys::EFFECT && raw.keys.is_some()
}

pub use super::zero_turns_off;

/// Por que uma mudança foi recusada. Em todos os casos nada foi enviado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataWriteRefusal")]
pub enum Refusal {
    /// A leitura anterior à escrita falhou.
    Unreadable,
    /// O estado lido difere do snapshot em que a intenção se baseou.
    Stale,
    /// O slot ativo não é o slot ensaiado.
    Slot,
    /// O efeito atual não está no catálogo.
    UnknownEffect,
    /// O modo atual não tem escrita validada para o campo, ou o efeito
    /// pedido não tem seleção validada.
    NotPermitted,
    /// Valor fora dos níveis com evidência.
    OutOfDomain,
    /// O valor pedido já é o atual: nenhuma transação é necessária.
    NoChange,
    /// A flag de cor variável lida não é `0`.
    ColorFlag,
    /// Identidade, revisão, interface, descritor ou nó aberto divergentes.
    Identity,
    /// Nenhuma unidade compatível conectada.
    Unavailable,
    /// Mais de uma unidade compatível conectada.
    Ambiguous,
    /// A unidade em uso por outra invocação do auxiliar.
    Busy,
    /// Limite de frequência do auxiliar.
    RateLimited,
    /// O usuário não tem sessão local ativa no assento do teclado.
    NoSession,
    /// Ambiente de execução inseguro ou incompleto (instalação, limites).
    Environment,
    /// Invocação fora da gramática do auxiliar.
    Usage,
    /// Religar sem um brilho positivo confirmado e liberado como referência.
    NoRestore,
    /// Iluminação apagada e religável: só o interruptor altera o teclado.
    LightingOff,
    /// Aplicativo: a segurança física compartilhada não está pronta.
    SafetyUnavailable,
    /// Aplicativo: outra instância do Alloy Engine detém a unidade.
    InUse,
    /// A conexão está bloqueada por uma escrita sem desfecho confirmado ou
    /// recusado, no aplicativo ou no próprio auxiliar, até a reconexão.
    Quarantined,
    /// Aplicativo: o registro durável da intenção não pôde ser gravado.
    Record,
    /// Aplicativo: o auxiliar não está instalado com as permissões esperadas.
    HelperUnavailable,
    /// Aplicativo: outra intenção ainda está pendente.
    Pending,
}

/// Anomalia depois que algo foi enviado. O resultado é desconhecido: a
/// escrita pode ter sido aplicada e gravada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "VataWriteFault")]
pub enum Fault {
    /// Sem resposta, desconexão ou erro de E/S durante a transação.
    Transport,
    /// Resposta com report, tamanho ou eco inesperados.
    Response,
    /// Status de falha do firmware.
    DeviceStatus,
    /// A releitura depois da transação falhou.
    Readback,
    /// A releitura não corresponde ao plano (campo não aplicado ou outro byte
    /// alterado).
    Mismatch,
    /// O auxiliar terminou sem resultado (interrompido, sinal, limite).
    Interrupted,
}

/// Resultado de uma mudança.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Confirmed {
        before: RawLighting,
        after: RawLighting,
    },
    Refused {
        reason: Refusal,
    },
    Unconfirmed {
        fault: Fault,
        before: RawLighting,
        after: Option<RawLighting>,
    },
}

/// Bytes do slot 0 a gravar, em ordem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// No registro de iluminação.
    writes: Vec<(u8, Vec<u8>)>,
    /// Blocos da paleta por tecla.
    keys: Vec<(usize, Vec<u8>)>,
}

impl Plan {
    /// Estado esperado depois da transação: o anterior com os bytes planejados.
    pub fn expected(&self, before: &RawLighting) -> RawLighting {
        let mut expected = before.clone();
        let record = &mut expected.records[usize::from(WRITE_SLOT)];
        for (offset, data) in &self.writes {
            let start = usize::from(*offset);
            record[start..start + data.len()].copy_from_slice(data);
        }
        if let Some(palette) = &mut expected.keys {
            for (start, data) in &self.keys {
                palette[*start..start + data.len()].copy_from_slice(data);
            }
        }
        expected
    }

    /// Relatórios `06` e `11` do plano, para auditoria e testes.
    pub fn reports(&self) -> Vec<[u8; REPORT_SIZE]> {
        self.writes
            .iter()
            .map(|(offset, data)| {
                report(
                    SET,
                    u16::from(RECORD_LENGTH) * u16::from(WRITE_SLOT) + u16::from(*offset),
                    data,
                )
            })
            .chain(
                self.keys
                    .iter()
                    .map(|(offset, data)| report(SET_KEYS, *offset as u16, data)),
            )
            .collect()
    }
}

/// Valida a mudança contra o estado lido e a evidência do modo.
pub fn plan(change: Change, before: &RawLighting) -> Result<Plan, Refusal> {
    if before.active_slot.index() != WRITE_SLOT {
        return Err(Refusal::Slot);
    }
    let record = &before.records[usize::from(WRITE_SLOT)];
    if record.len() != usize::from(RECORD_LENGTH) {
        return Err(Refusal::Unreadable);
    }
    let mode = record[usize::from(EFFECT)];
    if matches!(fields_for(mode), ModeFields::Unknown { .. }) {
        return Err(Refusal::UnknownEffect);
    }
    let level = |kind, offset: u8, value: u8| {
        let domain = level_domain(mode, kind);
        if domain.is_empty() {
            Err(Refusal::NotPermitted)
        } else if !domain.contains(&value) {
            Err(Refusal::OutOfDomain)
        } else if record[usize::from(offset)] == value {
            Err(Refusal::NoChange)
        } else {
            Ok(vec![(offset, vec![value])])
        }
    };
    let mut blocks = Vec::new();
    let writes = match change {
        Change::Effect { id } => {
            if !SELECTABLE_EFFECTS.contains(&id) {
                return Err(Refusal::NotPermitted);
            }
            if id == mode {
                return Err(Refusal::NoChange);
            }
            vec![(EFFECT, vec![id])]
        }
        Change::Brightness { value } => level(FieldKind::Brightness, BRIGHTNESS, value)?,
        Change::Speed { value } => level(FieldKind::Speed, SPEED, value)?,
        Change::Direction { choice } => {
            let raw = record[usize::from(DIRECTION)];
            if !direction_writable(mode, raw) {
                return Err(Refusal::NotPermitted);
            }
            if raw == choice.raw() {
                return Err(Refusal::NoChange);
            }
            vec![(DIRECTION, vec![choice.raw()])]
        }
        Change::Color { r, g, b } => {
            if !color_writable(mode) {
                return Err(Refusal::NotPermitted);
            }
            if record[usize::from(COLOR_FLAG)] != 0 {
                return Err(Refusal::ColorFlag);
            }
            let start = usize::from(COLOR);
            if record[start..start + 3] == [r, g, b] {
                return Err(Refusal::NoChange);
            }
            // O seletor oficial de cor fixa envia a flag 0 antes da tripla.
            vec![(COLOR_FLAG, vec![0]), (COLOR, vec![r, g, b])]
        }
        Change::Palette { position } => {
            let raw = record[usize::from(PALETTE_OFFSET)];
            if !palette_writable(mode, raw) {
                return Err(Refusal::NotPermitted);
            }
            if position >= PALETTE_POSITIONS {
                return Err(Refusal::OutOfDomain);
            }
            if raw == position {
                return Err(Refusal::NoChange);
            }
            vec![(PALETTE_OFFSET, vec![position])]
        }
        Change::Keys { colors } => {
            let Some(palette) = before.keys.as_ref().filter(|_| keys_writable(before)) else {
                return Err(Refusal::NotPermitted);
            };
            let next = colors.over(palette);
            blocks = next
                .chunks(keys::BLOCK_BYTES)
                .zip(palette.chunks(keys::BLOCK_BYTES))
                .enumerate()
                .filter(|(_, (next, now))| next != now)
                .map(|(index, (next, _))| (index * keys::BLOCK_BYTES, next.to_vec()))
                .collect();
            if blocks.is_empty() {
                return Err(Refusal::NoChange);
            }
            Vec::new()
        }
    };
    Ok(Plan {
        writes,
        keys: blocks,
    })
}

/// Relatório de 64 bytes de um dos comandos da transação.
fn report(command: u8, offset: u16, data: &[u8]) -> [u8; REPORT_SIZE] {
    debug_assert!(matches!(command, OPEN | CLOSE | SET | SET_KEYS) && data.len() <= 56);
    let mut report = [0u8; REPORT_SIZE];
    report[0] = REPORT_ID;
    report[3] = command;
    report[4] = data.len() as u8;
    report[5..7].copy_from_slice(&offset.to_le_bytes());
    report[8..8 + data.len()].copy_from_slice(data);
    let sum: u16 = report[3..]
        .iter()
        .fold(0u16, |sum, byte| sum.wrapping_add(u16::from(*byte)));
    report[1..3].copy_from_slice(&sum.to_le_bytes());
    report
}

fn send<T: ReportTransport + ?Sized>(
    transport: &mut T,
    request: &[u8; REPORT_SIZE],
) -> Result<(), Fault> {
    let response = transport.exchange(request).map_err(|_| Fault::Transport)?;
    if response.len() != REPORT_SIZE || response[0] != REPORT_ID || response[1..7] != request[1..7]
    {
        return Err(Fault::Response);
    }
    if response[7] != 0 {
        return Err(Fault::DeviceStatus);
    }
    Ok(())
}

/// Slot ativo, os três registros e a paleta por tecla iguais. O bloco `03` não
/// entra: só o slot ativo tem semântica conhecida nele. A paleta só é lida no
/// Customizável: entrar nele ou sair dele não a compara.
pub fn same_state(a: &RawLighting, b: &RawLighting) -> bool {
    let keys = match (&a.keys, &b.keys) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    };
    a.active_slot == b.active_slot && a.records == b.records && keys
}

/// SHA-256 do slot ativo, dos três registros e da paleta lida, em hexadecimal. Identifica o
/// estado em que uma intenção se baseou; não é uma credencial.
pub fn state_digest(raw: &RawLighting) -> String {
    let mut hash = Sha256::new();
    hash.update([raw.active_slot.index()]);
    for record in &raw.records {
        hash.update(record);
    }
    if let Some(keys) = &raw.keys {
        hash.update(keys);
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Lê, confere a expectativa, valida e executa a mudança uma única vez.
pub fn apply<T: ReportTransport + ?Sized>(
    transport: &mut T,
    expected_state: &str,
    change: Change,
    pause: &mut dyn FnMut(Duration),
) -> Outcome {
    let Ok(before) = read_raw(transport) else {
        return Outcome::Refused {
            reason: Refusal::Unreadable,
        };
    };
    if state_digest(&before) != expected_state {
        return Outcome::Refused {
            reason: Refusal::Stale,
        };
    }
    match plan(change, &before) {
        Ok(plan) => execute(transport, before, &plan, pause),
        Err(reason) => Outcome::Refused { reason },
    }
}

/// Transação `01 → 06 ou 11… → 02`, sem repetição. Se `01` falhar, nada mais é
/// enviado; depois de um `01` aceito, `02` é sempre enviado (como no
/// configurador e nas sondas de bancada), mesmo que um relatório falhe.
pub fn execute<T: ReportTransport + ?Sized>(
    transport: &mut T,
    before: RawLighting,
    plan: &Plan,
    pause: &mut dyn FnMut(Duration),
) -> Outcome {
    let mut fault = None;
    match send(transport, &report(OPEN, 0, &[])) {
        Err(error) => fault = Some(error),
        Ok(()) => {
            for request in plan.reports() {
                if let Err(error) = send(transport, &request) {
                    fault = Some(error);
                    break;
                }
            }
            pause(CLOSE_DELAY);
            if let Err(error) = send(transport, &report(CLOSE, 0, &[])) {
                fault.get_or_insert(error);
            }
        }
    }
    let after = read_raw(transport).ok();
    let expected = plan.expected(&before);
    match (fault, after) {
        (None, Some(after)) if same_state(&after, &expected) => {
            Outcome::Confirmed { before, after }
        }
        (None, Some(after)) => Outcome::Unconfirmed {
            fault: Fault::Mismatch,
            before,
            after: Some(after),
        },
        (None, None) => Outcome::Unconfirmed {
            fault: Fault::Readback,
            before,
            after: None,
        },
        (Some(fault), after) => Outcome::Unconfirmed {
            fault,
            before,
            after,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vata::fixture::{BenchDevice, Inject};

    fn hex(bytes: &[u8]) -> String {
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn no_pause() -> impl FnMut(Duration) {
        |_| {}
    }

    fn state(device: &mut BenchDevice) -> (RawLighting, String) {
        let raw = read_raw(device).unwrap();
        let digest = state_digest(&raw);
        (raw, digest)
    }

    #[test]
    fn reports_match_the_documented_brightness_vectors() {
        // PROTOCOL.md, "Vetores confirmados no ensaio de brilho".
        assert_eq!(hex(&report(OPEN, 0, &[])[..8]), "04 01 00 01 00 00 00 00");
        assert_eq!(hex(&report(CLOSE, 0, &[])[..8]), "04 02 00 02 00 00 00 00");
        assert_eq!(
            hex(&report(SET, 1, &[0])[..9]),
            "04 08 00 06 01 01 00 00 00"
        );
        assert_eq!(
            hex(&report(SET, 1, &[4])[..9]),
            "04 0c 00 06 01 01 00 00 04"
        );
        assert_eq!(
            hex(&report(SET, 1, &[5])[..9]),
            "04 0d 00 06 01 01 00 00 05"
        );
        for request in [report(OPEN, 0, &[]), report(SET, 5, &[0, 0, 255])] {
            assert!(crate::vata::link::permitted(&request));
        }
    }

    #[test]
    fn color_uses_flag_zero_then_the_triple_as_the_bench_probe() {
        let mut device = BenchDevice::solid();
        let (before, _) = state(&mut device);
        let plan = plan(Change::Color { r: 0, g: 0, b: 255 }, &before).unwrap();
        let reports = plan.reports();
        assert_eq!(hex(&reports[0][..9]), "04 0b 00 06 01 04 00 00 00");
        assert_eq!(hex(&reports[1][..11]), "04 0d 01 06 03 05 00 00 00 00 ff");
    }

    #[test]
    fn plans_follow_the_evidence_per_mode_field_and_value() {
        let spectrum = read_raw(&mut BenchDevice::spectrum()).unwrap();
        let solid = read_raw(&mut BenchDevice::solid()).unwrap();
        let ok = |change, raw: &RawLighting| plan(change, raw).map(|_| ());
        // Seleção: só efeitos validados, e nunca o atual.
        for id in SELECTABLE_EFFECTS.into_iter().filter(|id| *id != 4) {
            assert_eq!(ok(Change::Effect { id }, &spectrum), Ok(()), "{id}");
        }
        for id in [0, 19, 21, 255] {
            assert_eq!(
                ok(Change::Effect { id }, &spectrum),
                Err(Refusal::NotPermitted),
                "{id}"
            );
        }
        assert_eq!(
            ok(Change::Effect { id: 4 }, &spectrum),
            Err(Refusal::NoChange)
        );
        // Brilho no Spectrum: 0–5. O configurador vai a 25, a evidência não.
        assert_eq!(ok(Change::Brightness { value: 0 }, &spectrum), Ok(()));
        assert_eq!(ok(Change::Brightness { value: 4 }, &spectrum), Ok(()));
        assert_eq!(
            ok(Change::Brightness { value: 5 }, &spectrum),
            Err(Refusal::NoChange)
        );
        for value in [6, 25, 26, 255] {
            assert_eq!(
                ok(Change::Brightness { value }, &spectrum),
                Err(Refusal::OutOfDomain),
                "{value}"
            );
        }
        // Velocidade: bytes 0–5 no Spectrum (6+ congela); no Sólido não existe.
        for value in [0, 1, 2, 4, 5] {
            assert_eq!(ok(Change::Speed { value }, &spectrum), Ok(()), "{value}");
        }
        for value in [6, 25, 255] {
            assert_eq!(
                ok(Change::Speed { value }, &spectrum),
                Err(Refusal::OutOfDomain),
                "{value}"
            );
        }
        assert_eq!(
            ok(Change::Speed { value: 4 }, &solid),
            Err(Refusal::NotPermitted)
        );
        // Brilho 0–5 no Sólido (interruptor e nível); o Spectrum não tem cor.
        assert_eq!(ok(Change::Brightness { value: 0 }, &solid), Ok(()));
        assert_eq!(ok(Change::Brightness { value: 4 }, &solid), Ok(()));
        assert_eq!(
            ok(Change::Brightness { value: 6 }, &solid),
            Err(Refusal::OutOfDomain)
        );
        assert_eq!(
            ok(Change::Color { r: 0, g: 0, b: 255 }, &spectrum),
            Err(Refusal::NotPermitted)
        );
        assert_eq!(ok(Change::Color { r: 1, g: 2, b: 3 }, &solid), Ok(()));
        assert_eq!(
            ok(Change::Color { r: 255, g: 0, b: 0 }, &solid),
            Err(Refusal::NoChange)
        );
        // Flag de cor variável diferente de 0: sem evidência.
        let mut flagged = solid.clone();
        flagged.records[0][4] = 1;
        assert_eq!(
            ok(Change::Color { r: 1, g: 2, b: 3 }, &flagged),
            Err(Refusal::ColorFlag)
        );
        // Passagem Dupla: brilho 0–5 e cor, sem velocidade.
        let mut double = spectrum.clone();
        double.records[0][0] = 16;
        assert_eq!(ok(Change::Brightness { value: 0 }, &double), Ok(()));
        assert_eq!(ok(Change::Color { r: 1, g: 2, b: 3 }, &double), Ok(()));
        assert_eq!(
            ok(Change::Speed { value: 4 }, &double),
            Err(Refusal::NotPermitted)
        );
        // Slot diferente do ensaiado e efeito desconhecido.
        let mut slot = spectrum.clone();
        slot.active_slot = crate::vata::protocol::Slot::new(1).unwrap();
        assert_eq!(
            ok(Change::Brightness { value: 4 }, &slot),
            Err(Refusal::Slot)
        );
        let mut unknown = spectrum.clone();
        unknown.records[0][0] = 19;
        assert_eq!(
            ok(Change::Effect { id: 6 }, &unknown),
            Err(Refusal::UnknownEffect)
        );
    }

    #[test]
    fn a_confirmed_change_touches_only_the_planned_bytes() {
        let mut device = BenchDevice::spectrum();
        let (before, digest) = state(&mut device);
        device.log.clear();
        let outcome = apply(
            &mut device,
            &digest,
            Change::Brightness { value: 0 },
            &mut no_pause(),
        );
        let Outcome::Confirmed { before: b, after } = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(b, before);
        assert_eq!(after.records[0][1], 0);
        let changed: Vec<usize> = (0..3)
            .flat_map(|slot| (0..42).map(move |byte| (slot, byte)))
            .filter(|(slot, byte)| before.records[*slot][*byte] != after.records[*slot][*byte])
            .map(|(slot, byte)| slot * 42 + byte)
            .collect();
        assert_eq!(changed, [1]);
        // Sequência: leitura (4), 01, 06, 02, releitura (4).
        let commands: Vec<u8> = device.log.iter().map(|request| request[3]).collect();
        assert_eq!(
            commands,
            [3, 5, 5, 5, 1, 6, 2, 3, 5, 5, 5],
            "uma única transação, sem repetição"
        );
    }

    #[test]
    fn every_validated_change_round_trips_on_the_fake_transport() {
        let mut device = BenchDevice::spectrum();
        let run = |device: &mut BenchDevice, change| {
            let (_, digest) = state(device);
            match apply(device, &digest, change, &mut no_pause()) {
                Outcome::Confirmed { after, .. } => after,
                other => panic!("{change:?}: {other:?}"),
            }
        };
        assert_eq!(
            run(&mut device, Change::Speed { value: 4 }).records[0][2],
            4
        );
        assert_eq!(run(&mut device, Change::Effect { id: 6 }).records[0][0], 6);
        let after = run(&mut device, Change::Color { r: 0, g: 0, b: 255 });
        assert_eq!(&after.records[0][4..8], &[0, 0, 0, 255]);
        assert_eq!(
            run(&mut device, Change::Effect { id: 12 }).records[0][0],
            12
        );
        for choice in [DirectionChoice::Second, DirectionChoice::First] {
            let after = run(&mut device, Change::Direction { choice });
            assert_eq!(after.records[0][..4], [12, 5, 4, choice.raw()]);
        }
        assert_eq!(
            run(&mut device, Change::Effect { id: 20 }).records[0][0],
            20
        );
        assert_eq!(run(&mut device, Change::Effect { id: 4 }).records[0][0], 4);
        // A tripla gravada no Sólido continua no registro (campo preservado).
        assert_eq!(device.records[0][..8], [4, 5, 4, 0xff, 0, 0, 0, 255]);
    }

    #[test]
    fn the_palette_writes_one_byte_only_in_surmount_and_within_its_positions() {
        let mut device = BenchDevice::spectrum();
        let (raw, _) = state(&mut device);
        assert_eq!(
            plan(Change::Palette { position: 1 }, &raw),
            Err(Refusal::NotPermitted)
        );
        device.records[0][0] = 17;
        let original = device.records.clone();
        for position in [1, 2, 3, 0] {
            let (_, digest) = state(&mut device);
            let change = Change::Palette { position };
            let outcome = apply(&mut device, &digest, change, &mut no_pause());
            assert!(matches!(outcome, Outcome::Confirmed { .. }), "{position}");
            let mut expected = original.clone();
            expected[0][0x11] = position;
            assert_eq!(device.records, expected);
        }
        let (mut raw, _) = state(&mut device);
        let refused = |raw: &RawLighting, position| plan(Change::Palette { position }, raw).err();
        assert_eq!(refused(&raw, 0), Some(Refusal::NoChange));
        for position in [4, 0xff] {
            assert_eq!(refused(&raw, position), Some(Refusal::OutOfDomain));
        }
        raw.records[0][0x11] = 4;
        assert_eq!(refused(&raw, 1), Some(Refusal::NotPermitted));
    }

    fn custom() -> BenchDevice {
        let mut device = BenchDevice::spectrum();
        device.records[0][0] = keys::EFFECT;
        device
    }

    /// As cores atuais com a tecla `index` trocada.
    fn painted(raw: &RawLighting, index: usize, color: &str) -> Change {
        let mut text = KeyColors::of(raw.keys.as_ref().unwrap()).unwrap().text();
        text.replace_range(index * 6..index * 6 + 6, color);
        Change::Keys {
            colors: KeyColors::parse(&text).unwrap(),
        }
    }

    #[test]
    fn key_colors_go_in_one_transaction_with_only_the_changed_blocks() {
        let mut device = custom();
        // Índice sem tecla: precisa sair como entrou.
        device.keys[3..6].copy_from_slice(&[1, 2, 3]);
        let (before, digest) = state(&mut device);
        device.log.clear();
        // Esc: índice 0, como no ensaio de bancada, mas em bloco inteiro.
        let change = painted(&before, 0, "ff00ff");
        let outcome = apply(&mut device, &digest, change, &mut no_pause());
        let Outcome::Confirmed { after, .. } = outcome else {
            panic!("{outcome:?}");
        };
        let mut expected = before.keys.clone().unwrap();
        expected[..3].copy_from_slice(&[0xff, 0, 0xff]);
        assert_eq!(after.keys, Some(expected));
        assert_eq!(after.records, before.records);
        let sent: Vec<&[u8; REPORT_SIZE]> = device
            .log
            .iter()
            .filter(|request| matches!(request[3], 1 | 2 | 6 | 0x11))
            .collect();
        assert_eq!(sent.iter().map(|r| r[3]).collect::<Vec<_>>(), [1, 0x11, 2]);
        assert_eq!(sent[1][4..14], [54, 0, 0, 0, 0xff, 0, 0xff, 1, 2, 3]);
        for request in &device.log {
            assert!(crate::vata::link::permitted(request));
        }

        // Todas as teclas: sete blocos, uma transação.
        let (raw, digest) = state(&mut device);
        device.log.clear();
        let all = Change::Keys {
            colors: KeyColors::parse(&"0a0b0c".repeat(keys::KEY_COUNT)).unwrap(),
        };
        assert!(matches!(
            apply(&mut device, &digest, all, &mut no_pause()),
            Outcome::Confirmed { .. }
        ));
        let count = |command| device.log.iter().filter(|r| r[3] == command).count();
        assert_eq!((count(1), count(0x11), count(2)), (1, 7, 1));
        // De volta às cores lidas antes, byte a byte.
        let back = Change::Keys {
            colors: KeyColors::of(raw.keys.as_ref().unwrap()).unwrap(),
        };
        let (_, digest) = state(&mut device);
        apply(&mut device, &digest, back, &mut no_pause());
        assert_eq!(Some(device.keys), raw.keys);
    }

    #[test]
    fn key_colors_need_the_custom_effect_and_the_palette_just_read() {
        let (raw, _) = state(&mut custom());
        let change = painted(&raw, 5, "123456");
        let (spectrum, _) = state(&mut BenchDevice::spectrum());
        assert_eq!(spectrum.keys, None);
        assert_eq!(plan(change, &spectrum), Err(Refusal::NotPermitted));
        let unread = RawLighting {
            keys: None,
            ..raw.clone()
        };
        assert_eq!(plan(change, &unread), Err(Refusal::NotPermitted));
        let same = Change::Keys {
            colors: KeyColors::of(raw.keys.as_ref().unwrap()).unwrap(),
        };
        assert_eq!(plan(same, &raw), Err(Refusal::NoChange));

        // Cor mudada no próprio teclado depois da leitura: nada é enviado.
        let mut device = custom();
        let (_, digest) = state(&mut device);
        device.keys[9] ^= 1;
        device.log.clear();
        assert_eq!(
            apply(&mut device, &digest, change, &mut no_pause()),
            Outcome::Refused {
                reason: Refusal::Stale
            }
        );
        assert!(device.log.iter().all(|r| matches!(r[3], 3 | 5 | 0x10)));
    }

    #[test]
    fn a_failed_or_divergent_key_write_is_never_confirmed() {
        for (inject, fault) in [
            (Inject::Timeout, Fault::Transport),
            (Inject::Status(0xff), Fault::DeviceStatus),
            (Inject::BadEcho, Fault::Response),
            (Inject::Ignore, Fault::Mismatch),
            (Inject::Clobber, Fault::Mismatch),
        ] {
            let mut device = custom();
            let (raw, digest) = state(&mut device);
            device.log.clear();
            device.inject(0x11, 0, inject);
            let change = painted(&raw, 40, "ff8a00");
            let outcome = apply(&mut device, &digest, change, &mut no_pause());
            assert!(
                matches!(&outcome, Outcome::Unconfirmed { fault: got, .. } if *got == fault),
                "{inject:?}: {outcome:?}"
            );
            let count = |command| device.log.iter().filter(|r| r[3] == command).count();
            assert_eq!((count(1), count(0x11), count(2)), (1, 1, 1), "{inject:?}");
        }
    }

    #[test]
    fn entering_and_leaving_the_custom_effect_is_confirmed() {
        let mut device = BenchDevice::spectrum();
        for id in [keys::EFFECT, 4] {
            let (_, digest) = state(&mut device);
            let outcome = apply(&mut device, &digest, Change::Effect { id }, &mut no_pause());
            let Outcome::Confirmed { after, .. } = outcome else {
                panic!("{id}: {outcome:?}");
            };
            assert_eq!(after.keys.is_some(), id == keys::EFFECT);
        }
    }

    #[test]
    fn a_stale_snapshot_or_unreadable_state_sends_nothing() {
        let mut device = BenchDevice::spectrum();
        let (_, digest) = state(&mut device);
        device.records[0][2] = 4; // atalho físico depois do snapshot
        device.log.clear();
        assert_eq!(
            apply(
                &mut device,
                &digest,
                Change::Brightness { value: 4 },
                &mut no_pause()
            ),
            Outcome::Refused {
                reason: Refusal::Stale
            }
        );
        assert!(device.log.iter().all(|request| matches!(request[3], 3 | 5)));
        let mut silent = BenchDevice::spectrum();
        silent.inject(5, 2, Inject::Timeout);
        assert_eq!(
            apply(
                &mut silent,
                &digest,
                Change::Speed { value: 4 },
                &mut no_pause()
            ),
            Outcome::Refused {
                reason: Refusal::Unreadable
            }
        );
        assert!(silent.log.iter().all(|request| matches!(request[3], 3 | 5)));
    }

    #[test]
    fn failures_after_sending_are_unconfirmed_and_never_retried() {
        let cases = [
            (6, Inject::Timeout, Fault::Transport, true),
            (6, Inject::Status(0xff), Fault::DeviceStatus, true),
            (6, Inject::BadEcho, Fault::Response, true),
            (2, Inject::Timeout, Fault::Transport, true),
            (1, Inject::Timeout, Fault::Transport, false),
        ];
        for (command, inject, fault, closed) in cases {
            let mut device = BenchDevice::spectrum();
            let (before, digest) = state(&mut device);
            device.log.clear();
            device.inject(command, 0, inject);
            let outcome = apply(
                &mut device,
                &digest,
                Change::Brightness { value: 4 },
                &mut no_pause(),
            );
            let Outcome::Unconfirmed {
                fault: got,
                before: b,
                after,
            } = outcome
            else {
                panic!("{command}: {outcome:?}");
            };
            assert_eq!(got, fault, "{command}");
            assert_eq!(b, before);
            assert!(after.is_some(), "a releitura continua sendo feita");
            let commands: Vec<u8> = device
                .log
                .iter()
                .map(|request| request[3])
                .filter(|command| matches!(command, 1 | 2 | 6))
                .collect();
            // Nenhuma repetição; 02 sempre depois de um 01 aceito.
            assert_eq!(commands.iter().filter(|c| **c == 1).count(), 1);
            assert!(commands.iter().filter(|c| **c == 6).count() <= 1);
            assert_eq!(commands.contains(&2), closed, "{command}");
        }
        // Desconexão durante a transação: sem releitura possível.
        let mut device = BenchDevice::spectrum();
        let (_, digest) = state(&mut device);
        device.inject(6, 0, Inject::Disconnect);
        assert!(matches!(
            apply(
                &mut device,
                &digest,
                Change::Brightness { value: 4 },
                &mut no_pause()
            ),
            Outcome::Unconfirmed {
                fault: Fault::Transport,
                after: None,
                ..
            }
        ));
    }

    #[test]
    fn a_readback_that_diverges_from_the_plan_is_a_mismatch() {
        // O firmware ignora o valor; ou altera outro byte junto.
        for inject in [Inject::Ignore, Inject::Clobber] {
            let mut device = BenchDevice::spectrum();
            let (_, digest) = state(&mut device);
            device.inject(6, 0, inject);
            assert!(
                matches!(
                    apply(
                        &mut device,
                        &digest,
                        Change::Brightness { value: 4 },
                        &mut no_pause()
                    ),
                    Outcome::Unconfirmed {
                        fault: Fault::Mismatch,
                        after: Some(_),
                        ..
                    }
                ),
                "{inject:?}"
            );
        }
    }

    #[test]
    fn the_close_waits_ten_milliseconds_as_the_official_configurator() {
        let mut device = BenchDevice::spectrum();
        let (_, digest) = state(&mut device);
        let mut pauses = Vec::new();
        apply(
            &mut device,
            &digest,
            Change::Brightness { value: 4 },
            &mut |pause| pauses.push(pause),
        );
        assert_eq!(pauses, [CLOSE_DELAY]);
    }

    #[test]
    fn the_digest_covers_the_slot_and_all_three_records() {
        let base = read_raw(&mut BenchDevice::spectrum()).unwrap();
        let digest = state_digest(&base);
        assert_eq!(digest.len(), 64);
        let mut other = base.clone();
        other.records[2][41] ^= 1;
        assert_ne!(state_digest(&other), digest);
        let mut slot = base.clone();
        slot.active_slot = crate::vata::protocol::Slot::new(2).unwrap();
        assert_ne!(state_digest(&slot), digest);
        let mut info = base.clone();
        info.info[0] ^= 1;
        assert_eq!(state_digest(&info), digest);
    }
}
