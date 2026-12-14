//! N36: a program's own types named like the corlib's (`class Pool`,
//! `struct List<T>`, `enum Type`), in the source pre-passes.
//!
//! NewBF finds types by simple name, and its corlib is in the top level, so
//! such a type used to take the corlib's place (or give way to it) for the
//! corlib's own code too. Here the program's type gets a name of its own,
//! `Pool__nbuser1`, at its declaration and wherever the program's files mean
//! it. Every other use, in the corlib and in the compiler (`String` for a
//! literal, `Range` for `0..<n`), stays on the corlib's type. The marker is
//! taken out of everything a program or its author sees (type names,
//! `nameof`, diagnostics): [`newbf_ir::user_name`].
//!
//! Which type a name means is decided as upstream does: a type nested in an
//! enclosing type (or in one it derives from), then one of the enclosing
//! namespaces, then one of a `using`, then the top level; `NsA.Pool` and
//! `Outer.Pool` say it outright and `System.Pool` is the corlib's. Names of
//! members, variables and enum cases are left alone, and so is `Pool.x`
//! inside a type with a member `Pool`, unless `x` is a static of the type.
//!
//! N40: so are two generic types of the program's own that share a name.
//!
//! Types that are not generic and are nested or in a namespace need none of
//! this: scope.rs tells those apart.

use crate::fxmap::{HashMap, HashSet};

use newbf_ir::USER_MARK;
use newbf_lexer::{FileId, Keyword, Token, TokenKind, lex};
use newbf_parser::{CompUnit, Item, Member, Modifier, Type, TypeDecl, TypeKind, parse_file};

use crate::const_type::{each_type, generic_args};

/// Names the compiler itself gives a meaning, beside the corlib's types.
const BUILT_IN: [&str; 1] = ["ValueType"];

struct Decl {
    name: String,
    arity: usize,
    ns: String,
    /// The type it is nested in: its name.
    outer: Option<String>,
    file: usize,
    /// The enclosing type's text.
    within: (usize, usize),
    /// `None`: scope.rs tells it apart, its name stays.
    new_name: Option<String>,
    statics: HashSet<String>,
}

/// The program's files as they are to be read; empty when no type of theirs
/// is named like one of the corlib's.
pub(crate) fn rename(prelude: &[CompUnit], prelude_src: &[(&str, &str)], files: &[(&str, &CompUnit, FileId)]) -> Vec<Option<(String, CompUnit)>> {
    let mut decls: Vec<Decl> = Vec::new();
    for (fi, (src, unit, _)) in files.iter().enumerate() {
        collect(&unit.items, "", src, fi, &mut decls);
    }
    let dotted = files.iter().any(|(src, _, _)| says_system(src));
    if decls.is_empty() && !dotted {
        return Vec::new();
    }
    let mut corlib: HashSet<String> = BUILT_IN.iter().map(|s| s.to_string()).collect();
    for (unit, (_, src)) in prelude.iter().zip(prelude_src) {
        names(&unit.items, src, &mut corlib);
    }
    // N40: two generic types of one name, in two namespaces or two types.
    let mut seen: HashMap<(&str, usize), (&str, Option<&str>)> = HashMap::default();
    let mut twice: HashSet<String> = HashSet::default();
    for d in decls.iter().filter(|d| d.arity > 0) {
        let place = (d.ns.as_str(), d.outer.as_deref());
        if *seen.entry((&d.name, d.arity)).or_insert(place) != place {
            twice.insert(d.name.clone());
        }
    }
    decls.retain(|d| twice.contains(&d.name) || corlib.contains(&d.name) && d.ns != "System" && !d.ns.starts_with("System."));
    let mut n = 0;
    for d in &mut decls {
        if d.arity == 0 && !corlib.contains(&d.name) {
            continue;
        }
        if d.arity > 0 || (d.ns.is_empty() && d.outer.is_none()) {
            n += 1;
            d.new_name = Some(format!("{}{USER_MARK}{n}", d.name));
        }
    }
    if n == 0 && !dotted {
        return Vec::new();
    }
    files
        .iter()
        .enumerate()
        .map(|(fi, (src, unit, id))| {
            let mut edits = file_edits(fi, src, unit, &decls);
            if says_system(src) {
                system_edits(src, &corlib, &mut edits);
            }
            if edits.is_empty() {
                return None;
            }
            let text = crate::const_type::apply(src, edits);
            let unit = parse_file(&text, *id).0;
            Some((text, unit))
        })
        .collect()
}

