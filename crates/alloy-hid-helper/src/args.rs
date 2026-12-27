//! Gramática estrita da linha de comando. Nada além destas formas é aceito:
//!
//! ```text
//! alloy-hid-helper vata --protocol 2 read
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> effect <id>
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> brightness <nível>
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> speed <nível>
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> direction <first|second>
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> color <RRGGBB>
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> palette <posição>
//! alloy-hid-helper vata --protocol 2 apply --unit <token> --state <sha256> keys <RRGGBB por tecla>
//! ```
//!
//! `keys` leva a cor de cada tecla oferecida, na ordem fixa do núcleo e nem uma
//! a mais. Não há caminho, offset, comando HID nem bytes livres. A validação de
//! capacidade acontece depois, contra o estado lido do teclado. A versão do
//! protocolo (`wire::VERSION`) é obrigatória: um aplicativo de outra versão é
//! recusado antes de qualquer acesso, assim como este auxiliar é recusado por
//! um aplicativo de outra versão.

use std::ffi::OsString;

use alloy_core::vata::{
    keys::KeyColors, reading::DirectionChoice, wire::valid_unit, writing::Change,
};

// Um comando por processo: o tamanho não importa.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Read,
    Apply {
        unit: String,
        state: String,
        change: Change,
    },
}

const MAX_ARGUMENT: usize = 96;
/// Posição do valor de `keys`, o único argumento longo.
const VALUE: usize = 9;

