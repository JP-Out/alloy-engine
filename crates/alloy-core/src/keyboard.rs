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
const KEY_HEIGHT: u16 = KEY_PITCH - KEY_GAP;
/// Espaço extra entre a linha de função e o bloco principal nos formatos com
/// blocos separados (Full Size e TKL).
const FUNCTION_GAP: u16 = 8;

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

const ESCAPE: K = k("escape", "Esc", "Esc");
const ENTER: K = k("enter", "Enter", "Enter");
const FN: K = k("fn", "Fn", "Fn");
const BACKSLASH: K = k2("backslash", "Barra invertida", "\\", "|");
const BRACKET_OPEN: K = k2("bracket_open", "Abre colchete", "[", "{");
const BRACKET_CLOSE: K = k2("bracket_close", "Fecha colchete", "]", "}");
const COMMA: K = k2("comma", "Vírgula", ",", "<");
const PERIOD: K = k2("period", "Ponto", ".", ">");
const SEMICOLON: K = k2("semicolon", "Ponto e vírgula", ";", ":");
const SLASH: K = k2("slash", "Barra e interrogação", "/", "?");
/// A mesma legenda numa tecla física que só o ABNT2 tem.
const SLASH_ABNT2: K = k2("slash_abnt2", "Barra e interrogação", "/", "?");

const PRINT_SCREEN: K = k2("print_screen", "Print Screen", "Prt", "Sc");
const SCROLL_LOCK: K = k2("scroll_lock", "Scroll Lock", "Scr", "Lk");
const PAUSE: K = k("pause", "Pause", "Pause");
const INSERT: K = k("insert", "Insert", "Ins");
const HOME: K = k("home", "Home", "Home");
const PAGE_UP: K = k2("page_up", "Page Up", "Pg", "Up");
const DELETE: K = k("delete", "Delete", "Del");
const END: K = k("end", "End", "End");
const PAGE_DOWN: K = k2("page_down", "Page Down", "Pg", "Dn");

const FUNCTION: [K; 12] = [
    k("f1", "F1", "F1"),
    k("f2", "F2", "F2"),
    k("f3", "F3", "F3"),
    k("f4", "F4", "F4"),
    k("f5", "F5", "F5"),
    k("f6", "F6", "F6"),
    k("f7", "F7", "F7"),
    k("f8", "F8", "F8"),
    k("f9", "F9", "F9"),
    k("f10", "F10", "F10"),
    k("f11", "F11", "F11"),
    k("f12", "F12", "F12"),
];

const DIGITS: [(&str, &str); 10] = [
    ("numero_1", "1"),
    ("numero_2", "2"),
    ("numero_3", "3"),
    ("numero_4", "4"),
    ("numero_5", "5"),
    ("numero_6", "6"),
    ("numero_7", "7"),
    ("numero_8", "8"),
    ("numero_9", "9"),
    ("numero_0", "0"),
];

/// O que muda entre os layouts: legendas e teclas em torno do Enter e dos Shift.
struct Legends {
    /// Tecla à esquerda do 1, nos formatos com linha de função.
    first: K,
    /// Símbolos com Shift de 1 a 0.
    symbols: [&'static str; 10],
    after_p: [K; 2],
    after_l: &'static [K],
    alt_right: K,
}

fn legends(layout: KeyboardLayout) -> Legends {
    match layout {
        KeyboardLayout::Abnt2 => Legends {
            first: k2("quote", "Aspas", "'", "\""),
            symbols: ["!", "@", "#", "$", "%", "¨", "&", "*", "(", ")"],
            after_p: [k2("acute", "Acento agudo", "´", "`"), BRACKET_OPEN],
            after_l: const {
                &[
                    k("c_cedilla", "Ç", "Ç"),
                    k2("tilde", "Til", "~", "^"),
                    BRACKET_CLOSE,
                ]
            },
            alt_right: k("alt_gr", "AltGr", "AltGr"),
        },
        KeyboardLayout::Ansi => Legends {
            first: k2("grave", "Acento grave", "`", "~"),
            symbols: ["!", "@", "#", "$", "%", "^", "&", "*", "(", ")"],
            after_p: [BRACKET_OPEN, BRACKET_CLOSE],
            after_l: const { &[SEMICOLON, k2("apostrophe", "Apóstrofo", "'", "\"")] },
            alt_right: k("alt_right", "Alt direito", "Alt"),
        },
        // Legendas do Reino Unido.
        KeyboardLayout::Iso => Legends {
            first: k2("grave", "Acento grave", "`", "¬"),
            symbols: ["!", "\"", "£", "$", "%", "^", "&", "*", "(", ")"],
            after_p: [BRACKET_OPEN, BRACKET_CLOSE],
            after_l: const {
                &[
                    SEMICOLON,
                    k2("apostrophe", "Apóstrofo", "'", "@"),
                    k2("hash", "Cerquilha", "#", "~"),
                ]
            },
            alt_right: k("alt_gr", "AltGr", "AltGr"),
        },
    }
}

/// Posições em quartos de unidade no eixo x. A linha 0 é a de função e as de
/// 1 a 5 formam o bloco principal; sem linha de função, a 1 fica no topo.
struct Builder {
    function_row: bool,
    function_gap: u16,
    keys: Vec<KeyGeometry>,
}

impl Builder {
    fn cell(&self, row: u16, quarter: u16, width: u16, rows: u16) -> KeyRect {
        let y = match (self.function_row, row) {
            (true, 0) => 0,
            (true, _) => row * KEY_PITCH + self.function_gap,
            (false, _) => (row - 1) * KEY_PITCH,
        };
        KeyRect {
            x: quarter * QUARTER,
            y,
            w: width * QUARTER - KEY_GAP,
            h: rows * KEY_PITCH - KEY_GAP,
        }
    }

