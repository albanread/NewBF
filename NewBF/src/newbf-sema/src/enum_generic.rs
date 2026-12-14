//! N46: the generic methods of an enum whose cases have no values. Such an
//! enum is a number to lowering and no type that a method could be a generic
//! one of, so each goes into a static class beside the enum, on the line that
//! the enum ends on: `T Pick<T>(T a)` of `Mode` as
//! `static T Pick<T>(this Mode __self, T a)`, which `mode.Pick(1)` calls as it
//! stands; a static one is called by the class.
//!
//! Not done: one that is `mut`, one with `this` inside an interpolated string.

use crate::const_type::each_type;
use crate::fxmap::{HashMap, HashSet};
use newbf_lexer::{FileId, Token, TokenKind, lex};
use newbf_parser::{CompUnit, Member, Modifier, TypeDecl, TypeKind};

type Edits = Vec<(usize, usize, String)>;

/// What is said of one enum.
#[derive(Default)]
struct Of {
    /// Its members that a bare name reads: whether each is static, and
    /// whether the class beside the enum may name it.
    names: HashMap<String, (bool, bool)>,
    /// The classes of its generic static methods, by name.
    statics: HashMap<String, String>,
    /// Its generic instance methods.
    methods: HashSet<String>,
}

fn is_static(modifiers: &[(Modifier, newbf_lexer::Span)]) -> bool {
    modifiers.iter().any(|(m, _)| matches!(m, Modifier::Static | Modifier::Const))
}

fn generic(m: &Member) -> bool {
    matches!(m, Member::Method { generic_params, modifiers, .. } if !generic_params.is_empty() && !modifiers.iter().any(|(m, _)| *m == Modifier::Mut))
}

fn class_of(td: &TypeDecl, src: &str) -> String {
    format!("__NewBFOf{}_{}", td.name.text(src), td.span.lo)
}