/// N41: `global::Pool` is the top level's `Pool` where another is nearer: that
/// type gets a name of its own everywhere it is meant, and the word goes (the
/// parser does not keep it). Nothing is done where no other has the name.
pub(crate) fn rooted_edits(files: &[(&str, &CompUnit)]) -> Vec<Vec<(usize, usize, String)>> {
    let none = || files.iter().map(|_| Vec::new()).collect();
    let mut said: HashSet<&str> = HashSet::default();
    for (src, _) in files {
        for (i, w) in src.match_indices("global::") {
            let rest = src[i + w.len()..].trim_start();
            said.insert(&rest[..rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len())]);
        }
    }
    if said.is_empty() {
        return none();
    }
    let mut decls: Vec<Decl> = Vec::new();
    for (fi, (src, unit)) in files.iter().enumerate() {
        collect(&unit.items, "", src, fi, &mut decls);
    }
    decls.retain(|d| said.contains(d.name.as_str()));
    let nearer: HashSet<(String, usize)> =
        decls.iter().filter(|d| !d.ns.is_empty() || d.outer.is_some()).map(|d| (d.name.clone(), d.arity)).collect();
    let mut n = 0;
    for d in &mut decls {
        if d.ns.is_empty() && d.outer.is_none() && nearer.contains(&(d.name.clone(), d.arity)) {
            n += 1;
            d.new_name = Some(format!("{}{USER_MARK}9{n}", d.name));
        }
    }
    if n == 0 {
        return none();
    }
    files.iter().enumerate().map(|(fi, (src, unit))| file_edits(fi, src, unit, &decls)).collect()
}

/// N43: upstream's every object, number, enum and struct with a hash is an
/// `IHashable`, and what can be asked of one an `Object` does: where it is the
/// type of something (and not a base, or in a `where`), it is an `Object`.
pub(crate) fn hashable_edits(files: &[(&str, &CompUnit)], out: &mut [Vec<(usize, usize, String)>]) {
    const NAME: &str = "IHashable";
    if !files.iter().any(|(src, _)| src.contains(NAME)) || files.iter().any(|(src, _)| src.contains("interface IHashable")) {
        return;
    }
    for ((src, _), out) in files.iter().zip(out) {
        let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
        let text = |i: usize| toks.get(i).map_or("", |t| t.span.text(src));
        for i in 0..toks.len() {
            if toks[i].kind != TokenKind::Ident || text(i) != NAME {
                continue;
            }
            let (before, after) = (text(i.wrapping_sub(1)), text(i + 1));
            let name = after != "where" && after.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '@');
            if matches!(before, "<" | "as" | "is" | "ref") || matches!(after, ">" | ")" | "[" | "*" | "?") || name {
                out.push((toks[i].span.lo as usize, toks[i].span.hi as usize, "Object".into()));
            }
        }
        out.sort_by_key(|e| e.0);
    }
}

/// Whether `src` names something through `System.` outside a `using` or
/// `namespace`.
fn says_system(src: &str) -> bool {
    src.match_indices("System.").any(|(i, _)| {
        let before = src[..i].trim_end();
        !before.ends_with("using") && !before.ends_with("namespace")
    })
}

/// `System.Collections.List<int>` is the corlib's `List<int>`: the corlib is
/// in the top level, and a type of the program's called `List` is renamed.
fn system_edits(src: &str, corlib: &HashSet<String>, out: &mut Vec<(usize, usize, String)>) {
    let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    let text = |i: usize| toks.get(i).map_or("", |t| t.span.text(src));
    for i in 0..toks.len() {
        if text(i) != "System"
            || toks[i].kind != TokenKind::Ident
            || (i > 0 && (toks[i - 1].kind == TokenKind::Dot || matches!(text(i - 1), "using" | "namespace" | "static")))
        {
            continue;
        }
        let mut k = i;
        while text(k + 1) == "." && toks[k + 2].kind == TokenKind::Ident {
            k += 2;
            if corlib.contains(text(k)) {
                out.push((toks[i].span.lo as usize, toks[k].span.lo as usize, String::new()));
                break;
            }
        }
    }
}

