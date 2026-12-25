//! Modelo de iluminação do Redragon VATA PRO K580RGB-PRO ABNT2 (Etapa 07.1).
//!
//! Fonte dos nomes, IDs e campos: `diagnosticos/redragon/MATRIZ_EFEITOS.md`
//! (configurador oficial brasileiro e ensaios de bancada). Este módulo não
//! tem transporte HID. Separa três perguntas que não podem se confundir:
//!
//! 1. qual é o domínio bruto documentado? (`domain`)
//! 2. a leitura do campo foi confirmada nesta unidade? (`read`)
//! 3. a escrita foi validada em bancada, e até onde? (`write`)
//!
//! Identificar um campo no configurador **não** o torna uma capacidade física
//! validada. Um modo sem ensaio nunca passa de `NotValidated`.

pub mod control;
pub mod fixture;
pub mod identity;
pub mod link;
pub mod protocol;
pub mod reading;
pub mod wire;
pub mod writing;

use serde::Serialize;
use ts_rs::TS;

/// Campo de parâmetro de um efeito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Brightness,
    Speed,
    Direction,
    /// Cor global das teclas (tripla RGB de 8 bits por canal).
    Color,
    /// Paleta discreta de quatro posições (Surmount).
    Palette,
}

/// Par de rótulos de direção. O valor bruto `0xff` é sempre o primeiro. Vale o
/// sentido visto no teclado: em Lâmina Veloz e no Vulto do Espectro ele é o
/// contrário do rótulo do configurador (TESTING.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DirectionSet {
    UpDown,
    GatherSpread,
    LeftRight,
    RightLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FieldDomain {
    /// Níveis inteiros do configurador. Não é porcentagem nem comprova que o
    /// firmware distingue todos os degraus.
    Stepped { min: u8, max: u8, step: u8 },
    /// Par bruto `0xff`/`0x00` do campo de direção.
    Direction {
        set: DirectionSet,
        first: u8,
        second: u8,
    },
    /// Tripla RGB de 8 bits por canal.
    Rgb,
    /// Posições discretas `0..positions`.
    Palette { positions: u8 },
}

/// Confirmação de leitura do campo nesta unidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReadConfirmation {
    /// O ID do efeito apareceu em uma resposta `05` da unidade e o campo foi lido.
    Confirmed,
    /// Só análise estática do pacote oficial.
    Unconfirmed,
}

/// Validação de escrita em bancada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WriteValidation {
    /// Escrita e restauração confirmadas por releitura e, quando aplicável,
    /// pela observação do efeito físico.
    Validated,
    /// Releitura confirmou os bytes, mas o efeito físico não foi distinguido.
    Partial,
    NotValidated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldSupport {
    pub kind: FieldKind,
    pub domain: FieldDomain,
    /// Níveis que o controle oferece neste efeito, em ordem crescente
    /// ([`control::offered_levels`]). São a escala do controle deslizante:
    /// 0% é o primeiro e 100% o último. Vazio: sem níveis liberados.
    pub levels: Vec<u8>,
    pub read: ReadConfirmation,
    pub write: WriteValidation,
}

/// Qual prévia estática o Alloy sabe desenhar para o efeito. É um cálculo
/// visual local, nunca telemetria nem comportamento físico confirmado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StaticPreview {
    /// Faixas multicoloridas ao longo do teclado.
    Spectrum,
    /// Cor global uniforme nas teclas.
    Solid,
    /// Cor uniforme escolhida na paleta discreta.
    Palette,
    /// Movimento calculado tecla a tecla (`motion.ts`).
    Motion,
    /// Sem modelo visual: layout neutro e indisponibilidade na ajuda.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EffectModel {
    pub id: u8,
    /// Nome padronizado da interface, em português do Brasil.
    pub name: String,
    pub preview: StaticPreview,
    /// Escrita da seleção do efeito, separada da escrita de cada parâmetro.
    pub selection: WriteValidation,
    /// Campos apresentados. Um campo incompatível não aparece.
    pub fields: Vec<FieldSupport>,
    /// O modo tem editor por tecla no configurador (Customizável). O Alloy o
    /// identifica, mas o editor continua indisponível.
    pub per_key_editor: bool,
    /// Brilho zero apaga a iluminação deste efeito ([`zero_turns_off`]).
    pub zero_turns_off: bool,
}

/// Resultado de `fields_for`: modo reconhecido ou código desconhecido,
/// preservado e legível, sem campos editáveis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModeFields {
    Known { effect: EffectModel },
    Unknown { id: u8 },
}

