//! N38: a namespace's `static { … }` blocks are one type of globals, however
//! many blocks and files they come from. NewBF knows the first as the class
//! `{` (N29); here each later one becomes `extension { { … }`, which extends
//! it.

use crate::fxmap::HashSet;
use newbf_lexer::FileId;
use newbf_parser::{CompUnit, Item, Modifier, parse_file};

/// The files with a later block of some namespace, as they are to be read.
pub(crate) fn merge(files: &[(&str, &CompUnit, FileId)]) -> Vec<Option<(String, CompUnit)>> {
    let mut seen: HashSet<String> = HashSet::default();
    files
        .iter()
        .map(|(src, unit, id)| {
            let mut edits = Vec::new();
            blocks(&unit.items, "", src, &mut seen, &mut edits);
            if edits.is_empty() {
                return None;
            }
            let text = crate::const_type::apply(src, edits);
            let unit = parse_file(&text, *id).0;
            Some((text, unit))
        })
        .collect()
}

fn blocks(items: &[Item], ns: &str, src: &str, seen: &mut HashSet<String>, edits: &mut Vec<(usize, usize, String)>) {
    // `namespace A;` holds for the rest of the file.
    let mut ns = ns.to_string();
    for it in items {
        match it {
            Item::Namespace { path, body, .. } => {
                let p = path.span().text(src);
                let full = if ns.is_empty() { p.to_string() } else { format!("{ns}.{p}") };
                match body {
                    Some(b) => blocks(b, &full, src, seen, edits),
                    None => ns = full,
                }
            }
            Item::Type(td) if td.name.text(src) == "{" => {
                if seen.insert(ns.clone()) {
                    continue;
                }
                let mut kw = Some("extension");
                for (_, sp) in td.modifiers.iter().filter(|(m, _)| matches!(m, Modifier::Static)) {
                    edits.push((sp.lo as usize, sp.hi as usize, kw.take().unwrap_or("").to_string()));
                }
                let word = kw.map_or(String::new(), |k| format!("{k} "));
                edits.push((td.name.lo as usize, td.name.hi as usize, format!("{word}{{ {{")));
            }
            _ => {}
        }
    }
}