/// Where a top-level delegate or alias has its name.
fn type_names(items: &[Item], out: &mut HashSet<usize>) {
    for it in items {
        match it {
            Item::Namespace { body: Some(b), .. } => type_names(b, out),
            Item::Delegate { name, .. } | Item::TypeAlias { name, .. } => {
                out.insert(name.lo as usize);
            }
            _ => {}
        }
    }
}

fn names(items: &[Item], src: &str, out: &mut HashSet<String>) {
    for it in items {
        match it {
            Item::Namespace { body: Some(b), .. } => names(b, src, out),
            Item::Type(td) if td.kind != TypeKind::Extension => {
                out.insert(td.name.text(src).to_string());
            }
            Item::Delegate { name, .. } | Item::TypeAlias { name, .. } => {
                out.insert(name.text(src).to_string());
            }
            _ => {}
        }
    }
}

fn ns_name(t: &Type, src: &str) -> String {
    t.span().text(src).chars().filter(|c| !c.is_whitespace()).collect()
}

fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else { format!("{a}.{b}") }
}

fn collect(items: &[Item], ns: &str, src: &str, fi: usize, out: &mut Vec<Decl>) {
    let mut ns = ns.to_string();
    let plain = |name: &str, arity: usize, ns: &str| Decl {
        name: name.to_string(),
        arity,
        ns: ns.to_string(),
        outer: None,
        file: fi,
        within: (0, usize::MAX),
        new_name: None,
        statics: HashSet::default(),
    };
    for it in items {
        match it {
            Item::Namespace { path, body: Some(b), .. } => collect(b, &join(&ns, &ns_name(path, src)), src, fi, out),
            Item::Namespace { path, body: None, .. } => ns = join(&ns, &ns_name(path, src)),
            Item::Type(td) => collect_type(td, None, &ns, src, fi, out),
            Item::Delegate { name, generic_params, .. } | Item::TypeAlias { name, generic_params, .. } => {
                out.push(plain(name.text(src), generic_params.len(), &ns));
            }
            _ => {}
        }
    }
}

fn collect_type(td: &TypeDecl, outer: Option<&TypeDecl>, ns: &str, src: &str, fi: usize, out: &mut Vec<Decl>) {
    if td.kind != TypeKind::Extension {
        let is_static = |m: &[(Modifier, newbf_lexer::Span)]| m.iter().any(|(m, _)| *m == Modifier::Static);
        let mut statics = HashSet::default();
        for m in &td.members {
            match m {
                Member::Field { modifiers, name, .. } if is_static(modifiers) || modifiers.iter().any(|(m, _)| *m == Modifier::Const) => {
                    statics.insert(name.text(src).to_string());
                }
                Member::Property { modifiers, name, .. } | Member::Method { modifiers, name, .. } if is_static(modifiers) => {
                    statics.insert(name.text(src).to_string());
                }
                Member::EnumCase { name, .. } => {
                    statics.insert(name.text(src).to_string());
                }
                Member::Nested(n) => {
                    statics.insert(n.name.text(src).to_string());
                }
                _ => {}
            }
        }
        out.push(Decl {
            name: td.name.text(src).to_string(),
            arity: td.generic_params.len(),
            ns: ns.to_string(),
            outer: outer.map(|o| o.name.text(src).to_string()),
            file: fi,
            within: outer.map_or((0, usize::MAX), |o| (o.span.lo as usize, o.span.hi as usize)),
            new_name: None,
            statics,
        });
    }
    for m in &td.members {
        if let Member::Nested(n) = m {
            collect_type(n, Some(td), ns, src, fi, out);
        }
    }
}

/// A namespace's text in a file, and its `using`s.
fn regions(items: &[Item], ns: &str, hi: usize, src: &str, spaces: &mut Vec<(usize, usize, String)>, usings: &mut Vec<(usize, usize, String)>) {
    let mut ns = ns.to_string();
    for it in items {
        match it {
            Item::Namespace { span, path, body: Some(b), .. } => {
                let inner = join(&ns, &ns_name(path, src));
                spaces.push((span.lo as usize, span.hi as usize, inner.clone()));
                regions(b, &inner, span.hi as usize, src, spaces, usings);
            }
            Item::Namespace { span, path, body: None, .. } => {
                ns = join(&ns, &ns_name(path, src));
                spaces.push((span.lo as usize, hi, ns.clone()));
            }
            Item::Using { is_static: false, alias: None, target, span, .. } => {
                usings.push((span.lo as usize, hi, ns_name(target, src)));
            }
            _ => {}
        }
    }
}