pub const LEVEL_MAX: u8 = 25;
pub const DIRECTION_FIRST: u8 = 0xff;
pub const DIRECTION_SECOND: u8 = 0x00;
pub const PALETTE_POSITIONS: u8 = 4;
/// IDs oferecidos pela interface, na ordem do catálogo. O 19 não tem nome em
/// `[MODE]` e é omitido.
pub const EFFECT_IDS: [u8; 19] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20,
];

fn name(id: u8) -> Option<&'static str> {
    Some(match id {
        1 => "Corredor",
        2 => "A Nuvem",
        3 => "Lâmina Veloz",
        4 => "Spectrum",
        5 => "Respiração",
        6 => "Sólido",
        7 => "Reativo",
        8 => "Ondular",
        9 => "Reativo (horizontal)",
        10 => "Florescer Gélido",
        11 => "Rainbow",
        12 => "Corrida das Sombras",
        13 => "Tornado",
        14 => "Recarregar",
        15 => "A Matrix",
        16 => "Passagem Dupla",
        17 => "Surmount",
        18 => "Vulto do Espectro",
        20 => "Customizável",
        _ => return None,
    })
}

/// Controles apresentados pelo configurador oficial por efeito (matriz B, V,
/// D, C, P). Fonte: coluna "Controles no app".
struct Controls {
    speed: bool,
    direction: Option<DirectionSet>,
    color: bool,
    palette: bool,
}

const NONE: Controls = Controls {
    speed: false,
    direction: None,
    color: false,
    palette: false,
};

fn controls(id: u8) -> Controls {
    use DirectionSet::{GatherSpread, LeftRight, RightLeft, UpDown};
    match id {
        1 | 6 | 16 => Controls {
            color: true,
            ..NONE
        },
        2 => Controls {
            speed: true,
            direction: Some(LeftRight),
            color: true,
            ..NONE
        },
        3 => Controls {
            speed: true,
            direction: Some(RightLeft),
            color: true,
            ..NONE
        },
        5 | 7..=10 | 13..=15 => Controls {
            speed: true,
            color: true,
            ..NONE
        },
        4 | 11 => Controls {
            speed: true,
            ..NONE
        },
        12 => Controls {
            speed: true,
            direction: Some(UpDown),
            ..NONE
        },
        17 => Controls {
            palette: true,
            ..NONE
        },
        18 => Controls {
            direction: Some(GatherSpread),
            ..NONE
        },
        _ => NONE,
    }
}

/// Os 19 efeitos foram selecionados, relidos e vistos nesta unidade: 4 e 6 até
/// 22/12/2026, os outros no ensaio de 24/12/2026 (TESTING.md).
fn selection(id: u8) -> WriteValidation {
    match name(id) {
        Some(_) => WriteValidation::Validated,
        None => WriteValidation::NotValidated,
    }
}

fn preview(id: u8) -> StaticPreview {
    match id {
        4 => StaticPreview::Spectrum,
        6 => StaticPreview::Solid,
        17 => StaticPreview::Palette,
        1..=3 | 5 | 7..=16 | 18 => StaticPreview::Motion,
        _ => StaticPreview::Unavailable,
    }
}

/// Só a paleta do Surmount nunca foi lida nem escrita: ela não está no registro.
fn read_of(kind: FieldKind) -> ReadConfirmation {
    match kind {
        FieldKind::Palette => ReadConfirmation::Unconfirmed,
        _ => ReadConfirmation::Confirmed,
    }
}

/// Brilho zero equivale a iluminação apagada, com observação visual nesta
/// unidade. É a única fonte da regra para a leitura (aceso/apagado), para o
/// interruptor e para a prévia.
///
/// - Spectrum (4): brilho 5 → 0 → 5 escrito, apagou e restaurou (gates 2 e 5).
/// - Sólido (6): brilho 0 lido com o teclado apagado (07.4) e 0–5 escrito e
///   visto no gate 6, inclusive pelo interruptor. O firmware 0105 aplica a
///   mesma tabela de brilho `[0, 32, 64, 128, 190, 255]` a esse efeito
///  .
/// - Os outros 17: 0, 1 e 5 escritos, relidos e vistos como apagado, fraco e
///   forte (ensaio de 24/12/2026, TESTING.md).
pub fn zero_turns_off(id: u8) -> bool {
    name(id).is_some()
}

/// Byte `+2` mais lento oferecido. No Spectrum do firmware 0105, o ciclo só
/// avança quando um contador de quadros de 8 bits atinge `40 × (bruto + 1)`: o
/// período cresce com o byte e, de 6 em diante, o limite passa de 255 e o ciclo
/// congela.
pub const SPEED_SLOWEST: u8 = 5;

