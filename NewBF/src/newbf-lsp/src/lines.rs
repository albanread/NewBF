//! The places of a text as an editor counts them: lines from 0, and in a line
//! the 16-bit units of UTF-16 before it.

/// Where each line of a text begins.
#[derive(Clone, Debug, Default)]
pub struct Lines {
    starts: Vec<u32>,
}

impl Lines {
    pub fn of(text: &str) -> Lines {
        let b = text.as_bytes();
        let mut starts = vec![0];
        for (i, c) in b.iter().enumerate() {
            // (`\r\n` is one end of a line, and `\r` alone is one too.)
            if *c == b'\n' || *c == b'\r' && b.get(i + 1) != Some(&b'\n') {
                starts.push(i as u32 + 1);
            }
        }
        Lines { starts }
    }

    /// The line and the unit in it of the byte `at`.
    pub fn place(&self, text: &str, at: u32) -> (u32, u32) {
        let mut at = (at as usize).min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let line = self.starts.partition_point(|s| *s as usize <= at) - 1;
        let units = text[self.starts[line] as usize..at].encode_utf16().count();
        (line as u32, units as u32)
    }

    /// The byte at a place. One past the end of a line is its end, one past
    /// the last line the end of the text, one inside a character its start.
    pub fn byte(&self, text: &str, line: u32, unit: u32) -> u32 {
        let Some(from) = self.starts.get(line as usize).map(|s| *s as usize) else { return text.len() as u32 };
        let to = self.starts.get(line as usize + 1).map_or(text.len(), |s| *s as usize);
        let row = text[from..to].trim_end_matches(['\n', '\r']);
        let mut left = unit as usize;
        for (i, c) in row.char_indices() {
            if left < c.len_utf16() {
                return (from + i) as u32;
            }
            left -= c.len_utf16();
        }
        (from + row.len()) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_there_and_back() {
        let text = "aé😀b\r\n\tx\r\rlast é";
        let l = Lines::of(text);
        assert_eq!(l.place(text, text.find('b').unwrap() as u32), (0, 4));
        assert_eq!(l.byte(text, 0, 4), text.find('b').unwrap() as u32);
        assert_eq!(l.place(text, text.find('x').unwrap() as u32), (1, 1));
        assert_eq!(l.place(text, text.find("last").unwrap() as u32), (3, 0));
        assert_eq!(l.place(text, text.len() as u32), (3, 6));
        for (i, _) in text.char_indices().filter(|(_, c)| *c != '\n' && *c != '\r') {
            let (line, unit) = l.place(text, i as u32);
            assert_eq!(l.byte(text, line, unit), i as u32);
        }
    }

    #[test]
    fn places_that_are_not_there() {
        let text = "ab\r\n😀c\n";
        let l = Lines::of(text);
        assert_eq!(l.byte(text, 0, 99), 2);
        assert_eq!(l.byte(text, 9, 0), text.len() as u32);
        // (Inside the character.)
        assert_eq!(l.byte(text, 1, 1), 4);
        assert_eq!(l.byte(text, 1, 2), 8);
        assert_eq!(l.place(text, 5), (1, 0));
        assert_eq!(Lines::of("").place("", 7), (0, 0));
    }
}