struct File<'a> {
    src: &'a str,
    fi: usize,
    decls: &'a [Decl],
    /// (from, to, namespace), an inner one after its outer ones.
    spaces: Vec<(usize, usize, String)>,
    usings: Vec<(usize, usize, String)>,
    /// (from, to, base names) of each type.
    types: Vec<(usize, usize, Vec<String>)>,
    /// Type name → its bases' names.
    bases: &'a HashMap<String, Vec<String>>,
}

impl File<'_> {
    fn derives(&self, names: &[String], from: &str, depth: u32) -> bool {
        depth < 16
            && names.iter().any(|n| n == from || self.bases.get(n).is_some_and(|b| self.derives(b, from, depth + 1)))
    }

    /// The program's type `name` (with `arity` arguments, if it is known)
    /// means at `at`.
    fn choose(&self, name: &str, arity: usize, qual: Option<&str>, at: usize) -> Option<&Decl> {
        let mut fits: Vec<&Decl> = self.decls.iter().filter(|d| d.name == name && d.arity == arity).collect();
        if fits.is_empty() && arity == 0 {
            // `Option.Some(1)`, `nameof(List)`.
            fits = self.decls.iter().filter(|d| d.name == name).collect();
        }
        if qual == Some("global::") {
            return fits.into_iter().find(|d| d.ns.is_empty() && d.outer.is_none());
        }
        if let Some(q) = qual {
            return fits.into_iter().find(|d| match &d.outer {
                Some(o) => o == q,
                None => !d.ns.is_empty() && d.ns.rsplit('.').next() == Some(q),
            });
        }
        fits.into_iter()
            .filter_map(|d| {
                let rank = if let Some(o) = &d.outer {
                    if d.file == self.fi && d.within.0 <= at && at < d.within.1 {
                        1_000_000 + d.within.0
                    } else if self.types.iter().any(|(lo, hi, b)| *lo <= at && at < *hi && self.derives(b, o, 0)) {
                        900_000
                    } else {
                        return None;
                    }
                } else if d.ns.is_empty() {
                    1
                } else if self.spaces.iter().any(|(lo, hi, n)| *lo <= at && at < *hi && (*n == d.ns || n.starts_with(&format!("{}.", d.ns)))) {
                    1000 + d.ns.len()
                } else if self.usings.iter().any(|(lo, hi, n)| *lo <= at && at < *hi && *n == d.ns) {
                    100
                } else {
                    return None;
                };
                Some((rank, d))
            })
            .max_by_key(|(r, _)| *r)
            .map(|(_, d)| d)
    }
}

fn base_names(td: &TypeDecl, src: &str) -> Vec<String> {
    td.bases
        .iter()
        .filter_map(|b| match b {
            Type::Path { segments, .. } => segments.last().map(|s| s.name.text(src).to_string()),
            _ => None,
        })
        .collect()
}