/// Nível de velocidade exibido para o byte `+2`: `5 − bruto`, de 0 (mais lento)
/// a 5 (mais rápido). O byte 0 foi visto como o mais rápido em todos os
/// efeitos com esse controle (TESTING.md). Um byte acima de 5 não tem nível: no Spectrum
/// ele congela o ciclo, nos demais não foi ensaiado. É a única fonte da regra
/// para a leitura, o contrato de escrita e a intenção; o byte gravado continua
/// bruto.
pub fn speed_level(raw: u8) -> Option<u8> {
    SPEED_SLOWEST.checked_sub(raw)
}

/// Byte `+2` de um nível exibido, inverso de [`speed_level`].
pub fn speed_raw(level: u8) -> Option<u8> {
    SPEED_SLOWEST.checked_sub(level)
}

/// Brilho, velocidade, direção e cor de cada efeito foram escritos, relidos e
/// vistos nesta unidade (gates 2 a 6 e ensaio de 24/12/2026, TESTING.md).
fn write_of(kind: FieldKind) -> WriteValidation {
    match kind {
        FieldKind::Palette => WriteValidation::NotValidated,
        _ => WriteValidation::Validated,
    }
}

fn support(id: u8, kind: FieldKind, domain: FieldDomain) -> FieldSupport {
    FieldSupport {
        kind,
        domain,
        levels: control::offered_levels(id, kind),
        read: read_of(kind),
        write: write_of(kind),
    }
}

fn effect(id: u8) -> Option<EffectModel> {
    let label = name(id)?;
    let spec = controls(id);
    let stepped = FieldDomain::Stepped {
        min: 0,
        max: LEVEL_MAX,
        step: 1,
    };
    let mut fields = vec![support(id, FieldKind::Brightness, stepped)];
    if spec.speed {
        fields.push(support(id, FieldKind::Speed, stepped));
    }
    if let Some(set) = spec.direction {
        fields.push(support(
            id,
            FieldKind::Direction,
            FieldDomain::Direction {
                set,
                first: DIRECTION_FIRST,
                second: DIRECTION_SECOND,
            },
        ));
    }
    if spec.color {
        fields.push(support(id, FieldKind::Color, FieldDomain::Rgb));
    }
    if spec.palette {
        fields.push(support(
            id,
            FieldKind::Palette,
            FieldDomain::Palette {
                positions: PALETTE_POSITIONS,
            },
        ));
    }
    Some(EffectModel {
        id,
        name: label.to_owned(),
        preview: preview(id),
        selection: selection(id),
        fields,
        per_key_editor: id == 20,
        zero_turns_off: zero_turns_off(id),
    })
}

/// Catálogo na ordem oferecida pela interface.
pub fn catalog() -> Vec<EffectModel> {
    EFFECT_IDS.iter().filter_map(|id| effect(*id)).collect()
}

