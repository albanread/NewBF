//! What may stand where a name is being written, and what a call takes whose
//! arguments are.
//!
//! The text has a name of its own at that place, which nothing is called; the
//! checker comes to it as to any other, and where it does it knows what is
//! before it, what is wanted, and which names there are.

use newbf_lexer::Span;
use newbf_parser::{Expr, Item as Decls, Member, Modifier, Param, ParamModifier, Stmt, Type, TypeKind};

use super::text::comment_before;
use super::{Log, Program, Told, What, named_member};
use crate::check::conv::{Tri, Val};
use crate::check::infer::{Cand, Checker};
use crate::check::ty::{DeclKind, Index, Mem, Place, Prim, Ty, has, modifiers};
use crate::fxmap::HashMap;

/// What may be written at a place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Item {
    pub label: String,
    pub what: What,
    /// Its type, or what it takes and gives.
    pub detail: String,
    pub comment: String,
    /// How far from here it is declared: 0 is in this method.
    pub far: u8,
}

/// The methods that a call may mean.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Calls {
    pub all: Vec<Sig>,
    /// The one that is meant, if that is known.
    pub meant: Option<usize>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Sig {
    pub text: String,
    /// Where in the text each parameter is, and its name.
    pub params: Vec<(usize, usize, String)>,
    /// The last takes any number of arguments.
    pub any: bool,
    pub comment: String,
}

#[derive(Default)]
pub(super) struct Found {
    sure: Option<u8>,
    items: Vec<Item>,
    /// The name is a new one.
    new: bool,
}

impl Found {
    pub(super) fn nothing(&mut self) {
        self.new = true;
    }
}

thread_local! {
    /// The names that match what is written so far.
    static KEEP: std::cell::RefCell<Option<Box<dyn Fn(&str) -> bool>>> = const { std::cell::RefCell::new(None) };
}

fn kept(n: &str) -> bool {
    KEEP.with(|k| k.borrow().as_ref().is_none_or(|k| k(n)))
}

impl<'t> Program<'t> {
    /// What may stand at the byte `at` of the own file `file`, where a name
    /// begins; those that `keep` takes. `None`: a new name is written there.
    /// `among`: it is in the braces of a type or of a namespace, or in none.
    pub fn complete(&self, file: usize, at: u32, among: bool, keep: impl Fn(&str) -> bool + 'static) -> Option<Vec<Item>> {
        let n = self.number(file);
        KEEP.with(|k| k.replace(Some(Box::new(keep))));
        let log = Log { caret: Some((n, at)), ..Log::default() };
        let out = self.around(n, at, log, |c| {
            let Some(log) = &c.ix.log else { return None };
            let found = log.offers.take();
            // (What begins a member is read as one that has a name.)
            let begins = among && begins(&self.own[file].src[..at as usize]).is_some();
            if found.sure.is_some() && !begins {
                return Some(found.items);
            }
            if found.new && !begins {
                return None;
            }
            // It stands where the checker does not come: after `using`, among
            // the members of a type, in what cannot be read.
            c.offers_outside(n as usize, at, &self.own[file].unit.items)
        });
        KEEP.with(|k| k.replace(None));
        out
    }

    /// The methods that are called where the parenthesis at the byte `paren`
    /// of the own file `file` opens.
    pub fn calls(&self, file: usize, paren: u32) -> Option<Calls> {
        let n = self.number(file);
        let log = Log { call: Some((n, paren)), ..Log::default() };
        self.around(n, paren, log, |c| {
            if c.ix.log.as_ref().is_some_and(|l| l.calls.borrow().is_none()) {
                // (In an attribute, or a base's arguments.)
                c.declared_in(n as usize, &self.own[file].unit.items);
            }
            c.ix.log.as_ref().and_then(|l| l.calls.take()).map(|c| c.1)
        })
    }
}

impl<'a> Index<'a> {
    fn offered(&self, sure: u8, items: impl FnOnce() -> Vec<Item>) {
        let Some(log) = &self.log else { return };
        if log.looking.get() || log.offers.borrow().sure.is_some_and(|s| s >= sure) {
            return;
        }
        log.looking.set(true);
        let items = items();
        log.looking.set(false);
        let mut found = log.offers.borrow_mut();
        found.sure = Some(sure);
        found.items = items;
    }

    /// Whether `s` of `file` is the name being written.
    pub(in crate::check) fn is_caret(&self, file: usize, s: &str) -> bool {
        let Some(log) = &self.log else { return false };
        let Some(c) = log.caret.filter(|_| !log.looking.get()) else { return false };
        c.0 as usize == file && self.at_of(file, s).is_some_and(|a| a.lo == c.1)
    }

    /// The last of `names` is being written where a type is wanted.
    pub(in crate::check) fn caret_type(&self, names: &[&str], at: &Place<'a>) {
        let Some((last, before)) = names.split_last() else { return };
        if !self.is_caret(at.file, last) {
            return;
        }
        self.offered(super::ASKED, || {
            if before.is_empty() {
                self.types_at(at, false)
            } else {
                self.in_path(before, at)
            }
        });
    }