fn file_edits(fi: usize, src: &str, unit: &CompUnit, decls: &[Decl]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    if !decls.iter().any(|d| d.new_name.is_some() && src.contains(&d.name)) {
        return out;
    }
    let mut bases: HashMap<String, Vec<String>> = HashMap::default();
    let mut types = Vec::new();
    let mut enums: Vec<(usize, usize)> = Vec::new();
    each_type(&unit.items, &mut |td| {
        let b = base_names(td, src);
        types.push((td.span.lo as usize, td.span.hi as usize, b.clone()));
        bases.entry(td.name.text(src).to_string()).or_default().extend(b);
        if td.kind == TypeKind::Enum {
            enums.push((td.name.hi as usize, td.span.hi as usize));
        }
    });
    let (mut spaces, mut usings) = (Vec::new(), Vec::new());
    regions(&unit.items, "", src.len(), src, &mut spaces, &mut usings);
    let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    let f = File { src, fi, decls, spaces, usings, types, bases: &bases };
    use TokenKind as K;
    let is_name = |t: &Token| t.kind == K::Ident && decls.iter().any(|d| d.name == t.span.text(src));
    let kind = |i: usize| toks.get(i).map_or(K::Eof, |t| t.kind);
    // `Pool mPool`, `Pool Pool;`, `void Pool()`: the name of something.
    let mut declared: HashSet<usize> = HashSet::default();
    each_type(&unit.items, &mut |td| {
        declared.insert(td.name.lo as usize);
    });
    type_names(&unit.items, &mut declared);
    let names_a_thing = |i: usize| {
        if toks.get(i).is_some_and(|t| declared.contains(&(t.span.lo as usize))) {
            return false;
        }
        let after_type = i > 0
            && matches!(
                kind(i - 1),
                K::Ident | K::Gt | K::Shr | K::Star | K::Question | K::RBracket | K::Keyword(Keyword::Var | Keyword::Let)
            );
        (after_type
            && matches!(
                kind(i + 1),
                K::Semicolon | K::Assign | K::LBrace | K::Comma | K::RParen | K::FatArrow | K::LParen | K::Colon | K::Keyword(Keyword::In)
            )
            && !(kind(i - 1) == K::RBracket && kind(i + 1) == K::LBrace))
            || (matches!(kind(i + 1), K::Assign | K::Colon)
                && !matches!(
                    kind(i.wrapping_sub(1)),
                    K::Keyword(
                        Keyword::Class | Keyword::Struct | Keyword::Interface | Keyword::Enum | Keyword::Extension | Keyword::TypeAlias
                    )
                ))
    };
    // Where a member or a variable has the name: the text of its type.
    let mut shadows: Vec<(&str, usize, usize)> = Vec::new();
    for i in (0..toks.len()).filter(|&i| is_name(&toks[i])) {
        if names_a_thing(i) {
            let at = toks[i].span.lo as usize;
            let (lo, hi) = f.types.iter().filter(|t| t.0 <= at && at < t.1).map(|t| (t.0, t.1)).max().unwrap_or((0, 0));
            shadows.push((toks[i].span.text(src), lo, hi));
        }
    }
    let enum_depth = enum_body_tokens(&toks, &enums);
    for (i, t) in toks.iter().enumerate() {
        if t.kind == K::InterpStr {
            interpolations(t, &f, &shadows, &mut out);
            continue;
        }
        if !is_name(t) {
            continue;
        }
        let at = t.span.lo as usize;
        let word = t.span.text(src);
        let prev = if i > 0 { kind(i - 1) } else { K::Eof };
        if names_a_thing(i) {
            continue;
        }
        // An enum's case.
        if enum_depth.contains(&i)
            && matches!(prev, K::LBrace | K::Comma | K::RBracket | K::Keyword(Keyword::Case))
            && matches!(kind(i + 1), K::Comma | K::RBrace | K::Assign | K::LParen | K::Semicolon)
        {
            continue;
        }
        let qual = match prev {
            K::Dot if i > 1 => Some(match kind(i - 2) {
                K::Ident => toks[i - 2].span.text(src),
                // `Outer<int>.List<T>`.
                K::Gt => before_args(&toks, i - 2).map_or("", |k| toks[k].span.text(src)),
                _ => "",
            }),
            K::Dot | K::QuestionDot | K::DotDot => continue,
            K::ColonColon if i > 1 && toks[i - 2].span.text(src) == "global" => Some("global::"),
            _ => None,
        };
        let arity = if kind(i + 1) == K::Lt { generic_args(&toks, i + 1).map_or(0, |(a, _)| a.len()) } else { 0 };
        let Some(d) = f.choose(word, arity, qual, at) else { continue };
        let Some(new) = &d.new_name else { continue };
        if qual.is_none() && shadowed(&shadows, word, at) {
            let value = match kind(i + 1) {
                K::Dot => !(i + 2 < toks.len() && d.statics.contains(toks[i + 2].span.text(src))),
                K::Ident | K::Lt | K::Star | K::Question | K::Keyword(_) => false,
                K::LBracket => kind(i + 2) != K::RBracket,
                _ => !matches!(
                    prev,
                    K::Colon
                        | K::Lt
                        | K::Keyword(
                            Keyword::New
                                | Keyword::Scope
                                | Keyword::Is
                                | Keyword::As
                                | Keyword::Class
                                | Keyword::Struct
                                | Keyword::Interface
                                | Keyword::Enum
                                | Keyword::Extension
                                | Keyword::Append
                                | Keyword::Box
                        )
                ) && !(prev == K::LParen && kind(i.wrapping_sub(2)) == K::Keyword(Keyword::TypeOf)),
            };
            if value {
                continue;
            }
        }
        // (The new name is the only one: `A.Box<int>` is it without the `A.`.)
        let mut from = i;
        while d.arity > 0 && from > 1 && kind(from - 1) == K::Dot && kind(from - 2) == K::Ident {
            from -= 2;
        }
        let whole = from == 0 || !matches!(kind(from - 1), K::Dot | K::QuestionDot | K::DotDot);
        let at = if whole { toks[from].span.lo as usize } else { at };
        out.push((at, t.span.hi as usize, new.clone()));
    }
    noted(&f, &mut out);
    out
}

