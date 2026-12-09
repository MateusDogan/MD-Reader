//! Converte o conteúdo de um arquivo em texto, mesmo quando ele não está em UTF-8 (#21).
//!
//! Ordem: marca de ordem de bytes (BOM) de UTF-8 ou UTF-16; UTF-8 válido; senão Windows-1252,
//! a codificação mais comum em arquivos antigos do Windows (é um superconjunto do Latin-1
//! para tudo o que se imprime).

/// Texto decodificado e o nome da codificação, quando não é UTF-8.
pub fn decodificar(bytes: &[u8]) -> (String, Option<&'static str>) {
    if let Some(resto) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(resto).into_owned(), None);
    }
    if let Some(resto) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return (utf16(resto, u16::from_le_bytes), Some("UTF-16 LE"));
    }
    if let Some(resto) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return (utf16(resto, u16::from_be_bytes), Some("UTF-16 BE"));
    }
    match std::str::from_utf8(bytes) {
        Ok(t) => (t.to_owned(), None),
        Err(_) => (bytes.iter().map(|&b| windows_1252(b)).collect(), Some("Windows-1252")),
    }
}

fn utf16(bytes: &[u8], par: fn([u8; 2]) -> u16) -> String {
    let unidades: Vec<u16> = bytes.chunks_exact(2).map(|c| par([c[0], c[1]])).collect();
    String::from_utf16_lossy(&unidades)
}

/// Windows-1252: igual ao Latin-1, menos a faixa 0x80–0x9F (aspas curvas, travessão, €…).
fn windows_1252(b: u8) -> char {
    const FAIXA_80: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => FAIXA_80[(b - 0x80) as usize],
        _ => b as char,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn utf8_continua_igual() {
        assert_eq!(decodificar("ação".as_bytes()), ("ação".to_owned(), None));
        assert_eq!(decodificar(b"\xEF\xBB\xBFoi"), ("oi".to_owned(), None));
    }

    #[test]
    fn windows_1252() {
        // "ação — “ok” €" gravado em Windows-1252
        let bytes = b"a\xE7\xE3o \x97 \x93ok\x94 \x80";
        assert_eq!(decodificar(bytes), ("ação — “ok” €".to_owned(), Some("Windows-1252")));
    }

    #[test]
    fn utf16_com_bom() {
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain("ção".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decodificar(&le), ("ção".to_owned(), Some("UTF-16 LE")));
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain("ção".encode_utf16().flat_map(u16::to_be_bytes)).collect();
        assert_eq!(decodificar(&be), ("ção".to_owned(), Some("UTF-16 BE")));
    }
}
