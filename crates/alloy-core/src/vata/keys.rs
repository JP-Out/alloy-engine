//! Cor de cada tecla no efeito Customizável do VATA PRO (REF-082).
//!
//! O teclado guarda uma paleta por slot, separada do registro de iluminação:
//! uma tripla RGB por índice de LED. Fora deste módulo só circulam as cores das
//! teclas oferecidas ([`KeyColors`]), na ordem do desenho do teclado; índice e
//! posição na paleta ficam aqui. Os demais bytes são preservados como lidos.
//!
//! Os índices vêm do configurador oficial
//! (`diagnosticos/redragon/analise-estatica/LED_INDICES.csv`) e da lista que o
//! firmware 0105 percorre neste efeito. Só o Esc
//! foi visto no teclado; os outros esperam o ensaio (TESTING.md).

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Efeito que usa a paleta.
pub const EFFECT: u8 = 20;
/// Teclas oferecidas.
pub const KEY_COUNT: usize = 106;
/// Bytes da paleta de um slot, lidos e gravados em blocos inteiros.
pub const PALETTE_BYTES: usize = 378;
/// Bytes de um relatório, como no configurador.
pub const BLOCK_BYTES: usize = 54;
pub const BLOCKS: u8 = (PALETTE_BYTES / BLOCK_BYTES) as u8;

/// Índice do LED de cada tecla, na ordem de `vata_keyboard_geometry`.
pub const KEY_LEDS: [(&str, u8); KEY_COUNT] = [
    ("key.escape", 0),
    ("key.f1", 2),
    ("key.f2", 3),
    ("key.f3", 4),
    ("key.f4", 5),
    ("key.f5", 6),
    ("key.f6", 7),
    ("key.f7", 8),
    ("key.f8", 9),
    ("key.f9", 10),
    ("key.f10", 11),
    ("key.f11", 12),
    ("key.f12", 13),
    ("key.quote", 21),
    ("key.numero_1", 22),
    ("key.numero_2", 23),
    ("key.numero_3", 24),
    ("key.numero_4", 25),
    ("key.numero_5", 26),
    ("key.numero_6", 27),
    ("key.numero_7", 28),
    ("key.numero_8", 29),
    ("key.numero_9", 30),
    ("key.numero_0", 31),
    ("key.menos", 32),
    ("key.igual", 33),
    ("key.backspace", 34),
    ("key.tab", 42),
    ("key.letra_q", 43),
    ("key.letra_w", 44),
    ("key.letra_e", 45),
    ("key.letra_r", 46),
    ("key.letra_t", 47),
    ("key.letra_y", 48),
    ("key.letra_u", 49),
    ("key.letra_i", 50),
    ("key.letra_o", 51),
    ("key.letra_p", 52),
    ("key.acute", 53),
    ("key.bracket_open", 54),
    ("key.enter", 76),
    ("key.caps_lock", 63),
    ("key.letra_a", 64),
    ("key.letra_s", 65),
    ("key.letra_d", 66),
    ("key.letra_f", 67),
    ("key.letra_g", 68),
    ("key.letra_h", 69),
    ("key.letra_j", 70),
    ("key.letra_k", 71),
    ("key.letra_l", 72),
    ("key.c_cedilla", 73),
    ("key.tilde", 74),
    ("key.bracket_close", 75),
    ("key.shift_left", 84),
    ("key.backslash", 85),
    ("key.letra_z", 86),
    ("key.letra_x", 87),
    ("key.letra_c", 88),
    ("key.letra_v", 89),
    ("key.letra_b", 90),
    ("key.letra_n", 91),
    ("key.letra_m", 92),
    ("key.comma", 93),
    ("key.period", 94),
    ("key.semicolon", 95),
    ("key.slash_abnt2", 96),
    ("key.shift_right", 97),
    ("key.control_left", 105),
    ("key.super_left", 106),
    ("key.alt_left", 107),
    ("key.space", 111),
    ("key.alt_gr", 115),
    ("key.super_right", 116),
    ("key.menu", 117),
    ("key.control_right", 118),
    ("key.print_screen", 14),
    ("key.scroll_lock", 15),
    ("key.pause", 16),
    ("key.insert", 35),
    ("key.home", 36),
    ("key.page_up", 37),
    ("key.delete", 56),
    ("key.end", 57),
    ("key.page_down", 58),
    ("key.arrow_up", 99),
    ("key.arrow_left", 119),
    ("key.arrow_down", 120),
    ("key.arrow_right", 121),
    ("key.num_lock", 38),
    ("key.num_divide", 39),
    ("key.num_multiply", 40),
    ("key.num_minus", 41),
    ("key.num_7", 59),
    ("key.num_8", 60),
    ("key.num_9", 61),
    ("key.num_4", 80),
    ("key.num_5", 81),
    ("key.num_6", 82),
    ("key.num_1", 101),
    ("key.num_2", 102),
    ("key.num_3", 103),
    ("key.num_plus", 62),
    ("key.num_enter", 104),
    ("key.num_0", 123),
    ("key.num_period", 124),
];