/// N43: the types that the checks have put in the source, `(/*:Pool*/x)`.
fn noted(f: &File, out: &mut Vec<(usize, usize, String)>) {
    let n = out.len();
    for (i, open) in f.src.match_indices(crate::check::NOTE) {
        let lo = i + open.len();
        let Some(len) = f.src[lo..].find("*/") else { continue };
        let text = &f.src[lo..lo + len];
        if !f.decls.iter().any(|d| text.contains(&d.name)) {
            continue;
        }
        let toks: Vec<Token> = lex(text, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
        for (k, t) in toks.iter().enumerate().filter(|(_, t)| t.kind == TokenKind::Ident) {
            let word = t.span.text(text);
            let qual = (k > 1 && toks[k - 1].kind == TokenKind::Dot).then(|| toks[k - 2].span.text(text));
            let arity = match toks.get(k + 1) {
                Some(t) if t.kind == TokenKind::Lt => generic_args(&toks, k + 1).map_or(0, |(a, _)| a.len()),
                _ => 0,
            };
            if let Some(new) = f.choose(word, arity, qual, i).and_then(|d| d.new_name.as_ref()) {
                out.push((lo + t.span.lo as usize, lo + t.span.hi as usize, new.clone()));
            }
        }
    }
    if out.len() > n {
        out.sort_by_key(|e| e.0);
    }
}

fn shadowed(shadows: &[(&str, usize, usize)], word: &str, at: usize) -> bool {
    shadows.iter().any(|(w, lo, hi)| *w == word && *lo <= at && at < *hi)
}

/// The token before the `<…>` whose `>` is `toks[end]`.
fn before_args(toks: &[Token], end: usize) -> Option<usize> {
    let mut depth = 0;
    for k in (0..=end).rev() {
        match toks[k].kind {
            TokenKind::Gt => depth += 1,
            TokenKind::Shr => depth += 2,
            TokenKind::Lt => {
                depth -= 1;
                if depth == 0 {
                    return k.checked_sub(1);
                }
            }
            _ => {}
        }
    }
    None
}

/// The tokens directly in the braces of an `enum`.
fn enum_body_tokens(toks: &[Token], enums: &[(usize, usize)]) -> HashSet<usize> {
    let mut out = HashSet::default();
    for &(lo, hi) in enums {
        let mut depth = 0;
        for (i, t) in toks.iter().enumerate().filter(|(_, t)| lo <= t.span.lo as usize && (t.span.hi as usize) <= hi) {
            match t.kind {
                TokenKind::LBrace | TokenKind::LParen => depth += 1,
                TokenKind::RBrace | TokenKind::RParen => depth -= 1,
                _ if depth == 1 => {
                    out.insert(i);
                }
                _ => {}
            }
        }
    }
    out
}

/// The expressions in an interpolated string.
fn interpolations(t: &Token, f: &File, shadows: &[(&str, usize, usize)], out: &mut Vec<(usize, usize, String)>) {
    let base = t.span.lo as usize;
    let text = t.span.text(f.src);
    let b = text.as_bytes();
    let word = |c: u8| c == b'_' || c.is_ascii_alphanumeric() || c >= 0x80;
    let mut depth = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' if depth == 0 && b.get(i + 1) == Some(&b'{') => i += 1,
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            c if depth > 0 && word(c) => {
                let s = i;
                while i < b.len() && word(b[i]) {
                    i += 1;
                }
                let w = &text[s..i];
                let before = text[..s].trim_end().as_bytes().last().copied();
                let after = text[i..].trim_start();
                if before != Some(b'.')
                    && !(w.as_bytes()[0].is_ascii_digit())
                    && let Some(d) = f.choose(w, 0, None, base + s)
                    && let Some(new) = &d.new_name
                    && (!shadowed(shadows, w, base + s)
                        || after.strip_prefix('.').is_some_and(|r| {
                            let e = r.bytes().position(|c| !word(c)).unwrap_or(r.len());
                            d.statics.contains(&r[..e])
                        }))
                {
                    out.push((base + s, base + i, new.clone()));
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use newbf_lexer::FileId;
    use newbf_parser::parse_file;

    use crate::{SourceFile, analyze, lower_program};

    /// A diagnostic names the type as the program does, and a name the
    /// corlib has too is the program's.
    #[test]
    fn a_diagnostic_names_the_type_as_written() {
        let src = "using System; class Pool { public int mA; } class Program { public static int32 Main() { let p = scope Pool(); p.Nope(); return (int32)p.mA; } }";
        let (unit, _) = parse_file(src, FileId(0));
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "a.bf" }];
        let m = lower_program(&files, &analyze(&files));
        assert_eq!(m.diagnostics.len(), 1, "{:?}", m.diagnostics);
        assert!(!m.diagnostics[0].contains(newbf_ir::USER_MARK), "{:?}", m.diagnostics);
        assert!(m.structs.iter().any(|s| s.name == "Pool"), "the corlib's own Pool is still there");
    }

    /// N40: a generic used with an enum and with its number is two functions.
    #[test]
    fn an_enum_and_its_number_are_two_type_arguments() {
        let src = "using System; enum E { A } class Program { static bool Is<T>(Object o) => o is T; public static int32 Main() { return Is<E>(E.A) && !Is<int8>(E.A) ? 0 : 1; } }";
        let (unit, _) = parse_file(src, FileId(0));
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "a.bf" }];
        let m = lower_program(&files, &analyze(&files));
        assert!(m.diagnostics.is_empty(), "{:?}", m.diagnostics);
    }

    /// N36: what cannot be boxed, or tested in an `Object`, is an error; so
    /// is a lambda whose `ref` parameters are not known.
    #[test]
    fn what_is_not_known_is_an_error() {
        for (body, want) in [
            ("static Object F(int i) => i; public static int32 Main() { return F(1) == null ? 1 : 0; }", "boxed for this method only"),
            ("static Object F(int i) { return i; } public static int32 Main() { return F(1) == null ? 1 : 0; }", "boxed for this method only"),
            ("public static int32 Main() { int[] p = scope int[2]; Object o = p; return o == null ? 1 : 0; }", "cannot box a pointer"),
            ("public static int32 Main() { Object o = 1; return o is int[] ? 1 : 0; }", "cannot test an `Object`"),
            ("struct P { public int x; } class C { public P Pos { get; set; } } public static int32 Main() { let c = scope C(); c.Pos.x = 4; return 0; }", "returned by value"),
            ("class C { } public static int32 Main() { C c = scope C(); String s = c; return s == null ? 1 : 0; }", "cannot convert `Program.C` to `String`"),
            ("public static int32 Main() { String s = 4; return s == null ? 1 : 0; }", "cannot convert `int` to `String`"),
            ("public static int32 Main() { if (Nothing.Get<int>(1) case .Ok) return 1; return 0; }", "cannot resolve"),
            ("class H { public delegate void(ref int a) mA ~ delete _; public delegate void(ref float a) mB ~ delete _; } public static int32 Main() { let h = scope H(); h.mA = new (x) => { x += 1; }; return 0; }", "cannot tell whether a parameter of this lambda"),
        ] {
            let src = format!("using System; class Program {{ {body} }}");
            let (unit, _) = parse_file(&src, FileId(0));
            let files = [SourceFile { file: FileId(0), src: &src, unit: &unit, name: "a.bf" }];
            let m = lower_program(&files, &analyze(&files));
            assert!(m.diagnostics.iter().any(|d| d.contains(want)), "{body}: {:?}", m.diagnostics);
        }
    }
}
