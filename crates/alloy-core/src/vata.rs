//! Modelo de iluminação do Redragon VATA PRO K580RGB-PRO ABNT2 (Etapa 07.1).
//!
//! Fonte dos nomes, IDs e campos: `diagnosticos/redragon/MATRIZ_EFEITOS.md`
//! (configurador oficial brasileiro e ensaios de bancada). Este módulo não
//! tem transporte HID. Separa quatro perguntas que não podem se confundir:
//!
//! 1. o configurador oficial apresenta o campo para o efeito? (`compatibility`)
//! 2. qual é o domínio bruto documentado? (`domain`)
//! 3. a leitura do campo foi confirmada nesta unidade? (`read`)
//! 4. a escrita foi validada em bancada, e até onde? (`write`)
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

/// Como o configurador oficial trata o campo para o efeito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Compatibility {
    /// Apresentado de forma incondicional.
    Compatible,
    /// Apresentado, mas a visibilidade depende de um predicado ainda não
    /// resolvido (a cor da Lâmina Veloz). A interface informa a pendência.
    Conditional,
}

/// Par de rótulos de direção. O valor bruto `0xff` é sempre o primeiro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DirectionSet {
    UpDown,
    SpreadGather,
    LeftRight,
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
    pub compatibility: Compatibility,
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

/// Efeitos cuja leitura (`05`) já devolveu o ID nesta unidade.
const READ_MODES: [u8; 10] = [1, 4, 5, 6, 8, 11, 12, 13, 16, 20];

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
    color: Option<Compatibility>,
    palette: bool,
}

const NONE: Controls = Controls {
    speed: false,
    direction: None,
    color: None,
    palette: false,
};

fn controls(id: u8) -> Controls {
    use Compatibility::{Compatible, Conditional};
    use DirectionSet::{LeftRight, SpreadGather, UpDown};
    match id {
        1 | 6 | 16 => Controls {
            color: Some(Compatible),
            ..NONE
        },
        2 => Controls {
            speed: true,
            direction: Some(LeftRight),
            color: Some(Compatible),
            ..NONE
        },
        3 => Controls {
            speed: true,
            direction: Some(LeftRight),
            color: Some(Conditional),
            ..NONE
        },
        5 | 7..=10 | 13..=15 => Controls {
            speed: true,
            color: Some(Compatible),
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
            direction: Some(SpreadGather),
            ..NONE
        },
        _ => NONE,
    }
}

fn selection(id: u8) -> WriteValidation {
    match id {
        4 | 6 | 12 | 20 => WriteValidation::Validated,
        _ => WriteValidation::NotValidated,
    }
}

fn preview(id: u8) -> StaticPreview {
    match id {
        4 => StaticPreview::Spectrum,
        6 => StaticPreview::Solid,
        17 => StaticPreview::Palette,
        _ => StaticPreview::Unavailable,
    }
}

