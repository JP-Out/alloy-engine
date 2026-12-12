//! Modelo universal de representação de teclados (Etapa 07.1).
//!
//! Descreve só geometria, legendas e agrupamento em blocos. A emissão
//! luminosa e os parâmetros do efeito ficam em outras camadas, de modo que o
//! mesmo manifesto serve a qualquer efeito, tema ou estado (ligada/apagada).
//! Nenhum campo aqui vem de leitura do hardware nem é capacidade física.

use crate::settings::{KeyboardFormat, KeyboardLayout};
use serde::Serialize;
use ts_rs::TS;

/// Passo da grade de referência, em pixels. Uma tecla de 1u ocupa
/// `KEY_PITCH` e é desenhada com `KEY_PITCH - KEY_GAP`.
pub const KEY_PITCH: u16 = 36;
pub const KEY_GAP: u16 = 4;
/// Recuo entre o contorno da moldura e a união das teclas (referência do Figma).
pub const FRAME_PADDING_X: u16 = 20;
pub const FRAME_PADDING_Y: u16 = 19;
pub const LAYOUT_REVISION: u32 = 1;

const QUARTER: u16 = KEY_PITCH / 4;
const ROWS: [u16; 6] = [0, 44, 80, 116, 152, 188];
const KEY_HEIGHT: u16 = KEY_PITCH - KEY_GAP;
const TALL_HEIGHT: u16 = 2 * KEY_PITCH - KEY_GAP;

/// Bloco físico ao qual a tecla pertence. Cada bloco mantém a separação
/// visual de seus vizinhos ao escalar a moldura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum KeyBlock {
    Main,
    Navigation,
    Numpad,
}

/// Retângulo em pixels de referência, com origem no canto superior esquerdo
/// da união das teclas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct KeyRect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

/// Uma tecla. Formas não retangulares, como o Enter em L, são a união de
/// retângulos em `rects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyGeometry {
    /// Identificador semântico estável (`key.escape`). Não é índice de LED.
    pub id: String,
    /// Nome acessível em português do Brasil.
    pub name: String,
    pub legend: String,
    pub legend_secondary: Option<String>,
    pub block: KeyBlock,
    pub rects: Vec<KeyRect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardGeometry {
    pub id: String,
    pub revision: u32,
    pub layout: KeyboardLayout,
    pub format: KeyboardFormat,
    /// Largura e altura da união das teclas.
    pub width: u16,
    pub height: u16,
    pub padding_x: u16,
    pub padding_y: u16,
    pub keys: Vec<KeyGeometry>,
}

impl KeyboardGeometry {
    /// Largura total da moldura (teclas mais o recuo nos dois lados).
    pub fn frame_width(&self) -> u16 {
        self.width + 2 * self.padding_x
    }

    pub fn frame_height(&self) -> u16 {
        self.height + 2 * self.padding_y
    }
}

struct Builder {
    keys: Vec<KeyGeometry>,
}

impl Builder {
    fn rect(
        &mut self,
        key: (&str, &str, &str, Option<&str>),
        block: KeyBlock,
        rects: Vec<KeyRect>,
    ) {
        let (id, name, legend, secondary) = key;
        self.keys.push(KeyGeometry {
            id: format!("key.{id}"),
            name: name.to_owned(),
            legend: legend.to_owned(),
            legend_secondary: secondary.map(str::to_owned),
            block,
            rects,
        });
    }

    /// Tecla retangular de `width` quartos de unidade, em `quarter` (eixo x) e
    /// na linha `row`.
    fn key(
        &mut self,
        key: (&str, &str, &str, Option<&str>),
        block: KeyBlock,
        row: usize,
        quarter: u16,
        width: u16,
        tall: bool,
    ) {
        let rect = KeyRect {
            x: quarter * QUARTER,
            y: ROWS[row],
            w: width * QUARTER - KEY_GAP,
            h: if tall { TALL_HEIGHT } else { KEY_HEIGHT },
        };
        self.rect(key, block, vec![rect]);
    }
}

type K = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
);

const fn k(id: &'static str, name: &'static str, legend: &'static str) -> K {
    (id, name, legend, None)
}

const fn k2(
    id: &'static str,
    name: &'static str,
    legend: &'static str,
    secondary: &'static str,
) -> K {
    (id, name, legend, Some(secondary))
}

