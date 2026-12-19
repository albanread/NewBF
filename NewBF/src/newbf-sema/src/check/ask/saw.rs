//! What the checker writes down where somebody asks, and the places that
//! nothing but their declaration says a name of.

use newbf_lexer::Span;
use newbf_parser::{Expr, Item, Member, Param, Type, TypeDecl, TypeKind};

use super::text::{self, this_of};
use super::{ASKED, At, ONE_OF, OWN, Ref, SURE, Told, What, is_word};
use crate::check::conv::Val;
use crate::check::infer::{Cand, Checker, Local};
use crate::check::ty::{Decl, DeclKind, Index, Mem, Place, Prim, Ty, dotted};

// ── what the index writes down ──────────────────────────────────────

impl<'a> Index<'a> {
    /// Where `s`, a part of the text of `file`, is in it.
    pub(in crate::check) fn at_of(&self, file: usize, s: &str) -> Option<At> {
        let src = self.files.get(file)?.src;
        let lo = (s.as_ptr() as usize).checked_sub(src.as_ptr() as usize)?;
        (lo + s.len() <= src.len() && !s.is_empty()).then_some(At { file: file as u32, lo: lo as u32, hi: (lo + s.len()) as u32 })
    }

    /// The name `s` of `file` is `what`, which is declared at `at`.
    fn saw(&self, file: usize, s: &str, what: What, at: Option<At>, sure: u8) {
        let (Some(log), Some(here)) = (&self.log, self.at_of(file, s)) else { return };
        if !s.starts_with(is_word) && !s.starts_with('@') {
            return;
        }
        let new = Ref { lo: here.lo, hi: here.hi, what, at, guess: sure == ONE_OF || sure == ONE_OF + 1, sure };
        let mut refs = log.refs.borrow_mut();
        let old = refs.entry((here.file, here.lo)).or_insert(new);
        if sure > old.sure || sure == old.sure && old.at.is_none() {
            *old = new;
        }
    }

    /// Whether the name `s` of `file` is asked about, and what is told of it
    /// is less sure than `sure`.
    fn focused(&self, file: usize, s: &str, sure: u8) -> bool {
        let Some(log) = &self.log else { return false };
        let Some(f) = log.focus.filter(|_| !log.looking.get()) else { return false };
        f.0 as usize == file && self.at_of(file, s).is_some_and(|a| a.lo == f.1) && log.told.borrow().as_ref().is_none_or(|t| t.0 < sure)
    }

    fn tell(&self, sure: u8, told: Told) {
        if let Some(log) = &self.log {
            let made = log.told.take().map_or(String::new(), |t| t.1.made);
            log.told.replace(Some((sure, Told { made, ..told })));
        }
    }

    pub(super) fn what_of(&self, d: &Decl<'a>) -> What {
        match &d.kind {
            DeclKind::Delegate { .. } => What::Delegate,
            DeclKind::Alias(_) => What::Alias,
            DeclKind::Type(td) => match td.kind {
                TypeKind::Class | TypeKind::Extension => What::Class,
                TypeKind::Struct => What::Struct,
                TypeKind::Enum => What::Enum,
                TypeKind::Interface => What::Interface,
            },
        }
    }

    pub(in crate::check) fn at_decl(&self, id: usize) -> Option<At> {
        let d = &self.decls[id];
        self.at_of(d.file, d.name).filter(|_| !d.name.starts_with('{'))
    }

    /// The name `s` of `file` means the type `id`, with these arguments.
    pub(in crate::check) fn saw_type(&self, file: usize, s: &str, id: usize, args: &[Ty], sure: u8) {
        if self.log.is_none() {
            return;
        }
        let d = &self.decls[id];
        self.saw(file, s, self.what_of(d), self.at_decl(id), sure);
        if self.focused(file, s, sure + 1) {
            self.tell(sure, self.told_type(id, args));
        }
    }

    /// The name `s` of `file` is a type parameter, declared as `g`.
    pub(in crate::check) fn saw_type_param(&self, file: usize, s: &str, at: &Place<'a>) {
        if self.log.is_none() {
            return;
        }
        let own = at.gps.iter().find(|g| **g == s).map(|g| (at.file, *g));
        // (An extension names them itself.)
        let here = self.at_of(file, s).map_or(0, |a| a.lo);
        let of = own.or_else(|| {
            self.chain(at.decl).find_map(|i| {
                let d = &self.decls[i];
                let part = d.parts.iter().skip(1).find(|p| p.file == file && p.td.span.lo <= here && here < p.td.span.hi);
                let part = part.and_then(|p| p.td.generic_params.iter().map(|g| g.name.text(self.src(p.file))).find(|g| *g == s)).map(|g| (file, g));
                part.or_else(|| d.gps.iter().find(|g| **g == s).map(|g| (d.file, *g)))
            })
        });
        let declared = of.and_then(|(f, g)| self.at_of(f, g));
        self.saw(file, s, What::TypeParam, declared, SURE);
        if self.focused(file, s, SURE) {
            self.tell(SURE, self.told_type_param(s, at, declared));
        }
    }

    pub(in crate::check) fn saw_prim(&self, file: usize, s: &str, p: Prim) {
        if self.log.is_none() {
            return;
        }
        let id = self.corlib(p.struct_name());
        self.saw(file, s, What::Prim, id.and_then(|i| self.at_decl(i)), SURE);
        if self.focused(file, s, SURE) {
            let t = id.map_or_else(Told::default, |i| self.told_type(i, &[]));
            self.tell(SURE, Told { text: format!("struct {}", p.name()), of: "System".into(), ..t });
        }
    }

    /// The names before a type's: `A` and `B` of `A.B.Type`.
    pub(in crate::check) fn saw_spaces(&self, file: usize, names: &[&str], at: &Place<'a>) {
        let Some(log) = &self.log else { return };
        let full = names.join(".");
        let mut around: &str = &at.ns;
        let spaces = log.spaces.borrow();
        // (`Sub.Type` in `namespace Shop`: `Shop.Sub`.)
        let within = loop {
            if !around.is_empty() && spaces.contains_key(&format!("{around}.{full}")) {
                break format!("{around}.");
            }
            if around.is_empty() {
                break String::new();
            }
            around = around.rfind('.').map_or("", |i| &around[..i]);
        };
        for (k, n) in names.iter().enumerate() {
            let ns = format!("{within}{}", names[..=k].join("."));
            let declared = spaces.get(&ns).copied();
            self.saw(file, n, What::Namespace, declared, SURE);
            if self.focused(file, n, SURE) {
                self.tell(SURE, Told { text: format!("namespace {ns}"), at: declared, ..Told::default() });
            }
        }
    }

    /// `namespace A.B`, where `full` is all of its name, with those around it.
    pub(in crate::check) fn saw_space(&self, file: usize, path: Span, full: &str) {
        let Some(log) = &self.log else { return };
        let written = path.text(self.files[file].src);
        let parts: Vec<&str> = written.split('.').map(str::trim).collect();
        let all: Vec<&str> = full.split('.').collect();
        for (k, p) in parts.iter().enumerate() {
            let ns = all[..(all.len() + k + 1).saturating_sub(parts.len())].join(".");
            if let Some(at) = self.at_of(file, p) {
                log.spaces.borrow_mut().entry(ns).or_insert(at);
            }
        }
    }
}