fn level(text: &str) -> Option<u8> {
    let canonical = text == "0" || (!text.starts_with('0') && text.len() <= 3);
    (canonical && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn rgb(text: &str) -> Option<Change> {
    if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&text[index..index + 2], 16).ok();
    Some(Change::Color {
        r: channel(0)?,
        g: channel(2)?,
        b: channel(4)?,
    })
}

fn digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `arguments` sem o nome do programa.
pub fn parse(arguments: &[OsString]) -> Option<Command> {
    let mut words = Vec::with_capacity(arguments.len());
    for argument in arguments {
        let word = argument.to_str()?;
        let limit = if words.len() == VALUE && words[VALUE - 1] == "keys" {
            KeyColors::TEXT
        } else {
            MAX_ARGUMENT
        };
        if word.is_empty() || word.len() > limit || !word.is_ascii() {
            return None;
        }
        words.push(word);
    }
    let version = alloy_core::vata::wire::VERSION.to_string();
    let ["vata", "--protocol", protocol, operation @ ..] = words.as_slice() else {
        return None;
    };
    if *protocol != version {
        return None;
    }
    match operation {
        ["read"] => Some(Command::Read),
        ["apply", "--unit", unit, "--state", state, kind, value] => {
            if !valid_unit(unit) || !digest(state) {
                return None;
            }
            let change = match *kind {
                "effect" => Change::Effect { id: level(value)? },
                "brightness" => Change::Brightness {
                    value: level(value)?,
                },
                "speed" => Change::Speed {
                    value: level(value)?,
                },
                "direction" => Change::Direction {
                    choice: match *value {
                        "first" => DirectionChoice::First,
                        "second" => DirectionChoice::Second,
                        _ => return None,
                    },
                },
                "color" => rgb(value)?,
                "palette" => Change::Palette {
                    position: level(value)?,
                },
                "keys" => Change::Keys {
                    colors: KeyColors::parse(value)?,
                },
                _ => return None,
            };
            Some(Command::Apply {
                unit: (*unit).to_owned(),
                state: (*state).to_owned(),
                change,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<OsString> {
        line.split(' ').map(OsString::from).collect()
    }

    const STATE: &str = "0e07db32104ebfad54a0aef39cf7ba5ba1e6ea457be92c58ef214f2fb78b4585";

    #[test]
    fn only_the_documented_forms_are_accepted() {
        assert_eq!(parse(&words("vata --protocol 2 read")), Some(Command::Read));
        let apply = |tail: &str| {
            parse(&words(&format!(
                "vata --protocol 2 apply --unit b3d5:3-4:241:2 --state {STATE} {tail}"
            )))
        };
        assert_eq!(
            apply("brightness 0"),
            Some(Command::Apply {
                unit: "b3d5:3-4:241:2".into(),
                state: STATE.into(),
                change: Change::Brightness { value: 0 }
            })
        );
        assert!(matches!(
            apply("effect 6"),
            Some(Command::Apply {
                change: Change::Effect { id: 6 },
                ..
            })
        ));
        assert!(matches!(
            apply("speed 25"),
            Some(Command::Apply {
                change: Change::Speed { value: 25 },
                ..
            })
        ));
        assert!(matches!(
            apply("color 00Ff10"),
            Some(Command::Apply {
                change: Change::Color {
                    r: 0,
                    g: 255,
                    b: 16
                },
                ..
            })
        ));
        for bad in [
            "brightness 256",
            "brightness -1",
            "brightness 05",
            "brightness +5",
            "brightness 0x5",
            "brightness",
            "speed 1e2",
            "color #00ff00",
            "color 00ff0",
            "color 00ff00ff",
            "direction 255",
            "direction up",
            "direction First",
            "palette",
            "palette 01",
            "palette red",
            "raw 04010001",
            "keys ff0000",
            "effect 6 extra",
        ] {
            assert_eq!(apply(bad), None, "{bad}");
        }
        for bad in [
            "",
            "vata",
            // Gramática da 07.5, sem protocolo, e versões alheias.
            "vata read",
            "vata --protocol 1 read",
            "vata --protocol 3 read",
            "vata --protocol 02 read",
            "vata --protocol read",
            "--protocol 2 vata read",
            "vata --protocol 2 read extra",
            "vata --protocol 2 write",
            "astro --protocol 2 read",
            "vata --protocol 2 apply --state x --unit y brightness 4",
            "vata --protocol 2 apply --unit ../dev/hidraw0 --state 00 brightness 4",
        ] {
            assert_eq!(parse(&words(bad)), None, "{bad}");
        }
        // Uma tecla a menos, uma a mais, fora do formato ou longo em outro campo.
        for (kind, value) in [
            ("keys", "0a".repeat(105 * 3)),
            ("keys", "0a".repeat(107 * 3)),
            ("keys", "zz".repeat(106 * 3)),
            ("color", "0a".repeat(106 * 3)),
        ] {
            assert_eq!(apply(&format!("{kind} {value}")), None, "{kind}");
        }
        // Digest em maiúsculas, curto ou com caracteres alheios.
        let upper = STATE.to_uppercase();
        assert_eq!(
            parse(&words(&format!(
                "vata --protocol 2 apply --unit u1 --state {upper} speed 3"
            ))),
            None
        );
        // Argumento não UTF-8 ou longo demais.
        use std::os::unix::ffi::OsStringExt;
        let mut odd = words("vata --protocol 2 read");
        odd[3] = OsString::from_vec(vec![0xff, 0xfe]);
        assert_eq!(parse(&odd), None);
        assert_eq!(
            parse(&words(&format!("vata --protocol 2 {}", "r".repeat(97)))),
            None
        );
    }

    #[test]
    fn the_rendered_read_is_the_accepted_read() {
        let rendered: Vec<OsString> = alloy_core::vata::wire::read_arguments()
            .into_iter()
            .map(Into::into)
            .collect();
        assert_eq!(parse(&rendered), Some(Command::Read));
    }

    #[test]
    fn rendered_arguments_parse_back_to_the_same_change() {
        for change in [
            Change::Effect { id: 12 },
            Change::Brightness { value: 4 },
            Change::Speed { value: 3 },
            Change::Direction {
                choice: DirectionChoice::First,
            },
            Change::Direction {
                choice: DirectionChoice::Second,
            },
            Change::Color { r: 1, g: 2, b: 255 },
            Change::Palette { position: 3 },
            Change::Keys {
                colors: alloy_core::vata::keys::sample(),
            },
        ] {
            let rendered: Vec<OsString> = alloy_core::vata::wire::arguments("u1", STATE, change)
                .into_iter()
                .map(Into::into)
                .collect();
            assert_eq!(
                parse(&rendered),
                Some(Command::Apply {
                    unit: "u1".into(),
                    state: STATE.into(),
                    change
                })
            );
        }
    }
}