/// ABNT2 Full Size, com as medidas do protótipo (Figma, Teclado universal).
pub fn abnt2_full_size() -> KeyboardGeometry {
    use KeyBlock::{Main, Navigation, Numpad};
    let mut b = Builder { keys: Vec::new() };

    // Linha 0: Esc, F1–F12 e controles de sistema.
    b.key(k("escape", "Esc", "Esc"), Main, 0, 0, 4, false);
    let function = [
        ("f1", "F1", "F1"),
        ("f2", "F2", "F2"),
        ("f3", "F3", "F3"),
        ("f4", "F4", "F4"),
        ("f5", "F5", "F5"),
        ("f6", "F6", "F6"),
        ("f7", "F7", "F7"),
        ("f8", "F8", "F8"),
        ("f9", "F9", "F9"),
        ("f10", "F10", "F10"),
        ("f11", "F11", "F11"),
        ("f12", "F12", "F12"),
    ];
    for (index, (id, name, legend)) in function.into_iter().enumerate() {
        let group = u16::try_from(index / 4).expect("grupo de função");
        let quarter = 8 + group * 18 + u16::try_from(index % 4).expect("coluna") * 4;
        b.key(k(id, name, legend), Main, 0, quarter, 4, false);
    }
    b.key(
        k2("print_screen", "Print Screen", "Prt", "Sc"),
        Navigation,
        0,
        62,
        4,
        false,
    );
    b.key(
        k2("scroll_lock", "Scroll Lock", "Scr", "Lk"),
        Navigation,
        0,
        66,
        4,
        false,
    );
    b.key(k("pause", "Pause", "Pause"), Navigation, 0, 70, 4, false);

    // Linha 1: números.
    b.key(k2("quote", "Aspas", "'", "\""), Main, 1, 0, 4, false);
    let numbers = [
        ("numero_1", "1", "1", "!"),
        ("numero_2", "2", "2", "@"),
        ("numero_3", "3", "3", "#"),
        ("numero_4", "4", "4", "$"),
        ("numero_5", "5", "5", "%"),
        ("numero_6", "6", "6", "¨"),
        ("numero_7", "7", "7", "&"),
        ("numero_8", "8", "8", "*"),
        ("numero_9", "9", "9", "("),
        ("numero_0", "0", "0", ")"),
        ("menos", "Hífen", "-", "_"),
        ("igual", "Igual", "=", "+"),
    ];
    for (index, (id, name, legend, secondary)) in numbers.into_iter().enumerate() {
        let quarter = 4 + u16::try_from(index).expect("coluna") * 4;
        b.key(k2(id, name, legend, secondary), Main, 1, quarter, 4, false);
    }
    b.key(k("backspace", "Backspace", "⌫"), Main, 1, 52, 8, false);
    b.key(k("insert", "Insert", "Ins"), Navigation, 1, 62, 4, false);
    b.key(k("home", "Home", "Home"), Navigation, 1, 66, 4, false);
    b.key(
        k2("page_up", "Page Up", "Pg", "Up"),
        Navigation,
        1,
        70,
        4,
        false,
    );
    b.key(
        k2("num_lock", "Num Lock", "Num", "Lk"),
        Numpad,
        1,
        76,
        4,
        false,
    );
    b.key(
        k("num_divide", "Dividir (numérico)", "/"),
        Numpad,
        1,
        80,
        4,
        false,
    );
    b.key(
        k("num_multiply", "Multiplicar (numérico)", "*"),
        Numpad,
        1,
        84,
        4,
        false,
    );
    b.key(
        k("num_minus", "Subtrair (numérico)", "-"),
        Numpad,
        1,
        88,
        4,
        false,
    );

    // Linha 2: Tab, QWERTY e Enter em L.
    b.key(k("tab", "Tab", "Tab"), Main, 2, 0, 6, false);
    for (index, letter) in "QWERTYUIOP".chars().enumerate() {
        let quarter = 6 + u16::try_from(index).expect("coluna") * 4;
        let (id, name, legend) = letter_key(letter);
        b.key(k(id, name, legend), Main, 2, quarter, 4, false);
    }
    b.key(k2("acute", "Acento agudo", "´", "`"), Main, 2, 46, 4, false);
    b.key(
        k2("bracket_open", "Abre colchete", "[", "{"),
        Main,
        2,
        50,
        4,
        false,
    );
    b.rect(
        k("enter", "Enter", "Enter"),
        Main,
        vec![
            KeyRect {
                x: 54 * QUARTER,
                y: ROWS[2],
                w: 6 * QUARTER - KEY_GAP,
                h: KEY_HEIGHT,
            },
            // Emenda que fecha a fresta entre as duas linhas do L.
            KeyRect {
                x: 55 * QUARTER,
                y: ROWS[2] + KEY_HEIGHT,
                w: 5 * QUARTER - KEY_GAP,
                h: KEY_GAP,
            },
            KeyRect {
                x: 55 * QUARTER,
                y: ROWS[3],
                w: 5 * QUARTER - KEY_GAP,
                h: KEY_HEIGHT,
            },
        ],
    );
    b.key(k("delete", "Delete", "Del"), Navigation, 2, 62, 4, false);
    b.key(k("end", "End", "End"), Navigation, 2, 66, 4, false);
    b.key(
        k2("page_down", "Page Down", "Pg", "Dn"),
        Navigation,
        2,
        70,
        4,
        false,
    );
    b.key(k("num_7", "7 (numérico)", "7"), Numpad, 2, 76, 4, false);
    b.key(k("num_8", "8 (numérico)", "8"), Numpad, 2, 80, 4, false);
    b.key(k("num_9", "9 (numérico)", "9"), Numpad, 2, 84, 4, false);
    b.key(
        k("num_plus", "Somar (numérico)", "+"),
        Numpad,
        2,
        88,
        4,
        true,
    );

    // Linha 3: Caps Lock, ASDF e a continuação do Enter.
    b.key(
        k2("caps_lock", "Caps Lock", "Caps", "Lock"),
        Main,
        3,
        0,
        7,
        false,
    );
    for (index, letter) in "ASDFGHJKL".chars().enumerate() {
        let quarter = 7 + u16::try_from(index).expect("coluna") * 4;
        let (id, name, legend) = letter_key(letter);
        b.key(k(id, name, legend), Main, 3, quarter, 4, false);
    }
    b.key(k("c_cedilla", "Ç", "Ç"), Main, 3, 43, 4, false);
    b.key(k2("tilde", "Til", "~", "^"), Main, 3, 47, 4, false);
    b.key(
        k2("bracket_close", "Fecha colchete", "]", "}"),
        Main,
        3,
        51,
        4,
        false,
    );
    b.key(k("num_4", "4 (numérico)", "4"), Numpad, 3, 76, 4, false);
    b.key(k("num_5", "5 (numérico)", "5"), Numpad, 3, 80, 4, false);
    b.key(k("num_6", "6 (numérico)", "6"), Numpad, 3, 84, 4, false);

    // Linha 4: Shift curto, barra invertida, ZXCV e Shift direito.
    b.key(
        k("shift_left", "Shift esquerdo", "Shift"),
        Main,
        4,
        0,
        5,
        false,
    );
    b.key(
        k2("backslash", "Barra invertida", "\\", "|"),
        Main,
        4,
        5,
        4,
        false,
    );
    for (index, letter) in "ZXCVBNM".chars().enumerate() {
        let quarter = 9 + u16::try_from(index).expect("coluna") * 4;
        let (id, name, legend) = letter_key(letter);
        b.key(k(id, name, legend), Main, 4, quarter, 4, false);
    }
    b.key(k2("comma", "Vírgula", ",", "<"), Main, 4, 37, 4, false);
    b.key(k2("period", "Ponto", ".", ">"), Main, 4, 41, 4, false);
    b.key(
        k2("semicolon", "Ponto e vírgula", ";", ":"),
        Main,
        4,
        45,
        4,
        false,
    );
    b.key(
        k2("slash_abnt2", "Barra e interrogação", "/", "?"),
        Main,
        4,
        49,
        4,
        false,
    );
    b.key(
        k("shift_right", "Shift direito", "Shift"),
        Main,
        4,
        53,
        7,
        false,
    );
    b.key(
        k("arrow_up", "Seta para cima", "↑"),
        Navigation,
        4,
        66,
        4,
        false,
    );
    b.key(k("num_1", "1 (numérico)", "1"), Numpad, 4, 76, 4, false);
    b.key(k("num_2", "2 (numérico)", "2"), Numpad, 4, 80, 4, false);
    b.key(k("num_3", "3 (numérico)", "3"), Numpad, 4, 84, 4, false);
    b.key(
        k("num_enter", "Enter (numérico)", "Enter"),
        Numpad,
        4,
        88,
        4,
        true,
    );

    // Linha 5: modificadores, barra de espaço e setas.
    b.key(
        k("control_left", "Ctrl esquerdo", "Ctrl"),
        Main,
        5,
        0,
        5,
        false,
    );
    b.key(
        k("super_left", "Super esquerdo", "Super"),
        Main,
        5,
        5,
        5,
        false,
    );
    b.key(k("alt_left", "Alt esquerdo", "Alt"), Main, 5, 10, 5, false);
    b.key(k("space", "Barra de espaço", ""), Main, 5, 15, 25, false);
    b.key(k("alt_gr", "AltGr", "AltGr"), Main, 5, 40, 5, false);
    b.key(
        k("super_right", "Super direito", "Super"),
        Main,
        5,
        45,
        5,
        false,
    );
    b.key(k("menu", "Menu", "Menu"), Main, 5, 50, 5, false);
    b.key(
        k("control_right", "Ctrl direito", "Ctrl"),
        Main,
        5,
        55,
        5,
        false,
    );
    b.key(
        k("arrow_left", "Seta para a esquerda", "←"),
        Navigation,
        5,
        62,
        4,
        false,
    );
    b.key(
        k("arrow_down", "Seta para baixo", "↓"),
        Navigation,
        5,
        66,
        4,
        false,
    );
    b.key(
        k("arrow_right", "Seta para a direita", "→"),
        Navigation,
        5,
        70,
        4,
        false,
    );
    b.key(k("num_0", "0 (numérico)", "0"), Numpad, 5, 76, 4, false);
    b.key(
        k("num_period", "Ponto (numérico)", "."),
        Numpad,
        5,
        80,
        4,
        false,
    );
    b.key(
        k("num_comma", "Vírgula (numérico)", ","),
        Numpad,
        5,
        84,
        4,
        false,
    );

    let (width, height) = b
        .keys
        .iter()
        .flat_map(|key| &key.rects)
        .fold((0, 0), |(w, h), rect| {
            (w.max(rect.x + rect.w), h.max(rect.y + rect.h))
        });
    KeyboardGeometry {
        id: "abnt2-full-size".to_owned(),
        revision: LAYOUT_REVISION,
        layout: KeyboardLayout::Abnt2,
        format: KeyboardFormat::FullSize,
        width,
        height,
        padding_x: FRAME_PADDING_X,
        padding_y: FRAME_PADDING_Y,
        keys: b.keys,
    }
}