    /// What `A.B.` may go on with: a namespace's types and those in it, or a
    /// type's own.
    pub(super) fn in_path(&self, before: &[&str], at: &Place<'a>) -> Vec<Item> {
        let mut out = self.in_space(&before.join("."), &at.ns, at);
        if let Some(Ty::Named(id, _)) = self.named_path(before, at) {
            out.extend(self.types_in(id, 1));
        }
        out
    }

    /// The types declared in the type `id` and its bases.
    fn types_in(&self, id: usize, far: u8) -> Vec<Item> {
        let of = self.bases_deep(id);
        (0..self.decls.len())
            .filter(|&i| self.decls[i].outer.is_some_and(|o| of.contains(&o)) && kept(self.decls[i].name) && self.type_seen(i))
            .map(|i| self.type_item(i, far))
            .collect()
    }

    /// (A private type of another is not offered.)
    fn type_seen(&self, id: usize) -> bool {
        let d = &self.decls[id];
        let from = self.from.get();
        from == 0 || crate::projects::sees(from, self.files[d.file].project)
    }

    fn type_item(&self, id: usize, far: u8) -> Item {
        let d = &self.decls[id];
        let args: Vec<Ty> = d.gps.iter().map(|g| Ty::Param((*g).into())).collect();
        let t = self.told_type(id, &args);
        Item { label: d.name.to_string(), what: self.what_of(d), detail: t.text, comment: t.comment, far }
    }

    /// The types and namespaces in the namespace `ns`, named from `around`.
    fn in_space(&self, ns: &str, around: &str, at: &Place<'a>) -> Vec<Item> {
        let mut full = vec![ns.to_string()];
        let mut up = around;
        while !up.is_empty() {
            full.push(if ns.is_empty() { up.to_string() } else { format!("{up}.{ns}") });
            up = up.rfind('.').map_or("", |i| &up[..i]);
        }
        let mut out: Vec<Item> = Vec::new();
        let mut spaces: Vec<String> = Vec::new();
        for (i, d) in self.decls.iter().enumerate() {
            if d.outer.is_some_and(|o| !self.decls[o].name.starts_with('{')) {
                continue;
            }
            for f in &full {
                if *d.ns == **f && !f.is_empty() && kept(d.name) && !d.name.starts_with('{') && self.type_seen(i) && d.file != usize::MAX {
                    out.push(self.type_item(i, 1));
                }
                let rest = if f.is_empty() { Some(&*d.ns) } else { d.ns.strip_prefix(f.as_str()).and_then(|r| r.strip_prefix('.')) };
                if let Some(r) = rest.filter(|r| !r.is_empty()) {
                    let n = r.split('.').next().unwrap_or(r);
                    if kept(n) && !spaces.iter().any(|s| s == n) {
                        spaces.push(n.to_string());
                    }
                }
            }
        }
        // (What this corlib keeps in the top level is upstream's `System`.)
        if ns == "System" {
            let top = |i: &usize| self.decls[*i].ns.is_empty() && self.decls[*i].outer.is_none() && !self.files[self.decls[*i].file].user;
            out.extend((0..self.decls.len()).filter(top).filter(|&i| self.shown(i) && kept(self.decls[i].name)).map(|i| self.type_item(i, 1)));
        }
        let _ = at;
        out.extend(spaces.into_iter().map(|n| Item { label: n.clone(), what: What::Namespace, detail: format!("namespace {n}"), comment: String::new(), far: 5 }));
        out
    }

    /// Whether the name is one for a program: the corlib has some of its own.
    fn shown(&self, id: usize) -> bool {
        let d = &self.decls[id];
        !d.name.starts_with('{') && !(d.name.starts_with('_') && !self.files[d.file].user)
    }

    /// The types that may be named at `at` as they are, the type parameters,
    /// and the namespaces.
    pub(super) fn types_at(&self, at: &Place<'a>, attributes: bool) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        let mut had: crate::fxmap::HashSet<&str> = Default::default();
        for (i, d) in self.decls.iter().enumerate() {
            let name = if attributes { d.name.strip_suffix("Attribute").unwrap_or(d.name) } else { d.name };
            if !kept(name) || !self.shown(i) || !self.type_seen(i) || had.contains(d.name) {
                continue;
            }
            let Some(id) = self.found(d.name, d.gps.len(), at).filter(|&f| f == i) else { continue };
            // (One that a `using` is missing for would be refused.)
            if self.out_of_sight(d.name, d.gps.len(), at).is_some() {
                continue;
            }
            if attributes && !self.bases_deep(id).iter().any(|&b| self.decls[b].name == "Attribute") {
                continue;
            }
            had.insert(d.name);
            let far = match (d.outer, self.files[d.file].user) {
                (Some(_), true) => 2,
                (_, true) => 3,
                _ => 4,
            };
            let mut it = self.type_item(id, far);
            it.label = name.to_string();
            out.push(it);
        }
        if attributes {
            return out;
        }
        let params = at.gps.iter().chain(self.chain(at.decl).flat_map(|i| self.decls[i].gps.iter()));
        let mut seen: Vec<&str> = Vec::new();
        for g in params {
            if kept(g) && !seen.contains(g) {
                seen.push(g);
                let t = self.told_type_param(g, at, None);
                out.push(Item { label: g.to_string(), what: What::TypeParam, detail: t.text, comment: String::new(), far: 1 });
            }
        }
        for p in ["bool", "int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64", "char8", "char16", "char32", "float", "double"] {
            if kept(p) {
                let of = Prim::of(p).map_or("", |p| p.struct_name());
                out.push(Item { label: p.into(), what: What::Prim, detail: format!("System.{of}"), comment: String::new(), far: 4 });
            }
        }
        out.extend(self.in_space("", "", at).into_iter().filter(|i| i.what == What::Namespace));
        out
    }