pub(crate) fn enum_generic_edits(files: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); files.len()];
    let mut enums: HashMap<String, Of> = HashMap::default();
    for (src, unit) in files.iter().filter(|(s, _)| s.contains("enum")) {
        each_type(&unit.items, &mut |td| {
            if crate::using_fwd::is_plain_enum(td) {
                enums.entry(td.name.text(src).to_string()).or_default();
            }
        });
    }
    if enums.is_empty() {
        return out;
    }
    let is = |td: &TypeDecl| crate::using_fwd::is_plain_enum(td) || td.kind == TypeKind::Extension && td.generic_params.is_empty();
    let mut any = false;
    for (src, unit) in files {
        each_type(&unit.items, &mut |td| {
            let Some(of) = enums.get_mut(td.name.text(src)).filter(|_| is(td)) else { return };
            for m in &td.members {
                let open = |ms: &[(Modifier, _)]| ms.iter().any(|(m, _)| matches!(m, Modifier::Public | Modifier::Internal));
                let (name, fixed, seen) = match m {
                    Member::Method { name, modifiers, .. } if generic(m) => {
                        any = true;
                        let n = name.text(src).to_string();
                        if is_static(modifiers) {
                            of.statics.insert(n, class_of(td, src));
                        } else {
                            of.methods.insert(n);
                        }
                        continue;
                    }
                    Member::Method { name, modifiers, .. } | Member::Property { name, modifiers, .. } => (name, is_static(modifiers), open(modifiers)),
                    Member::Field { name, modifiers, .. } => (name, true, open(modifiers)),
                    Member::EnumCase { name, .. } => (name, true, true),
                    _ => continue,
                };
                of.names.insert(name.text(src).to_string(), (fixed, seen));
            }
        });
    }
    if !any {
        return out;
    }
    for ((src, unit), out) in files.iter().zip(&mut out) {
        let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
        let text = |i: usize| toks.get(i).map_or("", |t| t.span.text(src));
        let called = |i: usize| matches!(text(i + 1), "(" | "<");
        // `Mode.Twice(4)`
        for i in 2..toks.len() {
            if toks[i].kind == TokenKind::Ident
                && called(i)
                && text(i - 1) == "."
                && let Some(c) = enums.get(text(i - 2)).and_then(|of| of.statics.get(text(i)))
            {
                out.push((toks[i - 2].span.lo as usize, toks[i - 2].span.hi as usize, c.clone()));
            }
        }
        each_type(&unit.items, &mut |td| {
            let en = td.name.text(src);
            let Some(of) = enums.get(en).filter(|_| is(td)) else { return };
            let range = |lo: u32, hi: u32| toks.partition_point(|t| t.span.lo < lo)..toks.partition_point(|t| t.span.lo < hi);
            // What stands for the bare name at `i`, in a method whose own
            // `names` hide the enum's.
            let bare = |i: usize, moved: bool| -> Option<String> {
                let n = text(i);
                if toks[i].kind != TokenKind::Ident || i == 0 || text(i - 1) == "." {
                    return None;
                }
                if called(i) {
                    if let Some(c) = of.statics.get(n) {
                        return Some(format!("{c}.{n}"));
                    }
                    if of.methods.contains(n) {
                        return Some(format!("{}.{n}", if moved { "__self" } else { "this" }));
                    }
                }
                let (fixed, seen) = *of.names.get(n).filter(|_| moved)?;
                Some(format!("{}.{}{n}", if fixed { en } else { "__self" }, if seen { "" } else { "[Friend]" }))
            };
            let mut made = String::new();
            for m in &td.members {
                let Member::Method { span, name, modifiers, params, .. } = m else {
                    for i in range(m.span().lo, m.span().hi) {
                        out.extend(bare(i, false).map(|t| (toks[i].span.lo as usize, toks[i].span.hi as usize, t)));
                    }
                    continue;
                };
                let all = range(span.lo, span.hi);
                let mut own: HashSet<&str> = params.iter().filter_map(|p| p.name).map(|s| s.text(src)).collect();
                own.extend(all.clone().filter(|i| toks[*i].kind == TokenKind::Ident && (toks[i - 1].kind == TokenKind::Ident && text(i - 1) != "mut" || matches!(text(i - 1), "let" | "var"))).map(text));
                own.remove(name.text(src));
                if !generic(m) {
                    for i in all.filter(|i| toks[*i].span.lo != name.lo && !own.contains(text(*i))) {
                        out.extend(bare(i, false).map(|t| (toks[i].span.lo as usize, toks[i].span.hi as usize, t)));
                    }
                    continue;
                }
                let fixed = is_static(modifiers);
                made.push_str(" public static");
                let mut open = false;
                for i in all {
                    let t = text(i);
                    let word = match t {
                        "public" | "private" | "protected" | "internal" | "static" if toks[i].span.lo < name.lo => continue,
                        "this" => "__self".to_string(),
                        "Self" => en.to_string(),
                        _ if toks[i].span.lo != name.lo && !own.contains(t) => bare(i, true).unwrap_or(t.to_string()),
                        _ => t.to_string(),
                    };
                    // (A space only where one was: `>>` and `> >` differ.)
                    if i > 0 && toks[i - 1].span.hi < toks[i].span.lo || made.ends_with("static") {
                        made.push(' ');
                    }
                    made.push_str(&word);
                    if !open && !fixed && t == "(" && toks[i].span.lo > name.lo {
                        open = true;
                        made.push_str(&format!("this {en} __self{}", if params.is_empty() { "" } else { ", " }));
                    }
                }
                let lines = "\n".repeat(span.text(src).matches('\n').count());
                out.push((span.lo as usize, span.hi as usize, lines));
            }
            if !made.is_empty() {
                let at = td.span.hi as usize;
                out.push((at, at, format!(" static class {} {{{made} }}", class_of(td, src))));
            }
        });
        out.sort_by_key(|e| e.0);
    }
    out
}