/// Campos, domínios e validações do modo. Um código fora do catálogo (inclusive
/// o 19) é desconhecido: legível, preservado e sem campos editáveis.
pub fn fields_for(mode: u8) -> ModeFields {
    match effect(mode) {
        Some(effect) => ModeFields::Known { effect },
        None => ModeFields::Unknown { id: mode },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(mode: u8) -> EffectModel {
        match fields_for(mode) {
            ModeFields::Known { effect } => effect,
            ModeFields::Unknown { id } => panic!("modo {id} desconhecido"),
        }
    }

    fn kinds(mode: u8) -> Vec<FieldKind> {
        known(mode).fields.iter().map(|field| field.kind).collect()
    }

    #[test]
    fn catalog_offers_the_nineteen_documented_effects_without_id_19() {
        let catalog = catalog();
        assert_eq!(catalog.len(), 19);
        let ids: Vec<u8> = catalog.iter().map(|effect| effect.id).collect();
        assert_eq!(ids, EFFECT_IDS);
        assert!(!ids.contains(&19));
        assert!(matches!(fields_for(19), ModeFields::Unknown { id: 19 }));
        let names: Vec<&str> = catalog.iter().map(|effect| effect.name.as_str()).collect();
        for standardized in [
            "Lâmina Veloz",
            "Reativo (horizontal)",
            "Corrida das Sombras",
            "Passagem Dupla",
            "Vulto do Espectro",
        ] {
            assert!(names.contains(&standardized), "{standardized}");
        }
        assert_eq!(known(3).name, "Lâmina Veloz");
        assert_eq!(known(18).name, "Vulto do Espectro");
    }

    #[test]
    fn unknown_codes_are_preserved_and_expose_no_editable_field() {
        for mode in [0, 19, 21, 255] {
            assert_eq!(fields_for(mode), ModeFields::Unknown { id: mode });
        }
    }

    #[test]
    fn fields_follow_the_official_matrix_per_effect() {
        use FieldKind::{Brightness, Color, Direction, Palette, Speed};
        assert_eq!(kinds(4), [Brightness, Speed]);
        assert_eq!(kinds(6), [Brightness, Color]);
        assert_eq!(kinds(11), [Brightness, Speed]);
        assert_eq!(kinds(12), [Brightness, Speed, Direction]);
        assert_eq!(kinds(16), [Brightness, Color]);
        assert_eq!(kinds(17), [Brightness, Palette]);
        assert_eq!(kinds(18), [Brightness, Direction]);
        assert_eq!(kinds(2), [Brightness, Speed, Direction, Color]);
        assert_eq!(kinds(20), [Brightness]);
        assert!(known(20).per_key_editor);
        assert!(!known(4).per_key_editor);
        for id in EFFECT_IDS {
            assert_eq!(known(id).fields[0].kind, Brightness, "{id}");
        }
    }

    #[test]
    fn domains_keep_the_raw_documented_values_without_percentages() {
        let brightness = &known(4).fields[0];
        assert_eq!(
            brightness.domain,
            FieldDomain::Stepped {
                min: 0,
                max: 25,
                step: 1
            }
        );
        let direction = &known(12).fields[2];
        assert_eq!(
            direction.domain,
            FieldDomain::Direction {
                set: DirectionSet::UpDown,
                first: 0xff,
                second: 0x00
            }
        );
        assert_eq!(
            known(18).fields[1].domain,
            FieldDomain::Direction {
                set: DirectionSet::GatherSpread,
                first: 0xff,
                second: 0x00
            }
        );
        // Vistos no teclado em 25/12/2026: `ff` vai para a direita em Lâmina
        // Veloz, ao contrário de A Nuvem.
        for (id, set) in [(2, DirectionSet::LeftRight), (3, DirectionSet::RightLeft)] {
            assert_eq!(
                known(id).fields[2].domain,
                FieldDomain::Direction {
                    set,
                    first: 0xff,
                    second: 0x00
                }
            );
        }
        assert_eq!(
            known(17).fields[1].domain,
            FieldDomain::Palette { positions: 4 }
        );
        assert_eq!(known(6).fields[1].domain, FieldDomain::Rgb);
    }

    #[test]
    fn only_the_surmount_palette_lacks_read_and_write_evidence() {
        let spectrum = known(4);
        assert_eq!(spectrum.fields[0].write, WriteValidation::Validated);
        assert_eq!(spectrum.fields[1].write, WriteValidation::Validated);
        assert_eq!(spectrum.fields[1].read, ReadConfirmation::Confirmed);
        // Só a paleta do Surmount continua sem leitura nem escrita.
        for id in EFFECT_IDS {
            assert_eq!(known(id).selection, WriteValidation::Validated, "{id}");
            for field in known(id).fields {
                let tested = field.kind != FieldKind::Palette;
                assert_eq!(field.write == WriteValidation::Validated, tested, "{id}");
                assert_eq!(field.read == ReadConfirmation::Confirmed, tested, "{id}");
            }
        }
        assert_eq!(selection(19), WriteValidation::NotValidated);
    }

    #[test]
    fn only_the_per_key_effect_has_no_preview() {
        let with = |preview| -> Vec<u8> {
            catalog()
                .into_iter()
                .filter(|effect| effect.preview == preview)
                .map(|effect| effect.id)
                .collect()
        };
        assert_eq!(with(StaticPreview::Unavailable), [20]);
        assert_eq!(with(StaticPreview::Spectrum), [4]);
        assert_eq!(with(StaticPreview::Solid), [6]);
        assert_eq!(with(StaticPreview::Palette), [17]);
        assert_eq!(with(StaticPreview::Motion).len(), 15);
    }

    #[test]
    fn speed_levels_grow_with_rapidity_and_round_trip() {
        // Nível 5 é o byte 0 (o mais rápido), nível 0 o byte 5.
        assert_eq!(speed_level(0), Some(5));
        assert_eq!(speed_level(5), Some(0));
        assert_eq!(speed_level(6), None);
        assert_eq!(speed_raw(6), None);
        for level in 0..=SPEED_SLOWEST {
            assert_eq!(speed_level(speed_raw(level).unwrap()), Some(level));
        }
    }
}