    fn member_item(&self, m: &Mem<'a>, name: &str, what: What, far: u8) -> Item {
        let t = self.told_member(m);
        let mut text = t.text.as_str();
        // (Who may use it, it says by being here.)
        loop {
            let word = text.split(' ').next().unwrap_or("");
            if matches!(word, "public" | "private" | "protected" | "internal" | "virtual" | "override" | "abstract" | "sealed" | "extern" | "static" | "readonly" | "new" | "inline" | "concrete" | "append") {
                text = text[word.len()..].trim_start();
            } else {
                break;
            }
        }
        Item { label: name.to_string(), what, detail: text.to_string(), comment: t.comment, far }
    }
}

fn words(out: &mut Vec<Item>, of: &[&str]) {
    for w in of.iter().filter(|w| kept(w)) {
        out.push(Item { label: w.to_string(), what: What::Keyword, detail: String::new(), comment: String::new(), far: 4 });
    }
}

/// Whether a declaration begins after `before`, or goes on: `public static |`.
fn begins(before: &str) -> Option<bool> {
    let mut before = before.trim_end();
    // (What is said of it before it.)
    while let Some(line) = before.rsplit('\n').next().filter(|l| l.trim_start().starts_with("//")) {
        before = before[..before.len() - line.len()].trim_end();
    }
    if before.is_empty() || before.ends_with([';', '{', '}', ']']) || before.ends_with("*/") {
        return Some(true);
    }
    let after = before.rfind(|c: char| !super::is_word(c)).map_or(before, |i| &before[i + 1..]);
    let goes_on = [
        "public", "private", "protected", "internal", "static", "abstract", "sealed", "virtual", "override", "readonly", "const", "extern", "append", "mut", "new",
    ];
    goes_on.contains(&after).then_some(false)
}

/// How a member is asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    /// `Type.`
    Type,
    /// `value.`
    Value,
    /// By its name alone, in a method that is `static`, or not.
    Static,
    Own,
}

