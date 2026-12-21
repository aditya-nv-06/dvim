use std::io::{self, Read};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Char(char),
    Ctrl(char),
    CtrlSpace,
    Alt(char),
    AltX,
    Escape,
    Enter,
    Backspace,
    Tab,
    BackTab,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

fn read_byte(reader: &mut impl Read) -> io::Result<Option<u8>> {
    let mut byte = [0u8; 1];
    match reader.read(&mut byte)? {
        0 => Ok(None),
        _ => Ok(Some(byte[0])),
    }
}

fn read_escape_sequence(reader: &mut impl Read) -> io::Result<Key> {
    let Some(next) = read_byte(reader)? else {
        return Ok(Key::Escape);
    };
    if next == b'[' || next == b'O' {
        let Some(code) = read_byte(reader)? else {
            return Ok(Key::Escape);
        };
        let key = match code {
            b'A' => Key::Up,
            b'B' => Key::Down,
            b'C' => Key::Right,
            b'D' => Key::Left,
            b'H' => Key::Home,
            b'F' => Key::End,
            b'Z' => Key::BackTab,
            b'0'..=b'9' => {
                let mut params = vec![code];
                let mut final_byte = None;
                for _ in 0..8 {
                    let Some(byte) = read_byte(reader)? else {
                        break;
                    };
                    if byte.is_ascii_alphabetic() || byte == b'~' {
                        final_byte = Some(byte);
                        break;
                    }
                    params.push(byte);
                }
                match final_byte {
                    Some(b'A') => Key::Up,
                    Some(b'B') => Key::Down,
                    Some(b'C') => Key::Right,
                    Some(b'D') => Key::Left,
                    Some(b'H') => Key::Home,
                    Some(b'F') => Key::End,
                    Some(b'~') => match params.as_slice() {
                        [b'1'] | [b'7'] => Key::Home,
                        [b'3'] => Key::Delete,
                        [b'4'] | [b'8'] => Key::End,
                        [b'5'] => Key::PageUp,
                        [b'6'] => Key::PageDown,
                        _ => Key::Escape,
                    },
                    _ => Key::Escape,
                }
            }
            _ => Key::Escape,
        };
        Ok(key)
    } else if next == b'x' || next == b'X' {
        Ok(Key::AltX)
    } else if next.is_ascii_graphic() {
        Ok(Key::Alt(next as char))
    } else {
        Ok(Key::Escape)
    }
}

pub(crate) fn read_key(reader: &mut impl Read) -> io::Result<Option<Key>> {
    let Some(byte) = read_byte(reader)? else {
        return Ok(None);
    };
    let key = match byte {
        0 => Key::CtrlSpace,
        8 | 127 => Key::Backspace,
        9 => Key::Tab,
        10 | 13 => Key::Enter,
        1..=26 => Key::Ctrl((b'a' + byte - 1) as char),
        27 => read_escape_sequence(reader)?,
        byte if byte.is_ascii() => Key::Char(byte as char),
        byte => {
            let length = if byte & 0b1111_1000 == 0b1111_0000 {
                4
            } else if byte & 0b1111_0000 == 0b1110_0000 {
                3
            } else if byte & 0b1110_0000 == 0b1100_0000 {
                2
            } else {
                1
            };
            let mut encoded = vec![byte];
            for _ in 1..length {
                if let Some(next) = read_byte(reader)? {
                    encoded.push(next);
                } else {
                    break;
                }
            }
            let decoded = String::from_utf8(encoded).unwrap_or_else(|_| "\u{FFFD}".to_owned());
            Key::Char(decoded.chars().next().unwrap_or('\u{FFFD}'))
        }
    };
    Ok(Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn decodes_backtab_and_alt_navigation_keys() {
        let mut backtab = Cursor::new(b"\x1b[Z");
        assert_eq!(read_key(&mut backtab).unwrap(), Some(Key::BackTab));

        let mut alt_h = Cursor::new(b"\x1bh");
        assert_eq!(read_key(&mut alt_h).unwrap(), Some(Key::Alt('h')));

        let mut alt_2 = Cursor::new(b"\x1b2");
        assert_eq!(read_key(&mut alt_2).unwrap(), Some(Key::Alt('2')));

        let mut alt_x = Cursor::new(b"\x1bx");
        assert_eq!(read_key(&mut alt_x).unwrap(), Some(Key::AltX));
    }
}