/// The name of a member, as it is written, and what it is.
pub(super) fn named_member(m: &Member) -> Option<(Span, What)> {
    use newbf_parser::Modifier;
    Some(match m {
        Member::Field { name, modifiers, .. } => (*name, if crate::check::ty::has(modifiers, Modifier::Const) { What::Const } else { What::Field }),
        Member::Method { name, return_ty: Type::Function { is_delegate: false, .. }, body: newbf_parser::MethodBody::None, .. } => (*name, What::Delegate),
        Member::Method { name, .. } => (*name, What::Method),
        Member::Property { name, .. } => (*name, What::Property),
        Member::EnumCase { name, .. } => (*name, What::Case),
        Member::Mixin { name, .. } => (*name, What::Mixin),
        Member::TypeAlias { name, .. } => (*name, What::Alias),
        Member::Constructor { span, .. } => (*span, What::Constructor),
        _ => return None,
    })
}

// ── what the checker writes down ────────────────────────────────────

impl<'a> Checker<'a, '_> {
    /// Whether only the member around one place is read, and it is not in `s`.
    pub(in crate::check) fn passed_over(&self, s: Span) -> bool {
        let Some(log) = &self.ix.log else { return false };
        log.within.is_some_and(|(_, at)| at < s.lo || at > s.hi)
    }

    fn how(&self, sure: bool) -> u8 {
        match (sure, self.quiet) {
            (false, 0) => ONE_OF + 1,
            (false, _) => ONE_OF,
            (true, 0) => SURE,
            (true, _) => ASKED,
        }
    }

    /// A name that is declared in a method: `n` is a part of the text.
    pub(in crate::check) fn saw_bind(&mut self, n: &'a str) {
        let Some(log) = &self.ix.log else { return };
        let Some(at) = self.ix.at_of(self.place.file, n) else { return };
        log.kinds.borrow_mut().entry((at.file, at.lo)).or_insert(What::Local);
        self.ix.saw(self.place.file, n, What::Local, Some(at), OWN);
        if log.caret == Some((at.file, at.lo)) {
            log.offers.borrow_mut().nothing();
        }
        let sure = self.how(true);
        if self.ix.focused(self.place.file, n, sure + 1)
            && let Some(l) = self.locals.iter().rev().find(|l| std::ptr::eq(l.name.as_ptr(), n.as_ptr()))
        {
            let what = log.kinds.borrow().get(&(at.file, at.lo)).copied().unwrap_or(What::Local);
            self.ix.tell(sure, self.told_local(l, what, Some(at)));
        }
    }

    /// `var n;` of a parameter: for who asks they are one, and it has the name
    /// that was declared first.
    pub(in crate::check) fn saw_again(&mut self, n: &'a str) -> &'a str {
        if self.ix.log.is_none() {
            return n;
        }
        let Some(first) = self.find_local(n).map(|l| l.name) else { return n };
        let at = self.ix.at_of(self.place.file, first);
        self.ix.saw(self.place.file, n, What::Param, at, OWN);
        if self.ix.focused(self.place.file, n, self.how(true) + 1)
            && let Some(l) = self.find_local(n)
        {
            let told = self.told_local(l, What::Param, at);
            self.ix.tell(self.how(true), told);
        }
        first
    }

    /// The type named at `at` has not what `m` asks for.
    pub(in crate::check) fn left_member(&self, at: Span, m: Mem<'a>, face: bool) {
        let Some(log) = &self.ix.log else { return };
        let Some(id) = self.place.decl else { return };
        let Some(td) = self.ix.decls[id].parts.iter().filter(|p| p.file == self.place.file).map(|p| p.td).find(|t| t.name.lo == at.lo) else { return };
        let (src, end) = (self.src, td.span.hi.saturating_sub(1));
        let Some(at) = self.ix.at_of(self.place.file, self.text(at)) else { return };
        if !src[end as usize..].starts_with('}') {
            return;
        }
        let told = self.ix.told_member(&m).text;
        let text = told.split(' ').filter(|w| !matches!(*w, "abstract" | "public")).collect::<Vec<_>>().join(" ");
        let text = if let Member::Property { accessors, .. } = m.m {
            let one = |a: &newbf_parser::Accessor| if a.kind.as_str() == "get" { "get => default; ".to_string() } else { format!("{} {{ }} ", a.kind.as_str()) };
            format!("{} {{ {}}}", text[..text.rfind(" {").unwrap_or(text.len())].trim_end(), accessors.iter().map(one).collect::<String>())
        } else if matches!(m.m, Member::Method { return_ty, .. } if self.ix.src(m.part.file)[return_ty.span().lo as usize..].starts_with("void")) {
            format!("{text} {{ }}")
        } else {
            format!("{text} => default;")
        };
        let how = match () {
            _ if face => "public ",
            _ if text.starts_with("protected ") => "override ",
            _ => "public override ",
        };
        // (`protected override`: in the order that one writes them in.)
        let text = match text.strip_prefix("protected ") {
            Some(t) if !face => format!("protected {how}{t}"),
            _ => format!("{how}{text}"),
        };
        let left = super::Left { at, end, text, case: false };
        let mut all = log.left.borrow_mut();
        if !all.contains(&left) {
            all.push(left);
        }
    }

    /// The `switch` has no arm for these.
    pub(in crate::check) fn left_cases(&self, s: Span, names: &[&str]) {
        let Some(log) = &self.ix.log else { return };
        let end = s.hi.saturating_sub(1);
        let Some(at) = self.ix.at_of(self.place.file, self.text(Span { hi: s.lo + 6, ..s })) else { return };
        if self.quiet > 0 || !self.src[end as usize..].starts_with('}') {
            return;
        }
        log.left.borrow_mut().extend(names.iter().map(|n| super::Left { at, end, text: format!(".{n}"), case: true }));
    }

    /// The last name that was declared is a `what`.
    pub(in crate::check) fn bound_is(&mut self, what: What) {
        let Some(log) = &self.ix.log else { return };
        let Some(l) = self.locals.last() else { return };
        let Some(at) = self.ix.at_of(self.place.file, l.name) else { return };
        log.kinds.borrow_mut().insert((at.file, at.lo), what);
        if let Some(r) = log.refs.borrow_mut().get_mut(&(at.file, at.lo)) {
            r.what = what;
        }
        if self.ix.focused(self.place.file, l.name, self.how(true) + 1) {
            self.ix.tell(self.how(true), self.told_local(l, what, Some(at)));
        }
    }

    /// `s` means a local of its name.
    pub(in crate::check) fn saw_local(&self, s: Span) {
        let Some(log) = &self.ix.log else { return };
        let n = self.text(s);
        let Some(l) = self.find_local(n) else { return };
        let at = self.ix.at_of(self.place.file, l.name);
        let what = at.and_then(|a| log.kinds.borrow().get(&(a.file, a.lo)).copied()).unwrap_or(What::Param);
        let sure = self.how(true);
        self.ix.saw(self.place.file, n, what, at, sure);
        if self.ix.focused(self.place.file, n, sure + 1) {
            self.ix.tell(sure, self.told_local(l, what, at));
        }
    }

    /// `s` means the member `m`; `sure`: and no other of its name.
    pub(in crate::check) fn saw_member(&self, s: Span, m: &Mem<'a>, sure: bool) {
        if self.ix.log.is_none() {
            return;
        }
        self.ix.saw_member_at(self.place.file, self.text(s), m, self.how(sure));
    }

    /// One of `cands` is called by the name `s`, with `args`.
    pub(in crate::check) fn saw_called(&self, s: Span, c: &Cand<'a>, args: &'a [Expr], map: &[(&'a str, Ty)], sure: bool) {
        if self.ix.log.is_none() {
            return;
        }
        let mut m = c.mem.clone();
        m.map.extend(map.iter().filter(|(_, t)| !t.is_unknown()).cloned());
        self.saw_member(s, &m, sure);
        self.saw_names(c.params, c.mem.part.file, args, sure);
    }

    /// The `x` of `F(x: 1)` is a parameter.
    pub(in crate::check) fn saw_names(&self, params: &'a [Param], file: usize, args: &'a [Expr], sure: bool) {
        if self.ix.log.is_none() {
            return;
        }
        let src = self.ix.src(file);
        for a in args {
            let Expr::Named { name, .. } = a else { continue };
            let n = self.text(*name);
            let Some(p) = params.iter().find(|p| p.name.is_some_and(|s| s.text(src) == n)) else { continue };
            let at = p.name.and_then(|s| self.ix.at_of(file, s.text(src)));
            self.ix.saw(self.place.file, n, What::Param, at, self.how(sure));
            if self.ix.focused(self.place.file, n, self.how(sure) + 1) {
                self.ix.tell(self.how(sure), Told { text: text::squeezed(p.span.text(src)), of: "a parameter".into(), at, ..Told::default() });
            }
        }
    }

    /// What `new T(…)` calls, where `T` is asked about.
    pub(in crate::check) fn saw_made(&self, t: &Ty, m: &Mem<'a>) {
        let Some(log) = &self.ix.log else { return };
        if log.focus.is_none() || self.quiet > 0 {
            return;
        }
        // (The type's name was told just before.)
        if let Some((_, told)) = &mut *log.told.borrow_mut()
            && told.made.is_empty()
            && let Ty::Named(id, _) = t
            && told.at == self.ix.at_decl(*id)
        {
            told.made = self.ix.told_member(m).text;
        }
    }

    pub(super) fn told_local(&self, l: &Local<'a>, what: What, at: Option<At>) -> Told {
        let t = self.ix.show(&l.val.ty);
        let text = match what {
            What::Inner => l.name.to_string(),
            _ if l.val.ty.is_unknown() && !matches!(l.val.ty, Ty::Param(_)) => format!("var {}", l.name),
            _ => format!("{t} {}", l.name),
        };
        let text = if what == What::Inner { at.map_or(text.clone(), |a| self.ix.head_of_inner(a, &text)) } else { text };
        let of = match what {
            What::Param => "a parameter",
            What::Inner => "in this method",
            _ => "a variable",
        };
        Told { text, of: of.into(), at, ..Told::default() }
    }

    /// The names that are declared in a file, and those that nothing but
    /// their declaration says: after `using`, in an attribute, in `where`.
    pub(super) fn declared_in(&mut self, file: usize, items: &'a [Item]) {
        self.src = self.ix.src(file);
        self.ix.from.set(self.ix.files[file].project);
        self.of = None;
        self.locals.clear();
        self.declared_items(file, items, "");
    }

    fn declared_items(&mut self, file: usize, items: &'a [Item], ns: &str) {
        let mut ns: String = ns.to_string();
        for it in items {
            self.place = Place { file, decl: None, ns: ns.as_str().into(), gps: Vec::new() };
            match it {
                Item::Namespace { path, body, .. } => {
                    let names: Vec<&str> = self.text(path.span()).split('.').map(str::trim).collect();
                    let full = if ns.is_empty() { names.join(".") } else { format!("{ns}.{}", names.join(".")) };
                    self.ix.saw_spaces(file, &names, &self.place);
                    match body {
                        Some(b) => self.declared_items(file, b, &full),
                        None => ns = full,
                    }
                }
                Item::Using { alias, target, is_static, attributes, .. } => {
                    self.saw_attributes(attributes);
                    if let Some(a) = alias {
                        self.saw_own(*a, What::Alias);
                    }
                    let mut types = *is_static || alias.is_some();
                    if types {
                        types = !self.ix.ty(target, &self.place).is_unknown();
                    }
                    if !types && let Type::Path { segments, .. } = target {
                        let names: Vec<&str> = segments.iter().map(|s| self.text(s.name)).collect();
                        self.ix.saw_spaces(file, &names, &Place { file, ..Place::default() });
                    }
                }
                Item::Type(td) => self.declared_type(td, file),
                Item::Delegate { attributes, return_ty, name, generic_params, params, owner, .. } => {
                    self.saw_attributes(attributes);
                    self.place.decl = self.ix.decls.iter().position(|d| std::ptr::eq(d.name.as_ptr(), self.text(*name).as_ptr()));
                    let _ = owner;
                    self.place.gps.extend(generic_params.iter().map(|g| g.name.text(self.src)));
                    generic_params.iter().for_each(|g| self.saw_own(g.name, What::TypeParam));
                    self.ix.ty(return_ty, &self.place);
                    self.saw_own(*name, What::Delegate);
                    self.saw_params(params);
                }
                Item::TypeAlias { attributes, name, generic_params, target, .. } => {
                    self.saw_attributes(attributes);
                    self.place.gps.extend(generic_params.iter().map(|g| g.name.text(self.src)));
                    generic_params.iter().for_each(|g| self.saw_own(g.name, What::TypeParam));
                    self.ix.ty(target, &self.place);
                    self.saw_own(*name, What::Alias);
                }
                Item::Error(_) => {}
            }
        }
    }

    /// A name at its own declaration.
    pub(in crate::check) fn saw_own(&mut self, s: Span, what: What) {
        let n = self.text(s);
        let at = self.ix.at_of(self.place.file, n);
        self.ix.saw(self.place.file, n, what, at, OWN);
        if self.ix.focused(self.place.file, n, OWN) {
            let told = match what {
                What::TypeParam => self.ix.told_type_param(n, &self.place, at),
                _ => match self.ix.decls.iter().position(|d| std::ptr::eq(d.name.as_ptr(), n.as_ptr())) {
                    Some(id) => {
                        let args: Vec<Ty> = self.ix.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
                        self.ix.told_type(id, &args)
                    }
                    None => return,
                },
            };
            self.ix.tell(OWN, told);
        }
    }

    fn saw_params(&mut self, params: &'a [Param]) {
        for p in params {
            self.saw_attributes(&p.attributes);
            let t = self.ix.ty(&p.ty, &self.place);
            if let Some(n) = p.name {
                self.saw_own(n, What::Param);
                if self.ix.focused(self.place.file, self.text(n), OWN) {
                    let at = self.ix.at_of(self.place.file, self.text(n));
                    let text = if t.is_unknown() && !matches!(t, Ty::Param(_)) { text::squeezed(self.text(p.span)) } else { format!("{} {}", self.ix.show(&t), self.text(n)) };
                    self.ix.tell(OWN, Told { text, of: "a parameter".into(), at, ..Told::default() });
                }
            }
        }
    }

    /// `[Name(…)]`: the type `Name`, or `NameAttribute`.
    fn saw_attributes(&mut self, all: &'a [newbf_parser::Attribute]) {
        for a in all {
            let Type::Path { segments, .. } = &a.name else { continue };
            let Some(last) = segments.last() else { continue };
            let n = self.text(last.name);
            let id = self.ix.found(n, last.args.len(), &self.place).or_else(|| self.ix.found(&format!("{n}Attribute"), last.args.len(), &self.place));
            match id {
                Some(id) => self.ix.saw_type(self.place.file, n, id, &[], SURE),
                // (`[Comptime]`, `[CRepr]`: the compiler's.)
                None => self.saw_built_in(last.name, What::Class, format!("[{n}]"), String::new()),
            }
            let names: Vec<&str> = segments[..segments.len() - 1].iter().map(|s| self.text(s.name)).collect();
            self.ix.saw_spaces(self.place.file, &names, &self.place);
            let place = (self.locals.len(), self.quiet);
            self.quiet += 1;
            for e in &a.args {
                match (e, id) {
                    // `[AttributeUsage(.All, AllowMultiple = true)]`
                    (Expr::Assign { target, value, .. }, Some(id)) => {
                        if let Expr::Ident(s) = &**target
                            && let Some(m) = self.ix.own(id, &[], self.text(*s)).first()
                        {
                            self.saw_member(*s, m, true);
                        }
                        self.expr(value, &Ty::Unknown);
                    }
                    (e, Some(id)) => {
                        let wants: Vec<Ty> = self.ix.own(id, &[], "$ctor").iter().filter_map(|m| match m.m {
                            Member::Constructor { params, .. } => params.first().map(|p| self.ix.ty(&p.ty, &self.ix.place_in(m.owner, m.part))),
                            _ => None,
                        }).collect();
                        self.expr(e, wants.iter().find(|t| matches!(t, Ty::Named(..))).unwrap_or(&Ty::Unknown));
                    }
                    (e, None) => {
                        self.expr(e, &Ty::Unknown);
                    }
                }
            }
            (_, self.quiet) = place;
            self.locals.truncate(place.0);
        }
    }

    fn declared_type(&mut self, td: &'a TypeDecl, file: usize) {
        let was = self.place.clone();
        self.saw_attributes(&td.attributes);
        let found = self.ix.decls.iter().enumerate().find_map(|(i, d)| d.parts.iter().find(|p| std::ptr::eq(p.td, td)).map(|p| (i, *p)));
        let Some((id, part)) = found else { return };
        self.place = self.ix.place_in(id, part);
        let what = self.ix.what_of(&self.ix.decls[id]);
        if td.kind == TypeKind::Extension {
            // (`extension System.String`)
            let names: Vec<&str> = self.text(td.name).split('.').map(str::trim).collect();
            if let Some((n, before)) = names.split_last() {
                let args: Vec<Ty> = part.td.generic_params.iter().map(|g| Ty::Param(self.text(g.name).into())).collect();
                self.ix.saw_type(file, n, id, &args, SURE);
                self.ix.saw_spaces(file, before, &was);
            }
        } else if !self.text(td.name).starts_with('{') {
            self.saw_own(td.name, what);
        }
        td.generic_params.iter().for_each(|g| self.saw_own(g.name, What::TypeParam));
        let outer = Place { decl: self.ix.decls[id].outer, ..self.place.clone() };
        for b in &td.bases {
            self.ix.ty(b, &outer);
        }
        self.saw_where(&td.constraints);
        for m in &td.members {
            let gps = self.place.gps.len();
            let own = |c: &mut Self, gps: &'a [newbf_parser::GenericParam]| {
                c.place.gps.extend(gps.iter().map(|g| g.name.text(c.src)));
                gps.iter().for_each(|g| c.saw_own(g.name, What::TypeParam));
            };
            match m {
                Member::Field { attributes, .. } | Member::Destructor { attributes, .. } => self.saw_attributes(attributes),
                Member::Property { attributes, accessors, index_params, explicit_iface, .. } => {
                    self.saw_attributes(attributes);
                    accessors.iter().for_each(|a| self.saw_attributes(&a.attributes));
                    self.saw_params(index_params);
                    if let Some(t) = explicit_iface {
                        self.ix.ty(t, &self.place);
                    }
                }
                Member::Method { attributes, generic_params, params, constraints, explicit_iface, return_ty, .. } => {
                    self.saw_attributes(attributes);
                    own(self, generic_params);
                    self.ix.ty(return_ty, &self.place);
                    self.saw_params(params);
                    self.saw_where(constraints);
                    if let Some(t) = explicit_iface {
                        self.ix.ty(t, &self.place);
                    }
                }
                Member::Constructor { attributes, generic_params, params, constraints, .. } | Member::Mixin { attributes, generic_params, params, constraints, .. } => {
                    self.saw_attributes(attributes);
                    own(self, generic_params);
                    self.saw_params(params);
                    self.saw_where(constraints);
                }
                Member::EnumCase { attributes, payload, value, .. } => {
                    self.saw_attributes(attributes);
                    self.saw_params(payload);
                    if let Some(e) = value {
                        let me = Ty::Named(id, [].into());
                        self.quietly(|c| c.expr(e, &me));
                    }
                }
                Member::Nested(n) => {
                    self.declared_type(n, file);
                }
                Member::TypeAlias { attributes, generic_params, target, .. } => {
                    self.saw_attributes(attributes);
                    own(self, generic_params);
                    self.ix.ty(target, &self.place);
                }
                Member::Error(_) => {}
            }
            self.place.gps.truncate(gps);
            if let Member::Field { ty: Type::Anonymous(n), .. } | Member::Property { ty: Type::Anonymous(n), .. } = m {
                self.declared_type(n, file);
            }
            let Some((name, what)) = named_member(m) else { continue };
            if what == What::Constructor {
                continue;
            }
            let mut n = self.text(name);
            // (`operator Name`: the type is a name of its own.)
            if n.strip_prefix("operator").is_some_and(|r| r.contains(char::is_alphabetic)) {
                self.saw_types(name);
                n = &n[.."operator".len()];
            }
            let at = self.ix.at_of(file, n);
            self.ix.saw(file, n, what, at, OWN);
            if self.ix.focused(file, n, OWN) {
                let args: Vec<Ty> = self.ix.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
                let map = self.ix.decls[id].gps.iter().copied().zip(args).collect();
                let told = match what {
                    What::Delegate | What::Alias => match self.ix.decls.iter().position(|d| std::ptr::eq(d.name.as_ptr(), n.as_ptr())) {
                        Some(i) => self.ix.told_type(i, &[]),
                        None => Told::default(),
                    },
                    _ => self.ix.told_member(&Mem { m, owner: id, part, map }),
                };
                self.ix.tell(OWN, Told { at, ..told });
            }
        }
        self.place = was;
    }

    fn saw_where(&mut self, all: &'a [newbf_parser::WhereClause]) {
        for w in all {
            for k in &w.constraints {
                self.ix.ty(k, &self.place);
            }
            // `where bool : operator T < T`
            self.saw_types(w.span);
        }
    }

    /// The types that are named in `all`, where nothing else looks.
    fn saw_types(&mut self, all: Span) {
        for t in newbf_lexer::lex(self.text(all), newbf_lexer::FileId(0)) {
            let s = Span { lo: all.lo + t.span.lo, hi: all.lo + t.span.hi, ..all };
            let n = self.text(s);
            if !matches!(t.kind, newbf_lexer::TokenKind::Ident) || n == "operator" || self.has_ref(s) {
                continue;
            }
            if self.ix.is_type_param(n, &self.place) {
                self.ix.saw_type_param(self.place.file, n, &self.place);
            } else if let Some(p) = Prim::of(n) {
                self.ix.saw_prim(self.place.file, n, p);
            } else {
                self.ix.saw_path(&[n], &[], &self.place, ASKED);
            }
        }
    }
}

impl<'a> Index<'a> {
    /// The names of a type that is written, where it was looked for.
    pub(in crate::check) fn saw_written(&self, segments: &'a [newbf_parser::TypeSeg], args: &dyn Fn(&'a newbf_parser::TypeSeg) -> Vec<Ty>, at: &Place<'a>) {
        let src = self.src(at.file);
        let names: Vec<&'a str> = segments.iter().map(|s| s.name.text(src)).collect();
        self.caret_type(&names, at);
        let [one] = &names[..] else {
            let given: Vec<Vec<Ty>> = segments.iter().map(args).collect();
            return self.saw_path(&names, &given, at, SURE);
        };
        if segments[0].args.is_empty() {
            if self.is_type_param(one, at) {
                return self.saw_type_param(at.file, one, at);
            }
            if let Some(p) = Prim::of(one) {
                return self.saw_prim(at.file, one, p);
            }
            if *one == "Self" {
                if let Some(id) = at.decl {
                    let args: Vec<Ty> = self.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
                    self.saw_type(at.file, one, id, &args, SURE);
                }
                return;
            }
        }
        self.saw_path(&names, &[args(&segments[0])], at, SURE);
        self.saw_compilers(at.file, one);
    }

    /// A type that the compiler makes, or only upstream's corlib declares.
    pub(super) fn saw_compilers(&self, file: usize, n: &str) {
        let what = match n {
            "IHashable" => What::Interface,
            "Event" | "Enum" | "Function" | "Delegate" | "ValueType" | "Object" | "Array" => What::Class,
            _ => return,
        };
        if self.by_name.contains_key(n) {
            return;
        }
        self.saw(file, n, what, None, ASKED);
        if self.focused(file, n, ASKED) {
            let text = match n {
                "Event" => "struct Event<T> where T : Delegate".to_string(),
                "IHashable" => "interface IHashable".to_string(),
                "ValueType" => "struct ValueType".to_string(),
                "Enum" => "struct Enum : ValueType".to_string(),
                n => format!("class {n}"),
            };
            self.tell(ASKED, Told { text, of: "System".into(), ..Told::default() });
        }
    }

    /// The names in `(int a, int b)` and in `delegate void(int a)`: `tuple`
    /// says which it is.
    pub(in crate::check) fn saw_parts(&self, parts: impl Iterator<Item = (&'a Type, Option<Span>)>, at: &Place<'a>, tuple: bool) {
        let src = self.src(at.file);
        for (t, name) in parts {
            let n = match name {
                Some(s) => s.text(src),
                // (The parser keeps the types alone.)
                None => {
                    let rest = &src[t.span().hi as usize..];
                    let rest = rest.trim_start();
                    &rest[..rest.find(|c| !is_word(c)).unwrap_or(rest.len())]
                }
            };
            if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            self.saw(at.file, n, if tuple { What::Field } else { What::Param }, None, SURE);
            if self.focused(at.file, n, SURE + 1) {
                let text = format!("{} {n}", self.type_text(t, at, &[]));
                self.tell(SURE, Told { text, of: if tuple { "a tuple" } else { "a parameter" }.into(), ..Told::default() });
            }
        }
    }

    /// `Moded<const Mode.A>`
    pub(in crate::check) fn saw_const(&self, e: &Expr, at: &Place<'a>) -> bool {
        if self.log.is_none() {
            return false;
        }
        let src = self.src(at.file);
        match e {
            Expr::Ident(s) => {
                let n = s.text(src);
                if self.is_type_param(n, at) {
                    self.saw_type_param(at.file, n, at);
                } else if let Some((m, _)) = self.members_at(n, at)
                    && let Some(m) = m.first()
                {
                    self.saw_member_at(at.file, n, m, SURE);
                }
            }
            Expr::Member { base, name, .. } => {
                let mut path = Vec::new();
                if dotted(base, src, &mut path) {
                    self.saw_path(&path, &vec![Vec::new(); path.len()], at, SURE);
                    if let Some(t) = self.named_path(&path, at)
                        && let Some(m) = self.members(&t, name.text(src)).0.first()
                    {
                        self.saw_member_at(at.file, name.text(src), m, SURE);
                    }
                }
            }
            Expr::Binary { lhs, rhs, .. } => {
                self.saw_const(lhs, at);
                self.saw_const(rhs, at);
            }
            Expr::Unary { operand, .. } => {
                self.saw_const(operand, at);
            }
            Expr::Paren { inner, .. } => {
                self.saw_const(inner, at);
            }
            _ => {}
        }
        false
    }

    /// The name `n` of `file` means the member `m`.
    fn saw_member_at(&self, file: usize, n: &str, m: &Mem<'a>, sure: u8) {
        let Some((name, what)) = named_member(m.m) else { return };
        let src = self.src(m.part.file);
        let at = self.at_of(m.part.file, name.text(src)).map(|a| if what == What::Constructor { this_of(a, src) } else { a });
        self.saw(file, n, what, at, sure);
        if self.focused(file, n, sure + 1) {
            self.tell(sure, Told { at, ..self.told_member(m) });
        }
    }

    /// The types and namespaces of `A.B.C`, with the type arguments of each.
    pub(in crate::check) fn saw_path(&self, names: &[&str], args: &[Vec<Ty>], at: &Place<'a>, sure: u8) {
        let count = |k: usize| args.get(k).map_or(0, Vec::len);
        let first = match names {
            [one] => self.found(one, count(0), at).map(|i| (0, i)),
            _ => self.in_namespace(names, &count, at).or_else(|| (0..names.len()).find_map(|k| self.found(names[k], count(k), at).map(|i| (k, i)))),
        };
        let Some((k, mut id)) = first else { return };
        self.saw_spaces(at.file, &names[..k], at);
        let none = Vec::new();
        self.saw_type(at.file, names[k], id, args.get(k).unwrap_or(&none), sure);
        for (j, n) in names.iter().enumerate().skip(k + 1) {
            let of = self.bases_deep(id);
            let inner = self.by_name.get(n).and_then(|ids| {
                ids.iter().copied().find(|&i| self.decls[i].outer.is_some_and(|o| of.contains(&o)) && (self.decls[i].gps.len() == count(j) || self.is_delegate(i)))
            });
            let Some(i) = inner else { return };
            id = i;
            self.saw_type(at.file, n, id, args.get(j).unwrap_or(&none), sure);
        }
    }

    pub(in crate::check) fn is_type_param(&self, n: &str, at: &Place<'a>) -> bool {
        at.gps.contains(&n) || self.chain(at.decl).any(|i| self.decls[i].gps.contains(&n))
    }
}

impl<'a> Checker<'a, '_> {
    /// Where a name that is not there is asked about: what `e`, which is it
    /// or is made of it, wants it to be.
    pub(in crate::check) fn wanting(&mut self, e: &'a Expr, want: &Ty) {
        let Some(log) = &self.ix.log else { return };
        let Some((file, at)) = log.aim else { return };
        if file as usize != self.place.file || log.wanted.borrow().is_some() {
            return;
        }
        use newbf_parser::PrefixKw;
        let aimed = |e: &Expr| matches!(e, Expr::Ident(s) | Expr::Member { name: s, .. } | Expr::DotIdent { name: s, .. } if s.lo == at);
        // (`new T(…)` and `scope T(…)`: a constructor of `T`; `n + 1`: what
        // the other is.)
        let (named, args, value, made) = match e {
            Expr::Binary { lhs, rhs, .. } if aimed(lhs) => (lhs.as_ref(), None, Some(rhs.as_ref()), false),
            Expr::Binary { lhs, rhs, .. } if aimed(rhs) => (rhs.as_ref(), None, Some(lhs.as_ref()), false),
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => match operand.as_ref() {
                Expr::Call { callee, args, .. } => (callee.as_ref(), Some(args), None, true),
                _ => return,
            },
            Expr::Call { callee, args, .. } => (callee.as_ref(), Some(args), None, false),
            Expr::Assign { target, value, .. } => (target.as_ref(), None, Some(value.as_ref()), false),
            _ => (e, None, None, false),
        };
        let (base, name) = match named {
            Expr::Ident(s) => (None, *s),
            Expr::Member { base, name, .. } => (Some(base.as_ref()), *name),
            Expr::DotIdent { name, .. } => (None, *name),
            _ => return,
        };
        if name.lo != at {
            return;
        }
        let n = self.text(name);
        let shown = |c: &mut Self, t: Ty| match t {
            Ty::Unknown | Ty::Null | Ty::Void => None,
            t => Some(c.ix.show(&t)),
        };
        let (owner, is_static) = if made {
            match self.type_expr(named) {
                Some(Ty::Named(i, _)) => (i, false),
                _ => return,
            }
        } else if let Some(b) = base {
            match self.quietly(|c| c.expr(b, &Ty::Unknown)).ty {
                Ty::Meta(t) => match *t {
                    Ty::Named(i, _) => (i, true),
                    _ => return,
                },
                t @ Ty::Named(i, _) => {
                    if !self.ix.members(&t, n).0.is_empty() || !self.ix.methods(&t, n).is_empty() {
                        return;
                    }
                    (i, false)
                }
                _ => return,
            }
        } else if matches!(named, Expr::DotIdent { .. }) {
            match want {
                Ty::Named(i, _) => (*i, true),
                _ => return,
            }
        } else {
            if self.find_local(n).is_some() || self.bare_members(n).is_some_and(|m| !m.0.is_empty()) {
                return;
            }
            match self.place.decl {
                Some(i) => (i, self.method.is_static),
                None => return,
            }
        };
        let d = &self.ix.decls[owner];
        if !self.ix.files[d.file].user {
            return;
        }
        let of = self.ix.what_of(d);
        let Some(part) = d.parts.iter().find(|p| self.ix.files[p.file].user && self.ix.src(p.file)[p.td.span.hi.saturating_sub(1) as usize..].starts_with('}')) else { return };
        let Some(owner_at) = self.ix.at_of(part.file, part.td.name.text(self.ix.src(part.file))) else { return };
        let kind = match () {
            _ if made => super::Want::Constructor,
            _ if of == What::Enum => super::Want::Case,
            _ if args.is_some() => super::Want::Method,
            _ => super::Want::Value,
        };
        let ty = match value {
            Some(v) => {
                let t = self.quietly(|c| c.expr(v, &Ty::Unknown)).ty;
                shown(self, t)
            }
            None if kind == super::Want::Case => None,
            None => shown(self, want.clone()),
        };
        let mut all = Vec::new();
        for (k, a) in args.into_iter().flatten().enumerate() {
            let (a, called) = match a {
                Expr::Named { name, value, .. } => (value.as_ref(), Some(self.text(*name).to_string())),
                a => (a, None),
            };
            let t = self.quietly(|c| c.expr(a, &Ty::Unknown)).ty;
            let called = called.or_else(|| match a {
                Expr::Ident(s) => Some(self.text(*s).to_string()),
                Expr::Member { name, .. } => Some(self.text(*name).to_string()),
                _ => None,
            });
            let mut called = called.unwrap_or_else(|| format!("p{}", k + 1));
            while all.iter().any(|(_, c): &(Option<String>, String)| *c == called) {
                called += "2";
            }
            all.push((shown(self, t), called));
        }
        let wanted = super::Wanted { name: n.to_string(), kind, owner: owner_at, end: part.td.span.hi - 1, of, ty, args: all, is_static };
        if let Some(log) = &self.ix.log {
            log.wanted.replace(Some(wanted));
        }
    }

    /// Ends what takes too long: whoever asked catches it.
    pub(in crate::check) fn in_time(&self) {
        if let Some(log) = &self.ix.log
            && log.until.get().is_some_and(|t| std::time::Instant::now() > t)
        {
            log.until.set(None);
            panic!("this takes too long");
        }
    }

    /// Whether one place alone is asked about.
    pub(in crate::check) fn one_place(&self) -> bool {
        self.ix.log.as_ref().is_some_and(|l| l.within.is_some())
    }

    /// `path` is the type `t`, in an expression.
    pub(in crate::check) fn saw_type_at(&self, path: &[&'a str], args: &[Ty], t: Option<&Ty>) {
        if self.ix.log.is_none() {
            return;
        }
        let Some(t) = t else { return };
        let sure = self.how(true);
        if let [one] = path {
            match t {
                Ty::Param(p) if **p == **one => return self.ix.saw_type_param(self.place.file, one, &self.place),
                Ty::Prim(p) if Prim::of(one) == Some(*p) => return self.ix.saw_prim(self.place.file, one, *p),
                Ty::Named(id, args) if *one == "Self" => return self.ix.saw_type(self.place.file, one, *id, args, sure),
                _ => {}
            }
        }
        let mut all = vec![Vec::new(); path.len()];
        if let Some(last) = all.last_mut() {
            *last = args.to_vec();
        }
        self.ix.saw_path(path, &all, &self.place, sure);
    }

    /// The name of a member alone, in an expression.
    pub(in crate::check) fn saw_bare(&self, s: Span, m: &Mem<'a>) {
        let alone = !matches!(m.m, Member::Method { .. }) || self.bare_members(self.text(s)).is_some_and(|m| m.0.len() == 1);
        self.saw_member(s, m, alone);
    }

    /// `nameof(a.b)`
    pub(in crate::check) fn saw_named(&mut self, e: &'a Expr) {
        match e {
            Expr::Ident(s) => {
                let n = self.text(*s);
                self.caret_name(*s);
                if self.find_local(n).is_some() {
                    self.saw_local(*s);
                } else if let Some((m, _)) = self.bare_member(n) {
                    self.saw_bare(*s, &m);
                } else if self.type_expr(e).is_none() {
                    self.ix.saw_spaces(self.place.file, &[n], &self.place);
                }
            }
            Expr::Member { base, name, .. } => {
                let b = self.quietly(|c| c.expr(base, &Ty::Unknown));
                self.caret_member(&b, base, *name);
                self.saw_after_dot(&b, base, *name);
                if self.type_expr_member(base, *name).is_none() && !self.has_ref(*name) {
                    let mut path = Vec::new();
                    if dotted(e, self.src, &mut path) {
                        self.ix.saw_spaces(self.place.file, &path, &self.place);
                    }
                }
            }
            Expr::Generic { .. } => {
                self.type_expr(e);
            }
            _ => {}
        }
    }

    fn has_ref(&self, s: Span) -> bool {
        self.ix.log.as_ref().is_some_and(|l| l.refs.borrow().get(&(self.place.file as u32, s.lo)).is_some_and(|r| !r.guess))
    }

    /// `b.name`: what it is where only the compiler has such a member, and
    /// otherwise what is said before more is known.
    pub(in crate::check) fn saw_after_dot(&self, b: &Val, base: &'a Expr, name: Span) {
        let _ = base;
        if self.has_ref(name) {
            return;
        }
        let n = self.text(name);
        let t = match &b.ty {
            Ty::Meta(t) | Ty::Ptr(t) => &**t,
            t => t,
        };
        let on = match t {
            Ty::Prim(p) => self.ix.corlib_ty(p.struct_name()),
            Ty::Nullable(of) => match self.ix.corlib("Nullable") {
                Some(id) => self.ix.named(id, vec![(**of).clone()]),
                None => return,
            },
            Ty::Array(of, _) | Ty::Sized(of, _) => {
                let what = if matches!(n, "Count" | "Length" | "Ptr" | "IsEmpty") { What::Property } else { What::Method };
                let of = self.ix.show(of);
                // (ArrayMore.bf)
                if let Some(id) = self.ix.corlib("ArrayOps")
                    && let Some(m) = self.ix.own(id, &[], n).first()
                {
                    return self.saw_member(name, m, true);
                }
                let text = match n {
                    "Count" | "Length" => format!("int {n}"),
                    "GetLength" => "int GetLength(int dim)".to_string(),
                    "GetEnumerator" => format!("Span<{of}>.Enumerator GetEnumerator()"),
                    "Ptr" => format!("{of}* Ptr"),
                    "IsEmpty" => "bool IsEmpty".to_string(),
                    _ => return,
                };
                return self.saw_built_in(name, what, text, self.ix.show(t));
            }
            Ty::Tuple(e) => {
                let Some((i, (_, t))) = e.iter().enumerate().find(|(i, (m, _))| m.as_deref() == Some(n) || n.parse() == Ok(*i)) else { return };
                let _ = i;
                return self.saw_built_in(name, What::Field, format!("{} {n}", self.ix.show(t)), self.ix.show(&b.ty));
            }
            Ty::Fn { .. } | Ty::Event(_) => return self.saw_built_in(name, What::Method, n.to_string(), self.ix.show(t)),
            Ty::Param(p) => {
                let all = self.asked_members(p, n);
                if let Some(m) = all.first() {
                    self.saw_member(name, m, all.len() == 1);
                }
                return;
            }
            t => t.clone(),
        };
        let all = self.ix.members(&on, n).0;
        let all = if all.is_empty() { self.ix.methods(&on, n) } else { all };
        if let Some(m) = all.first() {
            return self.saw_member(name, m, all.len() == 1);
        }
        // What the compiler gives an enum, and any object.
        let Ty::Named(id, _) = &on else { return };
        // (`Outer<int>.Inner`)
        let of = self.ix.bases_deep(*id);
        let inner = self.ix.by_name.get(n).and_then(|l| l.iter().copied().find(|&i| self.ix.decls[i].outer.is_some_and(|o| of.contains(&o))));
        if let Some(i) = inner {
            return self.ix.saw_type(self.place.file, n, i, &[], self.how(true));
        }
        let d = &self.ix.decls[*id];
        let of = self.ix.show(&on);
        let told = match n {
            "HasFlag" if d.is(TypeKind::Enum) => Some((What::Method, format!("bool HasFlag({of} flag)"))),
            "Underlying" if d.is(TypeKind::Enum) => Some((What::Property, "int Underlying { get; }".to_string())),
            "ToString" => Some((What::Method, "void ToString(String strBuffer)".to_string())),
            "GetType" => Some((What::Method, "Type GetType()".to_string())),
            "GetCustomAttribute" => Some((What::Method, "Result<T> GetCustomAttribute<T>()".to_string())),
            "HasCustomAttribute" => Some((What::Method, "bool HasCustomAttribute<T>()".to_string())),
            "GetCustomAttributes" => Some((What::Method, "CustomAttributes<T> GetCustomAttributes<T>()".to_string())),
            "CallerLineNum" | "CallerFilePath" | "CallerFileName" | "CallerFileDir" | "CallerMemberName" | "CallerExpression" | "CallerProject" | "CallerType" | "TimeLocal"
                if !self.ix.files[d.file].user =>
            {
                Some((What::Const, n.to_string()))
            }
            _ => None,
        };
        if let Some((what, text)) = told {
            self.saw_built_in(name, what, text, of);
        }
    }

    /// `new T()..M(1)`, where the checker reads the `new T()` alone.
    pub(in crate::check) fn saw_cascade(&mut self, on: &Val, base: &'a Expr, callee: &'a Expr, name: Span, args: &'a [Expr]) {
        self.caret_member(on, base, name);
        let Expr::Member { .. } = callee else { return };
        let mems = match &on.ty {
            Ty::Ptr(t) => self.ix.methods(t, self.text(name)),
            t => self.ix.methods(t, self.text(name)),
        };
        let cands = self.as_cands(mems, &[]);
        if cands.is_empty() {
            return self.saw_after_dot(on, base, name);
        }
        self.quiet += 1;
        let vals = self.given(&cands, args);
        let i = self.resolve_call(&cands, args, &vals, false, "", name);
        self.quiet -= 1;
        self.saw_cands(&cands, self.text(name), args, 0, i);
        match i {
            Some(i) => self.saw_called(name, &cands[i], args, &self.bind_targs(&cands[i], &vals), true),
            None => self.saw_called(name, &cands[0], args, &[], cands.len() == 1),
        }
    }

    /// `mixin M(int a) { … }` in a method: lowering reads it where it is used.
    pub(in crate::check) fn saw_inner_mixin(&mut self, gps: &'a [newbf_parser::GenericParam], params: &'a [Param], body: &'a newbf_parser::Stmt) {
        self.bound_is(What::Inner);
        let (n, had) = (self.locals.len(), self.place.gps.len());
        self.place.gps.extend(gps.iter().map(|g| g.name.text(self.src)));
        gps.iter().for_each(|g| self.saw_own(g.name, What::TypeParam));
        let method = self.method.clone();
        self.method.nested = true;
        self.quiet += 1;
        for p in params {
            if let Some(name) = p.name {
                let t = self.ix.ty(&p.ty, &self.place);
                self.bind(self.text(name), Val::of(t), crate::check::infer::LocalKind::Var);
                self.bound_is(What::Param);
            }
        }
        self.stmt(body);
        self.quiet -= 1;
        self.method = method;
        self.locals.truncate(n);
        self.place.gps.truncate(had);
    }

    /// `break outer;`: the `outer:` before it.
    pub(in crate::check) fn saw_label(&mut self, s: Span) {
        if self.ix.log.is_none() {
            return;
        }
        let n = self.text(s);
        let before = &self.src[..s.lo as usize];
        let is = |&(i, _): &(usize, &str)| !before[..i].ends_with(is_word) && before[i + n.len()..].trim_start().starts_with(':');
        let Some((i, _)) = before.rmatch_indices(n).find(is) else { return };
        let label = &before[i..i + n.len()];
        let at = self.ix.at_of(self.place.file, label);
        self.ix.saw(self.place.file, label, What::Label, at, OWN);
        self.ix.saw(self.place.file, n, What::Label, at, SURE);
        for n in [label, n] {
            if self.ix.focused(self.place.file, n, SURE + 1) {
                self.ix.tell(SURE, Told { text: format!("{n}:"), of: "a label".into(), at, ..Told::default() });
            }
        }
    }

    /// A static member is named after a name that is a value's and its type's:
    /// the type is meant.
    pub(in crate::check) fn saw_the_type(&mut self, base: &'a Expr) -> bool {
        if self.ix.log.is_some()
            && let Expr::Ident(s) = base
            && let Some(t) = self.type_expr(base)
            && let Ty::Named(id, _) = match t {
                Ty::Meta(t) => (*t).clone(),
                t => t,
            }
        {
            let n = self.text(*s);
            self.ix.saw_type(self.place.file, n, id, &[], super::OWN);
            return true;
        }
        false
    }

    /// The `a` of `(a: 1, b: 2)`.
    pub(in crate::check) fn saw_part(&self, s: Span) {
        if self.ix.log.is_some() {
            self.saw_built_in(s, What::Field, self.text(s).to_string(), "a tuple".into());
        }
    }

    /// `new:alloc T()`
    pub(in crate::check) fn saw_qualifier(&mut self, q: Option<Span>) {
        let (Some(_), Some(q)) = (&self.ix.log, q) else { return };
        let text = self.text(q);
        let at = text.len() - text.trim_start_matches(|c| !is_word(c)).len();
        let n = &text[at..];
        let n = &n[..n.find(|c| !is_word(c)).unwrap_or(n.len())];
        let s = Span { lo: q.lo + at as u32, hi: q.lo + (at + n.len()) as u32, ..q };
        if n.is_empty() {
            return;
        }
        self.caret_name(s);
        if self.find_local(n).is_some() {
            self.saw_local(s);
        } else if let Some((m, _)) = self.bare_member(n) {
            self.saw_bare(s, &m);
        }
    }

    /// `@x` in a loop over something: the `x`'s enumerator.
    pub(in crate::check) fn saw_enumerator(&self, s: Span) {
        if self.ix.log.is_none() {
            return;
        }
        let n = self.text(s);
        let Some(l) = n.strip_prefix('@').and_then(|n| self.find_local(n)) else { return };
        let at = self.ix.at_of(self.place.file, l.name);
        let sure = self.how(true);
        self.ix.saw(self.place.file, n, What::Local, at, sure);
        if self.ix.focused(self.place.file, n, sure + 1) {
            self.ix.tell(sure, Told { text: format!("var {n}"), of: format!("the enumerator of the loop over `{}`", l.name), at, ..Told::default() });
        }
    }

    /// What the compiler itself gives a value.
    fn saw_built_in(&self, s: Span, what: What, text: String, of: String) {
        let sure = self.how(true);
        let n = self.text(s);
        self.ix.saw(self.place.file, n, what, None, sure);
        if self.ix.focused(self.place.file, n, sure + 1) {
            self.ix.tell(sure, Told { text, of, ..Told::default() });
        }
    }

    /// The name of what is called, where the checker had no need to find it.
    pub(in crate::check) fn saw_else(&mut self, callee: &'a Expr, args: &'a [Expr]) {
        if self.ix.log.is_none() {
            return;
        }
        let core = match callee {
            Expr::Generic { base, .. } => &**base,
            c => c,
        };
        let name = match core {
            Expr::Member { name, .. } | Expr::Ident(name) => *name,
            _ => return,
        };
        let told = self.ix.log.as_ref().is_some_and(|l| l.refs.borrow().contains_key(&(self.place.file as u32, name.lo)));
        if told {
            return;
        }
        match core {
            Expr::Member { base, .. } => {
                let b = self.quietly(|c| c.expr(base, &Ty::Unknown));
                // (`Enum.Parse<E>(s)`)
                if let Expr::Ident(e) = &**base
                    && self.text(*e) == "Enum"
                    && b.ty.is_unknown()
                {
                    self.ix.saw_compilers(self.place.file, self.text(*e));
                    return self.saw_built_in(name, What::Method, format!("{}<T>(…)", self.text(name)), "Enum".into());
                }
                self.saw_after_dot(&b, base, name);
                // (`f.HasFlag(.X)`)
                if let (Ty::Named(id, _), "HasFlag", [a]) = (&b.ty, self.text(name), args)
                    && self.ix.decls[*id].is(TypeKind::Enum)
                {
                    let t = b.ty.clone();
                    self.quietly(|c| c.expr(a, &t));
                }
                // (`Enum.GetValues<E>()`, `x.GetType()`: any object's.)
                if !self.has_ref(name) {
                    let all = self.ix.members(&self.ix.corlib_ty("Object"), self.text(name)).0;
                    if let Some(m) = all.first()
                        && !b.ty.is_unknown()
                    {
                        self.saw_member(name, m, all.len() == 1);
                    }
                }
            }
            _ => {
                let n = self.text(name);
                if self.find_local(n).is_some() {
                    self.saw_local(name);
                } else if let Some((m, _)) = self.bare_member(n) {
                    self.saw_bare(name, &m);
                } else if !matches!(n, "default" | "nameof" | "comptype" | "rettype" | "decltype" | "alloctype" | "typeof" | "sizeof") {
                    // (`GetType()`, `ToString(s)` of this object.)
                    let all = self.ix.members(&self.ix.corlib_ty("Object"), n).0;
                    if let Some(m) = all.first() {
                        self.saw_member(name, m, all.len() == 1);
                    }
                }
            }
        }
    }

    /// What is being called may be what is being written.
    pub(in crate::check) fn caret_callee(&mut self, callee: &'a Expr, want: &Ty) {
        let core = match callee {
            Expr::Generic { base, .. } => &**base,
            c => c,
        };
        match core {
            Expr::Ident(s) => self.caret_name(*s),
            Expr::DotIdent { name, .. } => self.caret_dot(*name, want),
            Expr::Member { base, name, .. } if self.ix.is_caret(self.place.file, self.text(*name)) => {
                let b = self.quietly(|c| c.expr(base, &Ty::Unknown));
                self.caret_member(&b, base, *name);
            }
            _ => {}
        }
    }

    /// `A.B.name`, where a type is wanted.
    pub(in crate::check) fn caret_path(&self, base: &'a Expr, name: Span) {
        let mut path = Vec::new();
        if self.ix.is_caret(self.place.file, self.text(name)) && dotted(base, self.src, &mut path) {
            path.push(self.text(name));
            self.ix.caret_type(&path, &self.place);
        }
    }

    /// `case .Name(…)` of an `on`.
    pub(in crate::check) fn saw_pattern(&mut self, callee: &'a Expr, on: &Ty, args: &'a [Expr]) {
        let (name, base) = match callee {
            Expr::DotIdent { name, .. } => (*name, None),
            Expr::Member { name, base, .. } => (*name, Some(&**base)),
            Expr::Ident(name) => (*name, None),
            _ => return,
        };
        if let Expr::DotIdent { .. } = callee {
            self.caret_dot(name, on);
        }
        if let Some(b) = base {
            self.expr(callee, &Ty::Unknown);
            let _ = b;
        }
        let Ty::Named(id, targs) = on else { return };
        if let Some(m) = self.ix.own(*id, targs, self.text(name)).first() {
            self.saw_member(name, m, true);
        }
        self.saw_case(on, self.text(name), args);
    }

    /// A member of what `where` asks of `p` is called.
    pub(in crate::check) fn saw_asked(&self, p: &str, name: Span, args: &'a [Expr]) {
        let all = self.asked_members(p, self.text(name));
        let cands = self.as_cands(all, &[]);
        self.saw_cands(&cands, self.text(name), args, 0, if cands.len() == 1 { Some(0) } else { None });
        let mut fit = cands.iter().filter(|c| c.params.len() == args.len());
        if let Some(c) = fit.next() {
            self.saw_called(name, c, args, &[], fit.next().is_none());
        }
    }

    /// The `i`th of the local functions called `n` is meant.
    pub(in crate::check) fn saw_inner(&self, n: &'a str, call: Span, i: usize) {
        let Some(log) = &self.ix.log else { return };
        let Some(l) = self.locals.iter().filter(|l| l.name == n).nth(i) else { return };
        let at = self.ix.at_of(self.place.file, l.name);
        let here = &self.src[call.lo as usize..][..n.len()];
        let sure = self.how(true);
        let key = (self.place.file as u32, call.lo);
        log.refs.borrow_mut().remove(&key);
        self.ix.saw(self.place.file, here, What::Inner, at, sure);
        if log.focus == Some(key) {
            self.ix.tell(sure, self.told_local(l, What::Inner, at));
        }
    }

    /// `new T(…)`, `scope .(…)`, `: this(…)`: the constructors, and the one
    /// that is meant.
    pub(in crate::check) fn saw_construct(&self, t: &Ty, cands: &[Cand<'a>], chosen: Option<usize>, args: &'a [Expr]) {
        self.saw_cands(cands, &self.ix.show(t), args, 0, chosen);
        let i = chosen.or((cands.len() == 1).then_some(0));
        if let Some(c) = i.map(|i| &cands[i]) {
            self.saw_names(c.params, c.mem.part.file, args, true);
            self.saw_made(t, &c.mem);
        }
    }
}