impl<'a> Checker<'a, '_> {
    /// The members of `t` that can be named from here.
    fn members_of(&self, t: &Ty, from: From, through: &Ty, friend: bool, far: u8) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        let mut at: HashMap<&'a str, (usize, usize)> = HashMap::default();
        let mut todo = vec![t.clone()];
        let mut seen: Vec<usize> = Vec::new();
        let faces = matches!(t, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface));
        while let Some(t) = todo.pop() {
            let Ty::Named(id, args) = &t else { continue };
            if seen.contains(id) || seen.len() > 40 {
                continue;
            }
            seen.push(*id);
            let far = far + u8::from(seen.len() > 1 && far > 0);
            let mut names: Vec<&'a str> = Vec::new();
            for p in &self.ix.decls[*id].parts {
                let src = self.ix.src(p.file);
                let td: &'a newbf_parser::TypeDecl = p.td;
                for m in &td.members {
                    if let Some((s, _)) = named_member(m) {
                        let n = s.text(src);
                        if n.starts_with(super::is_word) && !matches!(m, Member::Constructor { .. }) && n != "this" && !n.starts_with("operator") && kept(n) && !names.contains(&n) {
                            names.push(n);
                        }
                    }
                }
            }
            for n in names {
                let mems = self.ix.own(*id, args, n);
                let can = |m: &&Mem<'a>| self.may_stand(m, from, through, friend);
                let fit: Vec<&Mem<'a>> = mems.iter().filter(can).collect();
                let Some(m) = fit.first() else { continue };
                let Some((_, what)) = named_member(m.m) else { continue };
                match at.get_mut(n) {
                    // (What a base has of the name is hidden, or more of it.)
                    Some((_, more)) => {
                        if what == What::Method {
                            *more += fit.iter().filter(|m| !has(modifiers(m.m), Modifier::Override) && !has(modifiers(m.m), Modifier::Virtual) && !has(modifiers(m.m), Modifier::Abstract)).count();
                        }
                    }
                    None => {
                        at.insert(n, (out.len(), fit.len() - 1));
                        out.push(self.ix.member_item(m, n, what, far));
                    }
                }
            }
            let map: Vec<(&str, Ty)> = self.ix.decls[*id].gps.iter().copied().zip(args.iter().cloned()).collect();
            if faces {
                todo.extend(self.ix.bases(*id).into_iter().flatten().map(|b| b.subst(&map)));
            } else if let Some(b) = self.ix.base_class(*id) {
                todo.push(b.subst(&map));
            } else if from == From::Value && seen.iter().all(|s| self.ix.decls[*s].name != "Object") {
                // (What every value has.)
                todo.push(self.ix.corlib_ty("Object"));
                if kept("GetType") && !at.contains_key("GetType") {
                    out.push(Item { label: "GetType".into(), what: What::Method, detail: "Type GetType()".into(), comment: String::new(), far: far + 1 });
                }
            }
        }
        for (i, more) in at.into_values().filter(|v| v.1 > 0) {
            out[i].detail += &format!(" (+{more})");
        }
        out
    }

    fn may_stand(&self, m: &Mem<'a>, from: From, through: &Ty, friend: bool) -> bool {
        if !friend && !self.can_use(m, through) {
            return false;
        }
        if matches!(m.m, Member::Method { explicit_iface: Some(_), .. } | Member::Property { explicit_iface: Some(_), .. }) {
            return false;
        }
        let case = matches!(m.m, Member::EnumCase { .. });
        let mods = modifiers(m.m);
        let fixed = case || has(mods, Modifier::Static) || has(mods, Modifier::Const) || matches!(named_member(m.m), Some((_, What::Delegate | What::Alias)));
        match from {
            From::Type | From::Static => fixed || matches!(m.m, Member::Mixin { .. }),
            From::Value => !fixed,
            From::Own => true,
        }
    }

    /// A name is written after `b.`.
    pub(in crate::check) fn caret_member(&mut self, b: &Val, base: &'a Expr, name: Span) {
        if !self.ix.is_caret(self.place.file, self.text(name)) {
            return;
        }
        let friend = self.is_friend(name);
        let known = !matches!(&b.ty, Ty::Unknown);
        let sure = if known { 2 } else { 0 } + u8::from(self.quiet == 0);
        let items = self.after_dot(b, base, friend);
        // (What is not known has nothing told of it.)
        if known || !items.is_empty() {
            self.ix.offered(sure, || items);
        } else {
            self.ix.offered(0, Vec::new);
        }
    }

    fn after_dot(&mut self, b: &Val, base: &'a Expr, friend: bool) -> Vec<Item> {
        let simple = |label: &str, what: What, detail: String| Item { label: label.into(), what, detail, comment: String::new(), far: 1 };
        match &b.ty {
            Ty::Unknown => {
                let mut path = Vec::new();
                if crate::check::ty::dotted(base, self.src, &mut path) && self.find_local(path[0]).is_none() && self.bare_member(path[0]).is_none() {
                    return self.ix.in_path(&path, &self.place);
                }
                Vec::new()
            }
            Ty::Meta(t) => {
                let on = match &**t {
                    Ty::Prim(p) => self.ix.corlib_ty(p.struct_name()),
                    Ty::Param(p) => {
                        let p = p.clone();
                        return self.of_param(&p, From::Type);
                    }
                    t => t.clone(),
                };
                let mut out = self.members_of(&on, From::Type, &on, friend, 1);
                if let Ty::Named(id, _) = &on {
                    out.extend(self.ix.types_in(*id, 1).into_iter().filter(|i| !out.iter().any(|o| o.label == i.label)).collect::<Vec<_>>());
                }
                // (A namespace may have the type's name.)
                let mut path = Vec::new();
                if crate::check::ty::dotted(base, self.src, &mut path) {
                    let more = self.ix.in_space(&path.join("."), &self.place.ns.clone(), &self.place);
                    out.extend(more.into_iter().filter(|i| !out.iter().any(|o| o.label == i.label)).collect::<Vec<_>>());
                }
                out
            }
            t => {
                let t = match t {
                    Ty::Ptr(of) if !matches!(**of, Ty::Ptr(_) | Ty::Void) => (**of).clone(),
                    t => t.clone(),
                };
                let through = if matches!(base, Expr::Base(_)) { Ty::Unknown } else { t.clone() };
                let mut out = match &t {
                    Ty::Named(..) => self.members_of(&t, From::Value, &through, friend, 1),
                    Ty::Prim(p) => {
                        let on = self.ix.corlib_ty(p.struct_name());
                        self.members_of(&on, From::Value, &on, friend, 1)
                    }
                    Ty::Nullable(of) => {
                        let mut all = vec![simple("HasValue", What::Property, "bool HasValue".into()), simple("Value", What::Property, format!("{} Value", self.ix.show(of)))];
                        if let Some(id) = self.ix.corlib("Nullable") {
                            let on = self.ix.named(id, vec![(**of).clone()]);
                            let more = self.members_of(&on, From::Value, &on, friend, 1);
                            all.extend(more.into_iter().filter(|i| !matches!(i.label.as_str(), "HasValue" | "Value")));
                        }
                        all
                    }
                    Ty::Array(of, _) | Ty::Sized(of, _) => {
                        let mut all = vec![simple("Count", What::Property, "int Count".into())];
                        if matches!(t, Ty::Array(..)) {
                            all.push(simple("Ptr", What::Property, format!("{}* Ptr", self.ix.show(of))));
                            all.push(simple("IsEmpty", What::Property, "bool IsEmpty".into()));
                        }
                        for (n, d) in [("CopyTo", "void CopyTo({}[] other)"), ("IndexOf", "int IndexOf({} value)"), ("Contains", "bool Contains({} value)"), ("SetAll", "void SetAll({} value)"), ("GetEnumerator", "Span<{}>.Enumerator GetEnumerator()")] {
                            all.push(simple(n, What::Method, d.replace("{}", &self.ix.show(of))));
                        }
                        all
                    }
                    Ty::Tuple(e) => e
                        .iter()
                        .enumerate()
                        .map(|(i, (n, t))| simple(n.as_deref().unwrap_or(&i.to_string()), What::Field, self.ix.show(t)))
                        .collect(),
                    Ty::Fn { .. } => vec![simple("Invoke", What::Method, self.ix.show(&t))],
                    Ty::Event(d) => {
                        let d = self.ix.show(d);
                        [("Add", format!("void Add({d} handler)")), ("Remove", format!("Result<void> Remove({d} handler)")), ("Invoke", d.clone()), ("Dispose", "void Dispose()".into())]
                            .into_iter()
                            .map(|(n, d)| simple(n, What::Method, d))
                            .collect()
                    }
                    Ty::Param(p) => self.of_param(&p.clone(), From::Value),
                    _ => Vec::new(),
                };
                out.retain(|i| kept(&i.label));
                let more = self.extensions_of(b, base);
                out.extend(more.into_iter().filter(|i| !out.iter().any(|o| o.label == i.label)).collect::<Vec<_>>());
                out
            }
        }
    }

    /// What the `where` clauses give a value of the type parameter `p`.
    fn of_param(&self, p: &str, from: From) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        for (k, file) in self.asked_of(p) {
            let t = self.ix.ty(k, &Place { file, ..self.place.clone() });
            if matches!(t, Ty::Named(..)) {
                let more = self.members_of(&t, from, &Ty::Unknown, false, 1);
                out.extend(more.into_iter().filter(|i| !out.iter().any(|o| o.label == i.label)).collect::<Vec<_>>());
            }
        }
        if out.is_empty() && from == From::Value {
            out = self.members_of(&self.ix.corlib_ty("Object"), from, &Ty::Unknown, false, 2);
        }
        out
    }

    /// The methods with a `this` parameter that a `v` can be.
    fn extensions_of(&mut self, v: &Val, base: &'a Expr) -> Vec<Item> {
        let _ = base;
        let mut out: Vec<Item> = Vec::new();
        for id in 0..self.ix.decls.len() {
            let d = &self.ix.decls[id];
            if !self.ix.files[d.file].user || d.td().is_none_or(|td| !has(&td.modifiers, Modifier::Static)) || !self.ix.type_seen(id) {
                continue;
            }
            for part in d.parts.clone() {
                let src = self.ix.src(part.file);
                let td: &'a newbf_parser::TypeDecl = part.td;
                for m in &td.members {
                    let Member::Method { name, params, return_ty, .. } = m else { continue };
                    let n = name.text(src);
                    let this = params.first().is_some_and(|p| matches!(p.modifier, Some((ParamModifier::This | ParamModifier::ThisRef, _))));
                    if !this || !kept(n) {
                        continue;
                    }
                    let mem = Mem { m, owner: id, part, map: Vec::new() };
                    if !self.can_use(&mem, &Ty::Unknown) {
                        continue;
                    }
                    let c = self.cand(mem.clone(), params, Some(return_ty), &[]);
                    let Some(to) = c.tys.first() else { continue };
                    let bound = self.ix.bound_by(to, &v.ty, &c.gps);
                    let open = c.gps.iter().any(|g| to.names(g));
                    let takes = if open {
                        // (`this List<T> l`, of a list; `this T x`, of all that `where` lets in.)
                        c.gps.iter().filter(|g| to.names(g)).all(|g| bound.iter().any(|(b, t)| b == g && !t.is_unknown())) && self.meets(&c, std::slice::from_ref(v)) != Tri::No
                    } else {
                        self.ix.converts(v, to, None) == Tri::Yes
                    };
                    if !takes {
                        continue;
                    }
                    match out.iter_mut().find(|i| i.label == n) {
                        Some(_) => {}
                        None => out.push(self.ix.member_item(&Mem { map: bound, ..mem }, n, What::Method, 2)),
                    }
                }
            }
        }
        out
    }

    /// `.` alone, where a `want` is wanted.
    pub(in crate::check) fn caret_dot(&mut self, name: Span, want: &Ty) {
        if !self.ix.is_caret(self.place.file, self.text(name)) {
            return;
        }
        let of = match want {
            Ty::Nullable(t) => (**t).clone(),
            Ty::Ptr(t) if matches!(**t, Ty::Named(..)) => (**t).clone(),
            Ty::Prim(p) => self.ix.corlib_ty(p.struct_name()),
            t => t.clone(),
        };
        let sure = if of.is_unknown() && !matches!(of, Ty::Named(..)) { 0 } else { 2 } + u8::from(self.quiet == 0);
        self.ix.offered(sure, || match &of {
            Ty::Named(id, args) => {
                let mut all = self.members_of(&of, From::Type, &of, false, 1);
                // (`return .Err(…)`, and `return .A;` of a `Result<Mode>`.)
                if self.ix.decls[*id].name == "Result"
                    && let Some(t @ Ty::Named(i, _)) = args.first()
                    && self.ix.decls[*i].is(TypeKind::Enum)
                {
                    let more = self.members_of(t, From::Type, t, false, 2);
                    all.extend(more.into_iter().filter(|i| i.what == What::Case));
                }
                // What is wanted is a `want`: a case is one, and so is a static
                // member that gives one.
                let name = self.ix.decls[*id].name;
                let gives = |i: &Item| i.detail.trim_start_matches("const ").split([' ', '<', '?']).next().unwrap_or("").to_string();
                // (Of another type, it may still lead to one: `.Shared.Own`.)
                all.retain(|i| i.what == What::Case || Prim::of(&gives(i)).is_none() && gives(i) != "void");
                for i in &mut all {
                    if i.what != What::Case && gives(i) != name {
                        i.far += 2;
                    }
                }
                all
            }
            _ => Vec::new(),
        });
    }

    /// A name is written by itself.
    pub(in crate::check) fn caret_name(&mut self, s: Span) {
        if !self.ix.is_caret(self.place.file, self.text(s)) {
            return;
        }
        self.ix.offered(2 + u8::from(self.quiet == 0), || {
            let mut all = self.names_here();
            let before = self.src[..s.lo as usize].trim_end();
            let first = before.ends_with([';', '{', '}', ')', ':']) || before.ends_with("else") || before.ends_with("do");
            words(&mut all, &["new", "scope", "true", "false", "null", "default", "sizeof", "typeof", "append", "delegate", "function"]);
            if !self.method.is_static {
                words(&mut all, &["this", "base"]);
            }
            if first {
                words(&mut all, &["if", "else", "for", "while", "do", "repeat", "switch", "case", "break", "continue", "return", "defer", "delete", "var", "let", "const", "using", "fallthrough", "readonly", "static", "mixin", "when"]);
            }
            all
        });
    }

    /// A field is named in `new T() { mField = 1 }`.
    pub(in crate::check) fn caret_entry(&mut self, s: Span, t: &Ty) {
        if !self.ix.is_caret(self.place.file, self.text(s)) {
            return;
        }
        self.ix.offered(3 + u8::from(self.quiet == 0), || {
            let mut all = self.members_of(t, From::Value, t, false, 1);
            all.retain(|i| matches!(i.what, What::Field | What::Property));
            for mut i in self.names_here() {
                i.far += 4;
                if !all.iter().any(|a| a.label == i.label) {
                    all.push(i);
                }
            }
            all
        });
    }

    /// The locals, the members of the types around, the types.
    fn names_here(&self) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        let mut had: crate::fxmap::HashSet<String> = Default::default();
        for l in self.locals.iter().rev() {
            if !l.name.starts_with(super::is_word) || l.name == "_" || !kept(l.name) || !had.insert(l.name.to_string()) {
                continue;
            }
            let at = self.ix.at_of(self.place.file, l.name);
            let kinds = self.ix.log.as_ref().map(|g| g.kinds.borrow());
            let what = at.and_then(|a| kinds.as_ref()?.get(&(a.file, a.lo)).copied()).unwrap_or(What::Param);
            let Told { text, .. } = self.told_local(l, what, at);
            out.push(Item { label: l.name.to_string(), what, detail: text, comment: String::new(), far: 0 });
        }
        for (k, id) in self.ix.chain(self.place.decl).enumerate() {
            let args: Vec<Ty> = self.ix.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
            let t = self.ix.named(id, args);
            let from = if k == 0 && !self.method.is_static { From::Own } else { From::Static };
            for i in self.members_of(&t, from, &t, false, 1 + k.min(1) as u8) {
                if had.insert(i.label.clone()) {
                    out.push(i);
                }
            }
        }
        let globals: Vec<usize> = self.ix.globals().collect();
        let statics = self.ix.statics(self.place.file);
        for t in globals.into_iter().map(|id| self.ix.named(id, Vec::new())).chain(statics) {
            for i in self.members_of(&t, From::Static, &t, false, 3) {
                if had.insert(i.label.clone()) {
                    out.push(i);
                }
            }
        }
        // (A type and a property may have one name: `Color Color`.)
        out.extend(self.ix.types_at(&self.place, false));
        out
    }

    /// What may stand where the checker does not read.
    fn offers_outside(&mut self, file: usize, at: u32, items: &'a [Decls]) -> Option<Vec<Item>> {
        self.src = self.ix.src(file);
        self.place = self.place_at(file, at, items, "");
        let before = self.src[..at as usize].trim_end();
        // `using System.Coll`
        let line = &self.src[..at as usize];
        let line = line[line.rfind([';', '\n', '{', '}']).map_or(0, |i| i + 1)..].trim();
        if let Some(path) = line.strip_prefix("using") {
            let path = path.trim_start().trim_start_matches("static ").trim_start_matches("internal ");
            let path = path.split('=').next_back().unwrap_or(path).trim();
            if path.is_empty() || path.ends_with('.') {
                let names: Vec<&str> = path.split('.').map(str::trim).filter(|p| !p.is_empty()).collect();
                let all = if names.is_empty() { self.ix.in_space("", "", &self.place) } else { self.ix.in_path(&names, &Place { file, ..Place::default() }) };
                let types = line.contains("static") || line.contains('=');
                return Some(all.into_iter().filter(|i| types || i.what == What::Namespace).collect());
            }
        }
        if before.ends_with('[') || before.ends_with(',') && before.rfind('[') > before.rfind(']') && before.rfind('[') > before.rfind([';', '{', '}', '(']) {
            let head = before[..before.rfind('[').unwrap_or(0)].trim_end();
            if head.is_empty() || head.ends_with([';', '{', '}', ']', '/']) || before.ends_with('[') && head.ends_with('\n') {
                return Some(self.ix.types_at(&self.place, true));
            }
        }
        // `A.B.` of what could not be read.
        if before.ends_with('.') {
            let words = before.rfind(|c: char| !super::is_word(c) && c != '.').map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
            let path: Vec<&str> = before[words..].trim_end_matches('.').split('.').collect();
            if path.iter().any(|p| p.is_empty()) {
                return Some(Vec::new());
            }
            return Some(self.ix.in_path(&path, &self.place));
        }
        // (A member begins, or a type: what is named there is a type.)
        let mods = ["public", "private", "protected", "internal", "static", "abstract", "sealed", "extension", "class", "struct", "enum", "interface", "delegate", "function", "typealias"];
        let more = ["virtual", "override", "readonly", "const", "extern", "mixin", "append", "case", "implicit", "explicit", "operator", "params", "ref", "mut", "new", "using"];
        let begins = begins(before);
        let (first, goes_on) = (begins == Some(true), begins == Some(false));
        if self.place.decl.is_none() {
            let mut all = self.ix.types_at(&self.place, false);
            if first || goes_on {
                all.retain(|i| i.what == What::Namespace && !first);
                words(&mut all, &mods);
                words(&mut all, if first { &["using", "namespace"] } else { &[] });
            }
            return Some(all);
        }
        let mut all = if first || goes_on { self.ix.types_at(&self.place, false) } else { self.names_here() };
        if first || goes_on {
            words(&mut all, &mods);
            words(&mut all, &more);
            words(&mut all, &["void", "var"]);
        } else {
            words(&mut all, &["new", "true", "false", "null", "default", "where", "get", "set"]);
        }
        Some(all)
    }

    /// The type and the namespace that the byte `at` is in.
    fn place_at(&self, file: usize, at: u32, items: &'a [Decls], ns: &str) -> Place<'a> {
        let mut ns: String = ns.to_string();
        let within = |s: Span| s.lo <= at && at <= s.hi;
        for it in items {
            match it {
                Decls::Namespace { path, body, span, .. } => {
                    let p: String = self.text(path.span()).split_whitespace().collect();
                    let full = if ns.is_empty() { p } else { format!("{ns}.{p}") };
                    match body {
                        Some(b) if within(*span) => return self.place_at(file, at, b, &full),
                        Some(_) => {}
                        None => ns = full,
                    }
                }
                Decls::Type(td) if within(td.span) => {
                    let mut td = td;
                    while let Some(n) = td.members.iter().find_map(|m| match m {
                        Member::Nested(n) if within(n.span) => Some(n),
                        _ => None,
                    }) {
                        td = n;
                    }
                    let found = self.ix.decls.iter().enumerate().find_map(|(i, d)| d.parts.iter().find(|p| std::ptr::eq(p.td, td)).map(|p| (i, *p)));
                    if let Some((id, part)) = found {
                        return self.ix.place_in(id, part);
                    }
                }
                _ => {}
            }
        }
        Place { file, decl: None, ns: ns.as_str().into(), gps: Vec::new() }
    }

    // ── what is called ──────────────────────────────────────────────

    /// Whether `args` are those that are being written.
    fn call_asked(&self, args: &[Expr]) -> bool {
        let Some((file, paren)) = self.ix.log.as_ref().and_then(|l| l.call) else { return false };
        if file as usize != self.place.file {
            return false;
        }
        args.first().is_some_and(|a| {
            let lo = a.span().lo;
            paren < lo && self.src.get(paren as usize + 1..lo as usize).is_some_and(|t| {
                let t = t.trim_start();
                // (`F(out x`, `F(ref x`: the word may stand before what is read.)
                t.is_empty() || t.chars().all(|c| c.is_alphabetic() || c.is_whitespace() || c == '.')
            })
        })
    }

    fn calls_are(&self, calls: impl FnOnce() -> Calls) {
        let Some(log) = &self.ix.log else { return };
        let sure = u8::from(self.quiet == 0);
        // (Once more with the one that is meant.)
        if log.calls.borrow().as_ref().is_none_or(|c| c.0 <= sure) {
            let new = calls();
            log.calls.replace(Some((sure, new)));
        }
    }

    fn sig(&self, m: &Mem<'a>, name: &str, params: &'a [Param], skip: usize, map: &[(&'a str, Ty)]) -> Sig {
        let mut m = m.clone();
        m.map.extend(map.iter().filter(|(_, t)| !t.is_unknown()).cloned());
        let src = self.ix.src(m.part.file);
        let mut at = self.ix.place_in(m.owner, m.part);
        let gps = match m.m {
            Member::Method { generic_params, .. } | Member::Mixin { generic_params, .. } | Member::Constructor { generic_params, .. } => &generic_params[..],
            _ => &[],
        };
        at.gps.extend(gps.iter().map(|g| g.name.text(src)));
        let given = match m.m {
            Member::Method { return_ty, .. } => format!("{} ", self.ix.type_text(return_ty, &at, &m.map)),
            _ => String::new(),
        };
        let gps = if gps.is_empty() || matches!(m.m, Member::Constructor { .. }) { String::new() } else { format!("<{}>", gps.iter().map(|g| g.name.text(src)).collect::<Vec<_>>().join(", ")) };
        let mut out = self.listed(format!("{given}{name}{gps}("), params.get(skip..).unwrap_or(&[]), &at, &m.map);
        out.comment = comment_before(src, m.m.span().lo);
        out
    }

    /// `head` and the parameters, with the place of each.
    fn listed(&self, head: String, params: &'a [Param], at: &Place<'a>, map: &[(&'a str, Ty)]) -> Sig {
        let mut text = head;
        let mut places = Vec::new();
        for (k, p) in params.iter().enumerate() {
            if k > 0 {
                text += ", ";
            }
            let lo = text.len();
            text += &self.ix.param_text(p, at, map);
            places.push((lo, text.len(), p.name.map_or(String::new(), |n| n.text(self.ix.src(at.file)).to_string())));
        }
        text.push(')');
        let any = params.last().is_some_and(|p| matches!(p.modifier, Some((ParamModifier::Params, _))) || matches!(&p.ty, Type::Var(s) if s.text(self.ix.src(at.file)) == "..."));
        Sig { text, params: places, any, comment: String::new() }
    }

    /// `name` with `args` is one of `cands`; `skip`: those of its parameters
    /// that are before the name.
    pub(in crate::check) fn saw_cands(&self, cands: &[Cand<'a>], name: &str, args: &[Expr], skip: usize, meant: Option<usize>) {
        if self.ix.log.is_none() || cands.is_empty() || !self.call_asked(args) {
            return;
        }
        self.calls_are(|| {
            // (An interface's and an override's are the same once more.)
            let mut all: Vec<Sig> = Vec::new();
            let mut now = None;
            for (i, c) in cands.iter().enumerate() {
                let s = self.sig(&c.mem, name, c.params, skip, &[]);
                let k = all.iter().position(|o| o.text == s.text).unwrap_or_else(|| {
                    all.push(s);
                    all.len() - 1
                });
                if meant == Some(i) {
                    now = Some(k);
                }
            }
            Calls { all, meant: now }
        });
    }

    /// `name` with `args` is the case of an enum.
    pub(in crate::check) fn saw_case(&self, t: &Ty, name: &str, args: &[Expr]) {
        if self.ix.log.is_none() || !self.call_asked(args) {
            return;
        }
        let Ty::Named(id, targs) = t else { return };
        let Some(m) = self.ix.own(*id, targs, name).into_iter().find(|m| matches!(m.m, Member::EnumCase { .. })) else { return };
        let Member::EnumCase { payload, .. } = m.m else { return };
        self.calls_are(|| Calls { all: vec![self.sig(&m, &format!("{}.{name}", self.ix.show(t)), payload, 0, &[])], meant: Some(0) });
    }

    /// A function in this method, or what a variable holds, is called.
    pub(in crate::check) fn saw_value_called(&self, f: &'a Expr, t: &Ty, args: &[Expr]) {
        if self.ix.log.is_none() || !self.call_asked(args) {
            return;
        }
        let name = super::text::squeezed(self.text(f.span()));
        let inner = match f {
            Expr::Ident(s) => self.find_local(self.text(*s)).and_then(|l| l.stmt),
            _ => None,
        };
        if let Some(Stmt::LocalFunction { return_ty, params, .. }) = inner {
            let head = format!("{} {name}(", self.ix.type_text(return_ty, &self.place, &[]));
            return self.calls_are(|| Calls { all: vec![self.listed(head, params, &self.place, &[])], meant: Some(0) });
        }
        // (A delegate's own declaration names its parameters.)
        let declared = match f {
            Expr::Ident(s) if self.find_local(self.text(*s)).is_none() => self.bare_member(self.text(*s)).map(|m| m.0),
            _ => None,
        };
        let named = declared.and_then(|m| match m.m {
            Member::Field { ty: Type::Path { segments, .. }, .. } | Member::Property { ty: Type::Path { segments, .. }, .. } => {
                let last = segments.last()?;
                self.ix.found(last.name.text(self.ix.src(m.part.file)), last.args.len(), &self.ix.place_in(m.owner, m.part))
            }
            _ => None,
        });
        if let Some(id) = named
            && let DeclKind::Delegate { ret, params, .. } = &self.ix.decls[id].kind
            && self.ix.decls[id].gps.is_empty()
        {
            let at = self.ix.place_of(id);
            let head = format!("{} {name}(", self.ix.type_text(ret, &at, &[]));
            return self.calls_are(|| Calls { all: vec![self.listed(head, params, &at, &[])], meant: Some(0) });
        }
        let Ty::Fn { ret, params, outs, .. } = t else { return };
        self.calls_are(|| {
            let mut text = format!("{} {name}(", self.ix.show(ret));
            let mut places = Vec::new();
            let tys: &[Ty] = if outs.0.len() == params.len() { &outs.0 } else { params };
            for (k, p) in tys.iter().enumerate() {
                if k > 0 {
                    text += ", ";
                }
                let lo = text.len();
                if outs.2 >> k.min(31) & 1 == 1 {
                    text += "ref ";
                }
                text += &self.ix.show(p);
                places.push((lo, text.len(), String::new()));
            }
            text.push(')');
            Calls { all: vec![Sig { text, params: places, any: outs.1, comment: String::new() }], meant: Some(0) }
        });
    }
}
