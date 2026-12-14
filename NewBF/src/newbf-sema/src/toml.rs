//! N49: as much of TOML as a `BeefProj.toml` and a `BeefSpace.toml` use:
//! tables, also by `[A.B]` and `A.B = …`, inline ones, lists, texts of all
//! four kinds, comments. A value may run over several lines. What cannot be
//! read is passed over to the next line: a project file that another tool
//! takes is not refused here.

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Toml {
    Table(Vec<(String, Toml)>),
    List(Vec<Toml>),
    Text(String),
    /// A number, a truth, a date: as it is written.
    Other(String),
}

static NONE: Toml = Toml::Table(Vec::new());

impl Toml {
    pub fn read(text: &str) -> Toml {
        let mut r = Reader { b: text.trim_start_matches('\u{feff}'), deep: 0 };
        let mut all = Toml::Table(Vec::new());
        let mut head: Vec<String> = Vec::new();
        loop {
            r.space(true);
            let Some(c) = r.peek() else { return all };
            if c == '[' {
                r.next();
                let list = r.eat('[');
                head = r.key().unwrap_or_default();
                if let Some(Toml::List(l)) = list.then(|| all.put(&head, Toml::List(Vec::new()))).flatten() {
                    l.push(Toml::Table(Vec::new()));
                } else {
                    all.put(&head, Toml::Table(Vec::new()));
                }
            } else if let Some((key, v)) = r.pair() {
                let path: Vec<String> = head.iter().cloned().chain(key).collect();
                all.put(&path, v);
            }
            r.line();
            r.deep = 0;
        }
    }

    /// Have `path` be `v`, unless it is something already; what is there now.
    fn put(&mut self, path: &[String], v: Toml) -> Option<&mut Toml> {
        let Some((first, rest)) = path.split_first() else { return Some(self) };
        if let Toml::List(l) = self {
            return l.last_mut()?.put(path, v);
        }
        let Toml::Table(t) = self else { return None };
        let i = t.iter().position(|(k, _)| k == first).unwrap_or_else(|| {
            t.push((first.clone(), if rest.is_empty() { v.clone() } else { Toml::Table(Vec::new()) }));
            t.len() - 1
        });
        t[i].1.put(rest, v)
    }