fn letter_key(letter: char) -> (&'static str, &'static str, &'static str) {
    const LETTERS: [(&str, &str, &str); 26] = [
        ("letra_a", "A", "A"),
        ("letra_b", "B", "B"),
        ("letra_c", "C", "C"),
        ("letra_d", "D", "D"),
        ("letra_e", "E", "E"),
        ("letra_f", "F", "F"),
        ("letra_g", "G", "G"),
        ("letra_h", "H", "H"),
        ("letra_i", "I", "I"),
        ("letra_j", "J", "J"),
        ("letra_k", "K", "K"),
        ("letra_l", "L", "L"),
        ("letra_m", "M", "M"),
        ("letra_n", "N", "N"),
        ("letra_o", "O", "O"),
        ("letra_p", "P", "P"),
        ("letra_q", "Q", "Q"),
        ("letra_r", "R", "R"),
        ("letra_s", "S", "S"),
        ("letra_t", "T", "T"),
        ("letra_u", "U", "U"),
        ("letra_v", "V", "V"),
        ("letra_w", "W", "W"),
        ("letra_x", "X", "X"),
        ("letra_y", "Y", "Y"),
        ("letra_z", "Z", "Z"),
    ];
    LETTERS[usize::from(letter as u8 - b'A')]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn overlaps(a: &KeyRect, b: &KeyRect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn abnt2_full_size_has_the_expected_keys_and_unique_identifiers() {
        let layout = abnt2_full_size();
        assert_eq!(layout.keys.len(), 107);
        let ids: HashSet<_> = layout.keys.iter().map(|key| key.id.as_str()).collect();
        assert_eq!(ids.len(), layout.keys.len());
        assert!(layout.keys.iter().all(|key| key.id.starts_with("key.")));
        assert!(layout.keys.iter().all(|key| !key.name.is_empty()));
        for required in [
            "key.escape",
            "key.c_cedilla",
            "key.slash_abnt2",
            "key.enter",
            "key.num_period",
            "key.num_comma",
        ] {
            assert!(ids.contains(required), "{required}");
        }
    }

    #[test]
    fn geometry_matches_the_prototype_frame_and_never_overlaps() {
        let layout = abnt2_full_size();
        assert_eq!((layout.width, layout.height), (824, 220));
        assert_eq!((layout.frame_width(), layout.frame_height()), (864, 258));
        let rects: Vec<_> = layout
            .keys
            .iter()
            .flat_map(|key| key.rects.iter().map(move |rect| (&key.id, rect)))
            .collect();
        for (index, (first_id, first)) in rects.iter().enumerate() {
            assert!(first.w > 0 && first.h > 0, "{first_id}");
            for (second_id, second) in &rects[index + 1..] {
                if first_id != second_id {
                    assert!(!overlaps(first, second), "{first_id} × {second_id}");
                }
            }
        }
    }

    #[test]
    fn abnt2_distinguishes_the_l_enter_the_short_shift_and_the_tall_numpad_keys() {
        let layout = abnt2_full_size();
        let key = |id: &str| layout.keys.iter().find(|key| key.id == id).unwrap();
        assert_eq!(key("key.enter").rects.len(), 3);
        assert_eq!(key("key.shift_left").rects[0].w, 41);
        assert_eq!(key("key.shift_right").rects[0].w, 59);
        assert_eq!(key("key.num_plus").rects[0].h, 68);
        assert_eq!(key("key.num_enter").rects[0].h, 68);
        assert_eq!(key("key.space").rects[0].w, 221);
        assert_eq!(key("key.num_comma").block, KeyBlock::Numpad);
        assert_eq!(key("key.arrow_up").block, KeyBlock::Navigation);
    }
}