    fn push(&mut self, key: K, block: KeyBlock, rects: Vec<KeyRect>) {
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

    fn key(&mut self, key: K, block: KeyBlock, row: u16, quarter: u16, width: u16) {
        let rect = self.cell(row, quarter, width, 1);
        self.push(key, block, vec![rect]);
    }

    /// Teclas vizinhas da mesma largura.
    fn run(&mut self, keys: &[K], block: KeyBlock, row: u16, mut quarter: u16, width: u16) {
        for key in keys {
            self.key(*key, block, row, quarter, width);
            quarter += width;
        }
    }

    fn letters(&mut self, letters: &str, row: u16, quarter: u16) {
        let keys: Vec<K> = letters.chars().map(letter_key).collect();
        self.run(&keys, KeyBlock::Main, row, quarter, 4);
    }

    /// Enter em L do ABNT2 e do ISO.
    fn l_enter(&mut self) {
        let top = self.cell(2, 54, 6, 1);
        let bottom = self.cell(3, 55, 5, 1);
        // Emenda que fecha a fresta entre as duas linhas do L.
        let seam = KeyRect {
            y: top.y + KEY_HEIGHT,
            h: KEY_GAP,
            ..bottom
        };
        self.push(ENTER, KeyBlock::Main, vec![top, seam, bottom]);
    }

    fn numpad(&mut self, layout: KeyboardLayout) {
        use KeyBlock::Numpad;
        self.run(
            &[
                k2("num_lock", "Num Lock", "Num", "Lk"),
                k("num_divide", "Dividir (numérico)", "/"),
                k("num_multiply", "Multiplicar (numérico)", "*"),
                k("num_minus", "Subtrair (numérico)", "-"),
            ],
            Numpad,
            1,
            76,
            4,
        );
        for (row, digits) in [
            (
                2,
                [
                    k("num_7", "7 (numérico)", "7"),
                    k("num_8", "8 (numérico)", "8"),
                    k("num_9", "9 (numérico)", "9"),
                ],
            ),
            (
                3,
                [
                    k("num_4", "4 (numérico)", "4"),
                    k("num_5", "5 (numérico)", "5"),
                    k("num_6", "6 (numérico)", "6"),
                ],
            ),
            (
                4,
                [
                    k("num_1", "1 (numérico)", "1"),
                    k("num_2", "2 (numérico)", "2"),
                    k("num_3", "3 (numérico)", "3"),
                ],
            ),
        ] {
            self.run(&digits, Numpad, row, 76, 4);
        }
        let plus = self.cell(2, 88, 4, 2);
        self.push(k("num_plus", "Somar (numérico)", "+"), Numpad, vec![plus]);
        let enter = self.cell(4, 88, 4, 2);
        self.push(
            k("num_enter", "Enter (numérico)", "Enter"),
            Numpad,
            vec![enter],
        );
        let zero = k("num_0", "0 (numérico)", "0");
        let period = k("num_period", "Ponto (numérico)", ".");
        if layout == KeyboardLayout::Abnt2 {
            let comma = k("num_comma", "Vírgula (numérico)", ",");
            self.run(&[zero, period, comma], Numpad, 5, 76, 4);
        } else {
            self.key(zero, Numpad, 5, 76, 8);
            self.key(period, Numpad, 5, 84, 4);
        }
    }
}

/// Layouts e formatos com desenho, na ordem dos seletores. Todos os pares
/// existem, então nenhuma combinação fica incompatível.
const LAYOUTS: [KeyboardLayout; 3] = [
    KeyboardLayout::Abnt2,
    KeyboardLayout::Ansi,
    KeyboardLayout::Iso,
];
const FORMATS: [(KeyboardFormat, &str); 5] = [
    (KeyboardFormat::FullSize, "full-size"),
    (KeyboardFormat::Tkl, "tkl"),
    (KeyboardFormat::Percent75, "75"),
    (KeyboardFormat::Percent65, "65"),
    (KeyboardFormat::Percent60, "60"),
];

pub fn keyboard_geometries() -> Vec<KeyboardGeometry> {
    LAYOUTS
        .into_iter()
        .flat_map(|layout| {
            FORMATS
                .into_iter()
                .map(move |(format, _)| keyboard_geometry(layout, format))
        })
        .collect()
}

/// Desenho do VATA PRO: o ABNT2 Full Size com o bloco numérico do ANSI, de "0"
/// largo e só a tecla ".". Esse teclado não tem a "," do ABNT2 genérico, e a
/// tecla depois do AltGr é a Fn, não uma segunda Super (vista no teclado).
pub fn vata_keyboard_geometry() -> KeyboardGeometry {
    let numpad = |key: &KeyGeometry| key.block == KeyBlock::Numpad;
    let mut geometry = keyboard_geometry(KeyboardLayout::Abnt2, KeyboardFormat::FullSize);
    let ansi = keyboard_geometry(KeyboardLayout::Ansi, KeyboardFormat::FullSize);
    geometry.id.push_str("-vata");
    geometry.keys.retain(|key| !numpad(key));
    geometry.keys.extend(ansi.keys.into_iter().filter(numpad));
    for key in &mut geometry.keys {
        if key.id == "key.super_right" {
            let (id, name, legend, _) = FN;
            key.id = format!("key.{id}");
            key.name = name.into();
            key.legend = legend.into();
        }
    }
    geometry
}

/// Geometria de um par, com as medidas do protótipo (Figma, REF-025).
pub fn keyboard_geometry(layout: KeyboardLayout, format: KeyboardFormat) -> KeyboardGeometry {
    use KeyBlock::{Main, Navigation};
    use KeyboardFormat::{FullSize, Percent60, Percent65, Percent75, Tkl};

    let ansi = layout == KeyboardLayout::Ansi;
    // Full Size e TKL separam a navegação; 75% e 65% a encostam no bloco
    // principal, com a seta para cima na linha do Shift.
    let separate = matches!(format, FullSize | Tkl);
    let compact_arrows = matches!(format, Percent75 | Percent65);
    let function_row = separate || format == Percent75;
    let legends = legends(layout);
    let mut b = Builder {
        function_row,
        function_gap: if separate { FUNCTION_GAP } else { 0 },
        keys: Vec::new(),
    };

    if function_row {
        b.key(ESCAPE, Main, 0, 0, 4);
        if separate {
            for (group, quarter) in FUNCTION.chunks(4).zip([8, 26, 44]) {
                b.run(group, Main, 0, quarter, 4);
            }
        } else {
            b.run(&FUNCTION, Main, 0, 4, 4);
        }
    }

    // Números. Sem linha de função, o Esc ocupa a primeira tecla.
    let first = if function_row { legends.first } else { ESCAPE };
    b.key(first, Main, 1, 0, 4);
    let digits: Vec<K> = DIGITS
        .into_iter()
        .zip(legends.symbols)
        .map(|((id, digit), symbol)| k2(id, digit, digit, symbol))
        .collect();
    b.run(&digits, Main, 1, 4, 4);
    b.run(
        &[
            k2("menos", "Hífen", "-", "_"),
            k2("igual", "Igual", "=", "+"),
        ],
        Main,
        1,
        44,
        4,
    );
    b.key(k("backspace", "Backspace", "⌫"), Main, 1, 52, 8);

    // Tab, QWERTY e Enter.
    b.key(k("tab", "Tab", "Tab"), Main, 2, 0, 6);
    b.letters("QWERTYUIOP", 2, 6);
    b.run(&legends.after_p, Main, 2, 46, 4);
    if ansi {
        b.key(BACKSLASH, Main, 2, 54, 6);
    } else {
        b.l_enter();
    }
    b.key(k2("caps_lock", "Caps Lock", "Caps", "Lock"), Main, 3, 0, 7);
    b.letters("ASDFGHJKL", 3, 7);
    b.run(legends.after_l, Main, 3, 43, 4);
    if ansi {
        b.key(ENTER, Main, 3, 51, 9);
    }

    // Shift, ZXCV e Shift. O ABNT2 e o ISO têm uma tecla a mais à esquerda. A
    // tecla / ? do ABNT2 não cabe quando a seta para cima fica nesta linha.
    let shift_left = k("shift_left", "Shift esquerdo", "Shift");
    if ansi {
        b.key(shift_left, Main, 4, 0, 9);
    } else {
        b.key(shift_left, Main, 4, 0, 5);
        b.key(BACKSLASH, Main, 4, 5, 4);
    }
    b.letters("ZXCVBNM", 4, 9);
    let after_m: &[K] = match layout {
        KeyboardLayout::Abnt2 if compact_arrows => &[COMMA, PERIOD, SEMICOLON],
        KeyboardLayout::Abnt2 => &[COMMA, PERIOD, SEMICOLON, SLASH_ABNT2],
        KeyboardLayout::Ansi | KeyboardLayout::Iso => &[COMMA, PERIOD, SLASH],
    };
    b.run(after_m, Main, 4, 37, 4);
    let shift = if after_m.len() == 4 { 53 } else { 49 };
    let row_end = if compact_arrows { 56 } else { 60 };
    b.key(
        k("shift_right", "Shift direito", "Shift"),
        Main,
        4,
        shift,
        row_end - shift,
    );

    // Modificadores e barra de espaço.
    b.run(
        &[
            k("control_left", "Ctrl esquerdo", "Ctrl"),
            k("super_left", "Super esquerdo", "Super"),
            k("alt_left", "Alt esquerdo", "Alt"),
        ],
        Main,
        5,
        0,
        5,
    );
    b.key(k("space", "Barra de espaço", ""), Main, 5, 15, 25);
    let alt = legends.alt_right;
    let menu = k("menu", "Menu", "Menu");
    let control = k("control_right", "Ctrl direito", "Ctrl");
    match format {
        FullSize | Tkl => {
            let super_right = k("super_right", "Super direito", "Super");
            b.run(&[alt, super_right, menu, control], Main, 5, 40, 5);
        }
        Percent75 => b.run(&[alt, FN, control], Main, 5, 40, 4),
        Percent65 => b.run(&[alt, FN], Main, 5, 40, 5),
        Percent60 => b.run(&[alt, FN, menu, control], Main, 5, 40, 5),
    }

    // Navegação e setas.
    match format {
        FullSize | Tkl => {
            b.run(&[PRINT_SCREEN, SCROLL_LOCK, PAUSE], Navigation, 0, 62, 4);
            b.run(&[INSERT, HOME, PAGE_UP], Navigation, 1, 62, 4);
            b.run(&[DELETE, END, PAGE_DOWN], Navigation, 2, 62, 4);
        }
        Percent75 | Percent65 => {
            let first = if format == Percent75 {
                b.run(&[PRINT_SCREEN, PAUSE, DELETE], Navigation, 0, 52, 4);
                HOME
            } else {
                DELETE
            };
            for (row, key) in (1..).zip([first, PAGE_UP, PAGE_DOWN, END]) {
                b.key(key, Navigation, row, 60, 4);
            }
        }
        Percent60 => {}
    }
    if format != Percent60 {
        let left = if separate { 62 } else { 52 };
        let up = k("arrow_up", "Seta para cima", "↑");
        b.key(up, Navigation, 4, left + 4, 4);
        b.run(
            &[
                k("arrow_left", "Seta para a esquerda", "←"),
                k("arrow_down", "Seta para baixo", "↓"),
                k("arrow_right", "Seta para a direita", "→"),
            ],
            Navigation,
            5,
            left,
            4,
        );
    }
    if format == FullSize {
        b.numpad(layout);
    }

    let (width, height) = b
        .keys
        .iter()
        .flat_map(|key| &key.rects)
        .fold((0, 0), |(w, h), rect| {
            (w.max(rect.x + rect.w), h.max(rect.y + rect.h))
        });
    KeyboardGeometry {
        id: geometry_id(layout, format),
        revision: LAYOUT_REVISION,
        layout,
        format,
        width,
        height,
        padding_x: FRAME_PADDING_X,
        padding_y: FRAME_PADDING_Y,
        keys: b.keys,
    }
}

fn geometry_id(layout: KeyboardLayout, format: KeyboardFormat) -> String {
    let layout = match layout {
        KeyboardLayout::Abnt2 => "abnt2",
        KeyboardLayout::Ansi => "ansi",
        KeyboardLayout::Iso => "iso",
    };
    let format = FORMATS
        .into_iter()
        .find_map(|(item, id)| (item == format).then_some(id))
        .expect("formato com desenho");
    format!("{layout}-{format}")
}

fn letter_key(letter: char) -> K {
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
    let (id, name, legend) = LETTERS[usize::from(letter as u8 - b'A')];
    k(id, name, legend)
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
        let layout = keyboard_geometry(KeyboardLayout::Abnt2, KeyboardFormat::FullSize);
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
    fn vata_has_a_double_zero_followed_only_by_the_period() {
        let generic = keyboard_geometry(KeyboardLayout::Abnt2, KeyboardFormat::FullSize);
        let vata = vata_keyboard_geometry();
        assert_eq!((vata.width, vata.height), (generic.width, generic.height));
        assert_eq!(vata.keys.len(), generic.keys.len() - 1);
        let rect = |geometry: &KeyboardGeometry, id: &str| {
            let key = geometry.keys.iter().find(|key| key.id == id);
            key.map(|key| key.rects[0])
        };
        assert_eq!(rect(&vata, "key.num_comma"), None);
        assert_eq!(
            rect(&vata, "key.num_period"),
            rect(&generic, "key.num_comma")
        );
        assert_eq!(rect(&vata, "key.num_0").unwrap().w, 2 * KEY_PITCH - KEY_GAP);
        // Depois do AltGr vem a Fn, no lugar da segunda Super.
        assert_eq!(rect(&vata, "key.super_right"), None);
        assert_eq!(rect(&vata, "key.fn"), rect(&generic, "key.super_right"));
        // As demais teclas são as do ABNT2 genérico.
        let own = [
            "key.num_0",
            "key.num_period",
            "key.num_comma",
            "key.super_right",
        ];
        for key in &generic.keys {
            if !own.contains(&key.id.as_str()) {
                assert!(vata.keys.contains(key), "{}", key.id);
            }
        }
    }

    #[test]
    fn every_pair_has_the_prototype_size_and_never_overlaps() {
        // Teclas de ABNT2, ANSI e ISO, largura e altura, por formato (Figma, REF-025).
        let expected = [
            ([107, 104, 105], (824, 220)),
            ([89, 87, 88], (662, 220)),
            ([85, 84, 85], (572, 212)),
            ([68, 67, 68], (572, 176)),
            ([63, 61, 62], (536, 176)),
        ];
        let all = keyboard_geometries();
        assert_eq!(all.len(), 15);
        assert_eq!(all.iter().map(|g| &g.id).collect::<HashSet<_>>().len(), 15);
        for (index, layout) in all.iter().enumerate() {
            let (counts, size) = expected[index % 5];
            assert_eq!(layout.keys.len(), counts[index / 5], "{}", layout.id);
            assert_eq!((layout.width, layout.height), size, "{}", layout.id);
            let ids: HashSet<_> = layout.keys.iter().map(|key| &key.id).collect();
            assert_eq!(ids.len(), layout.keys.len(), "{}", layout.id);
            let rects: Vec<_> = layout
                .keys
                .iter()
                .flat_map(|key| key.rects.iter().map(move |rect| (&key.id, rect)))
                .collect();
            for (index, (first_id, first)) in rects.iter().enumerate() {
                for (second_id, second) in &rects[index + 1..] {
                    assert!(
                        first_id == second_id || !overlaps(first, second),
                        "{}: {first_id} × {second_id}",
                        layout.id
                    );
                }
            }
        }
        assert_eq!((all[0].frame_width(), all[0].frame_height()), (864, 258));
    }

    #[test]
    fn layouts_differ_around_enter_and_shift() {
        for geometry in keyboard_geometries() {
            let key = |id: &str| geometry.keys.iter().find(|key| key.id == id);
            let ansi = geometry.layout == KeyboardLayout::Ansi;
            let compact = matches!(
                geometry.format,
                KeyboardFormat::Percent75 | KeyboardFormat::Percent65
            );
            assert_eq!(
                key("key.enter").unwrap().rects.len(),
                if ansi { 1 } else { 3 }
            );
            assert_eq!(
                key("key.shift_left").unwrap().rects[0].w,
                if ansi { 77 } else { 41 }
            );
            // A tecla extra do ABNT2 não cabe ao lado da seta para cima.
            assert_eq!(
                key("key.slash_abnt2").is_some(),
                geometry.layout == KeyboardLayout::Abnt2 && !compact
            );
            assert_eq!(
                key("key.num_0").is_some(),
                geometry.format == KeyboardFormat::FullSize
            );
        }
    }

    #[test]
    fn abnt2_distinguishes_the_l_enter_the_short_shift_and_the_tall_numpad_keys() {
        let layout = keyboard_geometry(KeyboardLayout::Abnt2, KeyboardFormat::FullSize);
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