/// Cor de cada tecla oferecida, na ordem de [`KEY_LEDS`]. Atravessa o IPC, os
/// registros e a linha de comando do auxiliar como `rrggbb` por tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyColors([[u8; 3]; KEY_COUNT]);

impl KeyColors {
    /// Tamanho do texto: seis dígitos por tecla.
    pub const TEXT: usize = KEY_COUNT * 6;

    /// Cores das teclas numa paleta lida; `None` se ela não estiver inteira.
    pub fn of(palette: &[u8]) -> Option<Self> {
        (palette.len() == PALETTE_BYTES).then(|| {
            Self(KEY_LEDS.map(|(_, led)| {
                let at = usize::from(led) * 3;
                [palette[at], palette[at + 1], palette[at + 2]]
            }))
        })
    }

    /// A paleta com estas cores; o que não é tecla oferecida fica como estava.
    pub fn over(&self, palette: &[u8]) -> Vec<u8> {
        let mut next = palette.to_vec();
        for ((_, led), color) in KEY_LEDS.iter().zip(self.0) {
            let at = usize::from(*led) * 3;
            next[at..at + 3].copy_from_slice(&color);
        }
        next
    }

    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != Self::TEXT || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let mut colors = [[0; 3]; KEY_COUNT];
        for (index, channel) in colors.as_flattened_mut().iter_mut().enumerate() {
            *channel = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
        }
        Some(Self(colors))
    }

    pub fn text(&self) -> String {
        self.0
            .as_flattened()
            .iter()
            .map(|channel| format!("{channel:02x}"))
            .collect()
    }
}

impl Serialize for KeyColors {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for KeyColors {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom("cores das teclas inválidas"))
    }
}

/// Cores de demonstração, por grupo de teclas. Não são as do teclado de
/// ninguém: servem ao teclado falso e ao rascunho da simulação.
pub fn sample() -> KeyColors {
    KeyColors(KEY_LEDS.map(|(id, _)| {
        let name = id.trim_start_matches("key.");
        if name == "escape" || name.starts_with("arrow_") {
            [0xff, 0x2d, 0x55]
        } else if name.starts_with("numero_") || name.starts_with("num_") {
            [0x00, 0xd6, 0xc3]
        } else if name
            .strip_prefix('f')
            .is_some_and(|number| number.parse::<u8>().is_ok())
        {
            [0x7a, 0x5c, 0xff]
        } else {
            [0x00, 0x8c, 0xff]
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_follow_the_drawing_and_each_has_its_own_led() {
        let drawn: Vec<String> = crate::keyboard::vata_keyboard_geometry()
            .keys
            .into_iter()
            .map(|key| key.id)
            .collect();
        assert_eq!(drawn, KEY_LEDS.map(|(id, _)| id));
        let mut leds = KEY_LEDS.map(|(_, led)| led);
        leds.sort_unstable();
        assert!(leds.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(usize::from(leds[KEY_COUNT - 1]) * 3 + 3 <= PALETTE_BYTES);
        assert_eq!(KEY_LEDS[0], ("key.escape", 0), "visto no teclado");
    }

    #[test]
    fn colors_change_only_the_offered_keys_and_round_trip_as_text() {
        let palette: Vec<u8> = (0..PALETTE_BYTES).map(|at| at as u8).collect();
        let read = KeyColors::of(&palette).unwrap();
        assert_eq!(read.over(&palette), palette);
        let next = sample().over(&palette);
        assert_eq!(KeyColors::of(&next), Some(sample()));
        for led in (0..PALETTE_BYTES / 3)
            .filter(|led| !KEY_LEDS.iter().any(|(_, key)| usize::from(*key) == *led))
        {
            assert_eq!(next[led * 3..led * 3 + 3], palette[led * 3..led * 3 + 3]);
        }
        assert_eq!(KeyColors::of(&palette[1..]), None);

        let text = sample().text();
        assert_eq!(text.len(), KeyColors::TEXT);
        assert_eq!(KeyColors::parse(&text), Some(sample()));
        assert_eq!(KeyColors::parse(&text.to_uppercase()), Some(sample()));
        assert_eq!(KeyColors::parse(&text[2..]), None);
        assert_eq!(KeyColors::parse(&text.replacen('f', "+", 1)), None);
        let json = serde_json::to_string(&sample()).unwrap();
        assert_eq!(serde_json::from_str::<KeyColors>(&json).unwrap(), sample());
        assert!(serde_json::from_str::<KeyColors>("\"00\"").is_err());
    }
}