    pub fn get(&self, key: &str) -> Option<&Toml> {
        self.table().iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// What is under `key`; a table with nothing in it, if nothing is.
    pub fn at(&self, key: &str) -> &Toml {
        self.get(key).unwrap_or(&NONE)
    }

    pub fn table(&self) -> &[(String, Toml)] {
        if let Toml::Table(t) = self { t } else { &[] }
    }

    pub fn text(&self) -> Option<&str> {
        if let Toml::Text(t) = self { Some(t) } else { None }
    }

    /// The texts of a list.
    pub fn texts(&self) -> Vec<&str> {
        if let Toml::List(l) = self { l.iter().filter_map(Toml::text).collect() } else { Vec::new() }
    }
}

struct Reader<'a> {
    b: &'a str,
    deep: u32,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.b.chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.b = &self.b[c.len_utf8()..];
        Some(c)
    }

    fn eat(&mut self, c: char) -> bool {
        let there = self.b.starts_with(c);
        if there {
            self.next();
        }
        there
    }

    /// Pass over blanks and comments, and with `lines` the ends of lines.
    fn space(&mut self, lines: bool) {
        loop {
            self.b = self.b.trim_start_matches(|c: char| c != '\n' && c.is_whitespace() || lines && c == '\n');
            if !self.b.starts_with('#') {
                return;
            }
            self.line();
        }
    }

    /// Pass over the rest of the line.
    fn line(&mut self) {
        self.b = &self.b[self.b.find('\n').unwrap_or(self.b.len())..];
    }

    fn word(&mut self, until: impl Fn(char) -> bool) -> String {
        let n = self.b.find(|c: char| c.is_whitespace() || c == '#' || until(c)).unwrap_or(self.b.len());
        let w = self.b[..n].to_string();
        self.b = &self.b[n..];
        w
    }

    /// `A."B c".D`
    fn key(&mut self) -> Option<Vec<String>> {
        let mut all = Vec::new();
        loop {
            self.space(false);
            let part = match self.peek()? {
                '"' | '\'' => self.text()?,
                _ => self.word(|c| "=.]},{[\"".contains(c)),
            };
            if part.is_empty() {
                return None;
            }
            all.push(part);
            self.space(false);
            if !self.eat('.') {
                return Some(all);
            }
        }
    }

    fn pair(&mut self) -> Option<(Vec<String>, Toml)> {
        let k = self.key()?;
        self.space(false);
        if !self.eat('=') {
            return None;
        }
        self.space(false);
        Some((k, self.value()?))
    }

    fn value(&mut self) -> Option<Toml> {
        let close = match self.peek()? {
            '"' | '\'' => return self.text().map(Toml::Text),
            '[' => ']',
            '{' => '}',
            _ => return Some(self.word(|c| ",]}".contains(c))).filter(|w| !w.is_empty()).map(Toml::Other),
        };
        self.next();
        self.deep += 1;
        if self.deep > 64 {
            return None;
        }
        let (mut list, mut table) = (Vec::new(), Toml::Table(Vec::new()));
        loop {
            self.space(true);
            if self.eat(close) {
                self.deep -= 1;
                return Some(if close == ']' { Toml::List(list) } else { table });
            }
            if self.eat(',') {
                continue;
            }
            if close == ']' {
                list.push(self.value()?);
            } else {
                let (k, v) = self.pair()?;
                table.put(&k, v);
            }
        }
    }

    fn text(&mut self) -> Option<String> {
        let quote = self.next()?;
        let long = self.b.len() >= 2 && self.b.chars().take(2).all(|c| c == quote);
        let end = quote.to_string().repeat(if long { 3 } else { 1 });
        if long {
            self.b = &self.b[2..];
            self.b = self.b.strip_prefix('\r').unwrap_or(self.b);
            self.b = self.b.strip_prefix('\n').unwrap_or(self.b);
        }
        // (`""`: the two after the first are not quotes both.)
        let mut out = String::new();
        loop {
            if self.b.starts_with(&end) {
                self.b = &self.b[end.len()..];
                return Some(out);
            }
            // (The line is passed over then, and not the one after it.)
            if !long && self.peek() == Some('\n') {
                return None;
            }
            match self.next()? {
                '\\' if quote == '"' => match self.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'e' => out.push('\u{1b}'),
                    u @ ('u' | 'U') => {
                        let n = if u == 'u' { 4 } else { 8 };
                        let c = self.b.get(..n).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32)?;
                        self.b = &self.b[n..];
                        out.push(c);
                    }
                    c if c.is_whitespace() => self.b = self.b.trim_start(),
                    c => out.push(c),
                },
                c => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_project_file_has() {
        let t = Toml::read(
            "\u{feff}FileVersion = 1 # one\r\nDependencies = {corlib = \"*\", LibA = {Path = \"../A, B\"}, \"Beef.Linq\" = \"*\"}\r\n\
             [Project]\nName = \"T # \\\"x\\\" \\u00e9\"\nEmpty = \"\"\nRaw = 'C:\\n'\n\n\
             [Configs.Debug.\"macOS\"]\nPreprocessorMacros = [ \"A\", # a ]\n\t\"B\",\n\n\t'C',\n]\nX.Y = true\n\
             [Configs.Test]\nmacOS = {PreprocessorMacros = [], Z = {\n A = 1 }}\n[[L]]\nA = 1\n[[L]]\nA = 2\n",
        );
        let names: Vec<_> = t.at("Dependencies").table().iter().map(|p| p.0.as_str()).collect();
        assert_eq!(names, ["corlib", "LibA", "Beef.Linq"]);
        assert_eq!(t.at("Dependencies").at("LibA").at("Path").text(), Some("../A, B"));
        assert_eq!(t.at("Project").at("Name").text(), Some("T # \"x\" é"));
        assert_eq!(t.at("Project").at("Empty").text(), Some(""));
        assert_eq!(t.at("Project").at("Raw").text(), Some("C:\\n"));
        let mac = t.at("Configs").at("Debug").at("macOS");
        assert_eq!(mac.at("PreprocessorMacros").texts(), ["A", "B", "C"]);
        assert_eq!(mac.at("X").at("Y"), &Toml::Other("true".into()));
        assert_eq!(t.at("Configs").at("Test").at("macOS").get("PreprocessorMacros"), Some(&Toml::List(vec![])));
        assert!(t.at("Configs").at("Test").at("Linux64").get("PreprocessorMacros").is_none());
        assert!(matches!(t.at("L"), Toml::List(l) if l.len() == 2 && l[1].at("A") == &Toml::Other("2".into())));
    }

    #[test]
    fn what_cannot_be_read_is_passed_over() {
        let t = Toml::read("what\nA = \n= 3\nB = \"open\nC = [1, \n2]\nD = \"\"\"\na\n\"b\"\"\"\"\n[\nE = 1");
        assert_eq!(t.at("C"), &Toml::List(vec![Toml::Other("1".into()), Toml::Other("2".into())]));
        assert!(t.get("A").is_none() && t.get("B").is_none());
        for text in ["[", "[[", "a", "a=", "a=[", "a={b", "\"", "a='''", "a=\"\\u12\"", &format!("a={}", "[".repeat(9999))] {
            Toml::read(text);
        }
    }
}
