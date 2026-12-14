//! N48: what an editor asks while somebody types: programs that are cut off,
//! and a question where they are.

use newbf_lsp::Session;
use newbf_lsp::json::{Json, map};

use crate::half_written::Case;

const URI: &str = "file:///nowhere/typed.bf";

/// Where in `whole` the text of a case is cut off, or has something missing.
fn place(whole: &str, text: &str) -> usize {
    let same = whole.bytes().zip(text.bytes()).take_while(|(a, b)| a == b).count().min(text.len());
    (0..=same).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0)
}

/// Ask all that is asked there. A panic of one is a panic of this.
pub fn ask(whole: &str, case: &Case) {
    let mut s = Session::new();
    s.open(URI, &case.text);
    let at = place(whole, &case.text);
    let q = map([("textDocument", map([("uri", URI.into())])), ("position", Session::position(&case.text, at))]);
    for m in ["completion", "signatureHelp", "hover", "definition", "references", "documentSymbol"] {
        let _ = s.ask(&format!("textDocument/{m}"), &q);
    }
}

/// The names offered after the dot (or in the name) at the byte `at`.
pub fn offered(src: &str, at: usize) -> Vec<String> {
    let mut s = Session::new();
    s.open(URI, src);
    let q = map([("textDocument", map([("uri", URI.into())])), ("position", Session::position(src, at))]);
    let a = s.ask("textDocument/completion", &q).unwrap_or(Json::Null);
    a.at("items").list().iter().filter_map(|i| Some(i.at("label").str()?.to_string())).collect()
}
