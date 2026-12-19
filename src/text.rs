//! Line splitting and LSP positions (UTF-16 code units).

use tower_lsp::lsp_types::{Position, Range};

/// Splits `text` into lines without their terminators (`\n` or `\r\n`).
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l))
}

/// UTF-16 column of byte offset `byte` in `line`.
pub fn utf16_col(line: &str, byte: usize) -> u32 {
    let prefix = &line[..byte];
    if prefix.is_ascii() {
        byte as u32
    } else {
        prefix.chars().map(char::len_utf16).sum::<usize>() as u32
    }
}

/// Byte offset in `line` of UTF-16 column `col`, clamped to the line end.
pub fn byte_of_col(line: &str, col: u32) -> usize {
    if line.is_ascii() {
        return (col as usize).min(line.len());
    }
    let mut units = 0u32;
    for (i, c) in line.char_indices() {
        if units >= col {
            return i;
        }
        units += c.len_utf16() as u32;
    }
    line.len()
}

pub fn range(line_no: u32, line: &str, start: usize, end: usize) -> Range {
    Range::new(
        Position::new(line_no, utf16_col(line, start)),
        Position::new(line_no, utf16_col(line, end)),
    )
}

pub fn contains(r: &Range, p: Position) -> bool {
    r.start.line == p.line && r.start.character <= p.character && p.character <= r.end.character
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_columns_count_surrogate_pairs() {
        let line = "🎯 FR-001";
        let byte = line.find("FR").unwrap();
        assert_eq!(utf16_col(line, byte), 3);
        assert_eq!(byte_of_col(line, 3), byte);
    }

    #[test]
    fn crlf_is_stripped() {
        assert_eq!(lines("a\r\nb").collect::<Vec<_>>(), ["a", "b"]);
    }
}