fn read_of(id: u8, kind: FieldKind) -> ReadConfirmation {
    let read_mode = READ_MODES.contains(&id);
    // O campo só foi lido quando o modo foi lido, exceto a velocidade, cuja
    // leitura foi confirmada só no Spectrum e na Corrida das Sombras.
    let confirmed = match kind {
        FieldKind::Speed => matches!(id, 4 | 12),
        FieldKind::Palette => false,
        _ => read_mode,
    };
    if confirmed {
        ReadConfirmation::Confirmed
    } else {
        ReadConfirmation::Unconfirmed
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
/// - Corrida das Sombras (12): 0, 1 e 5 escritos, relidos e vistos como
///   apagado, fraco e forte (ensaio de 24/12/2026, TESTING.md).
pub fn zero_turns_off(id: u8) -> bool {
    matches!(id, 4 | 6 | 12)
}

/// Byte `+2` mais lento oferecido. No Spectrum do firmware 0105, o ciclo só avança quando
/// um contador de quadros de 8 bits atinge `40 × (bruto + 1)`: o período cresce
/// com o byte e, de 6 em diante, o limite passa de 255 e o ciclo congela
///.
pub const SPEED_SLOWEST: u8 = 5;

/// Nível de velocidade exibido para o byte `+2`: o nível cresce com a rapidez.
/// No Spectrum e na Corrida das Sombras é `5 − bruto` (0 mais lento, 5 mais
/// rápido) e um byte acima de 5 não tem nível: no Spectrum ele congela o ciclo,
/// na Corrida das Sombras não foi ensaiado. Nos demais efeitos o sentido não foi verificado e o nível é
/// o próprio byte, em `0–25`. É a única fonte da regra para a leitura, o
/// contrato de escrita e a intenção; o byte gravado continua bruto.
pub fn speed_level(id: u8, raw: u8) -> Option<u8> {
    match id {
        4 | 12 => SPEED_SLOWEST.checked_sub(raw),
        _ => (raw <= LEVEL_MAX).then_some(raw),
    }
}

/// Byte `+2` de um nível exibido, inverso de [`speed_level`].
pub fn speed_raw(id: u8, level: u8) -> Option<u8> {
    match id {
        4 | 12 => SPEED_SLOWEST.checked_sub(level),
        _ => (level <= LEVEL_MAX).then_some(level),
    }
}

fn write_of(id: u8, kind: FieldKind) -> WriteValidation {
    match (id, kind) {
        // Brilho 5 → 0 → 5 apagou e restaurou a iluminação (modo 4).
        // Brilho 0–5 escrito e relido no Sólido, mudança vista a olho (gate 6).
        // Velocidade 0–5 (firmware 0105): níveis 5 → 0 → 2 escritos e relidos,
        // diferença de ritmo vista a olho na bancada de 12/12/2026.
        (4, FieldKind::Brightness) | (4, FieldKind::Speed) | (6, FieldKind::Brightness) => {
            WriteValidation::Validated
        }
        // Brilho 5 → 4 → 5 por releitura, sem observação visual (modo 16).
        (16, FieldKind::Brightness) => WriteValidation::Partial,
        // Corrida das Sombras, ensaio de 24/12/2026: brilho 0, 1 e 5, velocidade
        // 0 (mais rápida) e 5, e os dois sentidos, escritos, relidos e vistos.
        (12, FieldKind::Brightness | FieldKind::Speed | FieldKind::Direction) => {
            WriteValidation::Validated
        }
        // Cor fixa: bytes confirmados por releitura e cores vistas; a perda
        // das misturas vinha da alimentação da porta USB original.
        (6, FieldKind::Color) => WriteValidation::Validated,
        _ => WriteValidation::NotValidated,
    }
}

fn support(
    id: u8,
    kind: FieldKind,
    compatibility: Compatibility,
    domain: FieldDomain,
) -> FieldSupport {
    FieldSupport {
        kind,
        compatibility,
        domain,
        levels: control::offered_levels(id, kind),
        read: read_of(id, kind),
        write: write_of(id, kind),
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
    let mut fields = vec![support(
        id,
        FieldKind::Brightness,
        Compatibility::Compatible,
        stepped,
    )];
    if spec.speed {
        fields.push(support(
            id,
            FieldKind::Speed,
            Compatibility::Compatible,
            stepped,
        ));
    }
    if let Some(set) = spec.direction {
        fields.push(support(
            id,
            FieldKind::Direction,
            Compatibility::Compatible,
            FieldDomain::Direction {
                set,
                first: DIRECTION_FIRST,
                second: DIRECTION_SECOND,
            },
        ));
    }
    if let Some(compatibility) = spec.color {
        fields.push(support(
            id,
            FieldKind::Color,
            compatibility,
            FieldDomain::Rgb,
        ));
    }
    if spec.palette {
        fields.push(support(
            id,
            FieldKind::Palette,
            Compatibility::Compatible,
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
    fn the_color_of_lamina_veloz_is_conditional_and_all_others_unconditional() {
        let color = |mode| {
            known(mode)
                .fields
                .into_iter()
                .find(|field| field.kind == FieldKind::Color)
                .map(|field| field.compatibility)
        };
        assert_eq!(color(3), Some(Compatibility::Conditional));
        assert_eq!(color(6), Some(Compatibility::Compatible));
        assert_eq!(color(4), None);
        for id in EFFECT_IDS {
            for field in known(id).fields {
                if !(id == 3 && field.kind == FieldKind::Color) {
                    assert_eq!(field.compatibility, Compatibility::Compatible, "{id}");
                }
            }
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
                set: DirectionSet::SpreadGather,
                first: 0xff,
                second: 0x00
            }
        );
        assert_eq!(
            known(17).fields[1].domain,
            FieldDomain::Palette { positions: 4 }
        );
        assert_eq!(known(6).fields[1].domain, FieldDomain::Rgb);
    }

    #[test]
    fn read_and_write_confirmation_are_independent_of_compatibility() {
        let spectrum = known(4);
        assert_eq!(spectrum.fields[0].write, WriteValidation::Validated);
        assert_eq!(spectrum.fields[1].write, WriteValidation::Validated);
        assert_eq!(spectrum.fields[1].read, ReadConfirmation::Confirmed);
        // Passagem Dupla: brilho confirmado só por releitura.
        assert_eq!(known(16).fields[0].write, WriteValidation::Partial);
        // Corrida das Sombras: bytes confirmados, sentido físico inconclusivo.
        assert_eq!(known(12).fields[2].write, WriteValidation::Validated);
        assert_eq!(known(12).fields[2].read, ReadConfirmation::Confirmed);
        // Compatível no configurador não é validado: Surmount e Tornado.
        let palette = &known(17).fields[1];
        assert_eq!(palette.compatibility, Compatibility::Compatible);
        assert_eq!(palette.read, ReadConfirmation::Unconfirmed);
        assert_eq!(palette.write, WriteValidation::NotValidated);
        assert_eq!(known(13).fields[0].read, ReadConfirmation::Confirmed);
        assert_eq!(known(13).fields[0].write, WriteValidation::NotValidated);
        // Efeito somente estático nunca passa de não validado.
        for id in [2, 3, 7, 9, 10, 14, 15, 17, 18] {
            assert!(
                known(id)
                    .fields
                    .iter()
                    .all(|field| field.write == WriteValidation::NotValidated),
                "{id}"
            );
            assert_eq!(known(id).selection, WriteValidation::NotValidated, "{id}");
        }
    }

    #[test]
    fn only_spectrum_solid_and_surmount_have_a_static_preview() {
        let with_preview: Vec<u8> = catalog()
            .into_iter()
            .filter(|effect| effect.preview != StaticPreview::Unavailable)
            .map(|effect| effect.id)
            .collect();
        assert_eq!(with_preview, [4, 6, 17]);
        assert_eq!(known(20).preview, StaticPreview::Unavailable);
    }

    #[test]
    fn speed_levels_grow_with_rapidity_and_round_trip() {
        // Spectrum: nível 5 é o byte 0 (período 40), nível 0 o byte 5 (240).
        assert_eq!(speed_level(4, 0), Some(5));
        assert_eq!(speed_level(4, 5), Some(0));
        assert_eq!(speed_level(4, 6), None);
        assert_eq!(speed_raw(4, 6), None);
        for level in 0..=SPEED_SLOWEST {
            assert_eq!(speed_level(4, speed_raw(4, level).unwrap()), Some(level));
        }
        // Demais efeitos: sentido não verificado, nível é o byte em 0–25.
        assert_eq!(speed_level(11, 3), Some(3));
        assert_eq!(speed_level(11, 26), None);
        assert_eq!(speed_raw(11, 25), Some(25));
        // Corrida das Sombras: byte 0 visto como o mais rápido.
        assert_eq!(speed_level(12, 0), Some(5));
        assert_eq!(speed_raw(12, 0), Some(5));
        assert_eq!(speed_level(12, 6), None);
    }
}
