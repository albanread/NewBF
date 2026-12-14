//! What may be changed, what may be used from where, and what may be made.

use newbf_lexer::Span;
use newbf_parser::{AccessorKind, Expr, Member, MethodBody, Modifier, SwitchArm, TypeKind, UnOp};

use super::infer::{Checker, LocalKind};
use super::ty::{Mem, Ty, has, modifiers};

impl<'a> Checker<'a, '_> {
    /// Whether the member may be named here (`private`, `protected`).
    pub fn can_use(&self, m: &Mem<'a>, through: &Ty) -> bool {
        if matches!(m.m, Member::EnumCase { .. }) {
            return true;
        }
        let mods = modifiers(m.m);
        let user = self.ix.files[m.part.file].user;
        if has(mods, Modifier::Public) || has(mods, Modifier::Internal) {
            return true;
        }
        let said = has(mods, Modifier::Private) || has(mods, Modifier::Protected);
        // What says nothing is private, but public in an interface. (The
        // corlib is not held to that.)
        if !said && (!user || self.ix.decls[m.owner].is(TypeKind::Interface)) {
            return true;
        }
        // An implementation written with its interface's name.
        if matches!(m.m, Member::Method { explicit_iface: Some(_), .. } | Member::Property { explicit_iface: Some(_), .. }) {
            return true;
        }
        let Some(here) = self.place.decl else { return true };
        // The type itself, and the types in it.
        if self.ix.chain(Some(here)).any(|i| i == m.owner) {
            return true;
        }
        // (What a file's own `static { }` holds.)
        if self.ix.decls[m.owner].name.starts_with('{') {
            let ns = &self.ix.decls[m.owner].ns;
            return m.part.file == self.place.file || self.place.ns.starts_with(&**ns);
        }
        if has(mods, Modifier::Protected) {
            // A constructor: only to derive from the type, not to make one.
            if matches!(m.m, Member::Constructor { .. }) {
                return self.chaining;
            }
            return self.ix.chain(Some(here)).any(|i| {
                let b = self.ix.bases_deep(i);
                // Through a value: one of this type, or derived from it.
                b.contains(&m.owner)
                    && match through {
                        Ty::Named(t, _) => self.ix.bases_deep(*t).contains(&i) || has(mods, Modifier::Static),
                        _ => true,
                    }
            });
        }
        false
    }

    pub fn accessible(&mut self, m: &Mem<'a>, name: Span, through: &Ty) {
        // N42: a type and its extension may each declare a field of one name,
        // but nothing that sees both can say which it means.
        if self.ix.decls[m.owner].parts.len() > 1 && matches!(m.m, Member::Field { .. }) {
            let n = super::ty::member_name(m.m, self.ix.src(m.part.file)).unwrap_or("");
            let all = self.ix.own(m.owner, &[], n);
            if let [a, b, ..] = &all.iter().filter(|m| matches!(m.m, Member::Field { .. })).collect::<Vec<_>>()[..]
                && !std::ptr::eq(a.part.td, b.part.td)
            {
                let place = |m: &Mem<'a>| {
                    let f = &self.ix.files[m.part.file];
                    format!("{}:{}", f.name, crate::lower::line_of(f.src, m.m.span()))
                };
                let message = format!("ambiguous: `{}` has a field `{n}` at {} and another at {}", self.ix.decls[m.owner].name, place(a), place(b));
                self.refuse(name, message);
                return;
            }
        }
        self.mark_use(m, name);
        if self.can_use(m, through) || self.is_friend(name) {
            return;
        }
        let src = self.ix.src(m.part.file);
        let what = if has(modifiers(m.m), Modifier::Protected) { "protected" } else { "private" };
        let owner = self.ix.decls[m.owner].name;
        let message = match m.m {
            Member::Constructor { .. } => format!("the constructor of `{owner}` is {what}"),
            _ => {
                let n = super::ty::member_name(m.m, src).unwrap_or("");
                let said = has(modifiers(m.m), Modifier::Private) || what == "protected";
                let hint = if said { "" } else { " (a member is private unless it says `public`)" };
                format!("`{owner}.{n}` is {what}{hint}")
            }
        };
        self.refuse(name, message);
    }

    /// `e` is about to be changed.
    pub fn modify(&mut self, e: &'a Expr) {
        match e {
            Expr::Paren { inner, .. } => self.modify(inner),
            Expr::Ident(s) => self.modify_name(*s),
            Expr::Member { base, name, conditional: false, .. } => {
                let b = self.quietly(|c| c.expr(base, &Ty::Unknown));
                let (t, by_value) = match &b.ty {
                    Ty::Meta(t) => ((**t).clone(), false),
                    Ty::Ptr(t) => ((**t).clone(), false),
                    t => (t.clone(), matches!(t, Ty::Named(i, _) if self.ix.decls[*i].is_value()) || matches!(t, Ty::Tuple(_))),
                };
                if matches!(t, Ty::Named(..)) {
                    let (m, _) = self.ix.members(&t, self.text(*name));
                    if let Some(m) = m.into_iter().next() {
                        let this = matches!(**base, Expr::This(_));
                        if !self.modify_member(&m, *name, this) {
                            return;
                        }
                        // A property's setter is called on the value.
                        if by_value && matches!(m.m, Member::Property { .. }) && !self.set_is_mut(&m) {
                            return;
                        }
                    } else {
                        return;
                    }
                }
                if by_value {
                    self.modify_value(base);
                }
            }
            Expr::Index { base, .. } => {
                let b = self.quietly(|c| c.expr(base, &Ty::Unknown));
                if matches!(b.ty, Ty::Sized(..)) {
                    self.modify_value(base);
                }
            }
            _ => {}
        }
    }

    /// The value `e` holds is changed, not only what it points to.
    pub fn modify_value(&mut self, e: &'a Expr) {
        match e {
            Expr::This(s) => {
                let is_struct = self.place.decl.is_some_and(|d| self.ix.decls[d].is_value());
                if is_struct && !self.method.is_mut && !self.method.is_ctor && !self.method.nested && !self.method.is_static {
                    self.refuse(*s, "cannot change `this`: the method is not `mut`".into());
                }
            }
            Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. } | Expr::Paren { .. } => {
                let t = self.quietly(|c| c.expr(e, &Ty::Unknown)).ty;
                // What an object or a pointer leads to is another matter.
                let value = match &t {
                    Ty::Named(i, _) => self.ix.decls[*i].is_value(),
                    Ty::Tuple(_) | Ty::Sized(..) => true,
                    _ => false,
                };
                // (A `let` of a struct that is a pointer or a view inside:
                // `span[0] = 1` does not come here.)
                if value {
                    self.modify(e);
                }
            }
            Expr::Unary { op: UnOp::Deref, .. } => {}
            _ => {}
        }
    }

    fn modify_name(&mut self, s: Span) {
        let n = self.text(s);
        if let Some(l) = self.find_local(n) {
            let message = match l.kind {
                LocalKind::Var => return,
                LocalKind::Let => format!("cannot change `{n}`: it is a `let`, or a constant"),
                LocalKind::Param => format!(
                    "cannot change the parameter `{n}`: make it a `ref`, or write `var {n};` first to have a copy of your own"
                ),
            };
            self.refuse(s, message);
            return;
        }
        if let Some((m, _)) = self.bare_member(n) {
            self.modify_member(&m, s, true);
        }
    }

    /// Whether a property is one whose storage the compiler makes.
    fn auto(&self, m: &Mem<'a>) -> bool {
        matches!(m.m, Member::Property { accessors, .. } if !accessors.is_empty() && accessors.iter().all(|a| matches!(a.body, MethodBody::None)))
    }

    /// Whether a property's `set` changes the struct it is of: `set mut`, or
    /// one whose storage the compiler makes.
    fn set_is_mut(&self, m: &Mem<'a>) -> bool {
        let Member::Property { accessors, .. } = m.m else { return false };
        self.auto(m) || accessors.iter().any(|a| a.kind == AccessorKind::Set && has(&a.modifiers, Modifier::Mut))
    }

    /// Whether the member itself can be changed; says why not. `own`: it is
    /// named without an object, or of `this`.
    fn modify_member(&mut self, m: &Mem<'a>, name: Span, own: bool) -> bool {
        let n = self.text(name);
        let owner = self.ix.decls[m.owner].name;
        let mods = modifiers(m.m);
        let in_ctor = own && self.method.is_ctor && !self.method.nested && self.place.decl == Some(m.owner);
        let message = match m.m {
            _ if has(mods, Modifier::Const) => format!("cannot change `{owner}.{n}`: it is `const`"),
            // (A friend may: upstream looks at who asks first.)
            Member::Field { .. } if has(mods, Modifier::ReadOnly) && !in_ctor => {
                format!("cannot change `{owner}.{n}`: it is `readonly`, and only a constructor may set it")
            }
            Member::EnumCase { .. } => format!("cannot change `{owner}.{n}`: it is a case of an enum"),
            Member::Property { accessors, .. } if !has(mods, Modifier::Ref) => {
                let set = accessors.iter().find(|a| a.kind == AccessorKind::Set);
                match set {
                    None if self.auto(m) && !in_ctor && !self.ix.decls[m.owner].is(TypeKind::Interface) => {
                        format!("cannot change `{owner}.{n}`: it has no `set`, and only a constructor may set it")
                    }
                    Some(a) if has(&a.modifiers, Modifier::Private) && !self.is_friend(name) => {
                        let inside = self.ix.chain(self.place.decl).any(|i| i == m.owner);
                        if inside {
                            return self.modify_this(m, name, own);
                        }
                        format!("the `set` of `{owner}.{n}` is private")
                    }
                    Some(a) if has(&a.modifiers, Modifier::Protected) && !self.is_friend(name) => {
                        let inside = self.ix.chain(self.place.decl).any(|i| self.ix.bases_deep(i).contains(&m.owner));
                        if inside {
                            return true;
                        }
                        format!("the `set` of `{owner}.{n}` is protected")
                    }
                    _ => return self.modify_this(m, name, own),
                }
            }
            _ => return self.modify_this(m, name, own),
        };
        self.refuse(name, message);
        false
    }

    /// A field of `this` in a struct: only in a method that is `mut`.
    fn modify_this(&mut self, m: &Mem<'a>, name: Span, own: bool) -> bool {
        if !own || has(modifiers(m.m), Modifier::Static) || self.method.is_mut || self.method.is_ctor || self.method.nested || self.method.is_static {
            return true;
        }
        // (The type around, whose fields a nested type cannot reach anyway.)
        if !self.place.decl.is_some_and(|d| self.ix.decls[d].is_value() && self.ix.bases_deep(d).contains(&m.owner)) {
            return true;
        }
        if matches!(m.m, Member::Property { .. }) && !self.set_is_mut(m) {
            return true;
        }
        let (n, owner) = (self.text(name), self.ix.decls[m.owner].name);
        self.refuse(name, format!("cannot change `{owner}.{n}` in a method of a struct that is not `mut`"));
        false
    }

    /// N43: `M()`, where `M` is `mut` and the method it is called in is not.
    pub fn mut_of_this(&mut self, m: &Mem<'a>, name: Span) {
        if has(modifiers(m.m), Modifier::Static) || self.method.is_mut || self.method.is_ctor || self.method.nested || self.method.is_static {
            return;
        }
        if self.place.decl.is_some_and(|d| self.ix.decls[d].is_value() && self.ix.bases_deep(d).contains(&m.owner)) {
            let n = self.text(name);
            self.refuse(name, format!("`{n}` is `mut`, so it may change `this`: the method that calls it has to be `mut` too"));
        }
    }

    /// N43: whether a property's only `get` is `mut`.
    pub fn only_mut(&self, m: &Mem<'a>) -> bool {
        let Member::Property { accessors, modifiers, .. } = m.m else { return false };
        let mut gets = accessors.iter().filter(|a| a.kind == AccessorKind::Get).peekable();
        !has(modifiers, Modifier::Static) && gets.peek().is_some() && gets.all(|a| has(&a.modifiers, Modifier::Mut))
    }

    /// `new T()` of a type nobody can make.
    pub fn makes_abstract(&mut self, id: usize, at: Span) {
        let d = &self.ix.decls[id];
        let Some(td) = d.td() else { return };
        let why = if td.kind == TypeKind::Interface {
            "it is an interface"
        } else if has(&td.modifiers, Modifier::Abstract) {
            "it is abstract"
        } else if td.kind == TypeKind::Class && has(&td.modifiers, Modifier::Static) {
            "it is static"
        } else {
            return;
        };
        let name = d.name;
        self.refuse(at, format!("cannot make a `{name}`: {why}"));
    }

    /// A `switch` on an enum, without a `default`, has an arm for every case.
    pub fn exhaustive(&mut self, span: Span, on: &Ty, arms: &'a [SwitchArm]) {
        let Ty::Named(id, args) = on else { return };
        if !self.ix.decls[*id].is(TypeKind::Enum) || arms.iter().any(|a| a.pattern.is_none()) {
            return;
        }
        let payload = self.ix.has_payload(*id);
        let mut names: Vec<(&'a str, Option<&'a Expr>)> = Vec::new();
        for p in &self.ix.decls[*id].parts {
            let src = self.ix.src(p.file);
            for m in &p.td.members {
                if let Member::EnumCase { name, value, .. } = m {
                    names.push((name.text(src), value.as_ref()));
                }
            }
        }
        // Two cases of one number: one arm does for both.
        let same = |n: &str, v: Option<&Expr>, seen: &[&str]| {
            v.is_some_and(|v| match v {
                Expr::Ident(s) => seen.contains(&self.ix.src(self.ix.decls[*id].file).get(s.lo as usize..s.hi as usize).unwrap_or("")),
                Expr::DotIdent { name, .. } | Expr::Member { name, .. } => {
                    seen.contains(&self.ix.src(self.ix.decls[*id].file).get(name.lo as usize..name.hi as usize).unwrap_or(""))
                }
                Expr::Int(_) => {
                    let _ = n;
                    false
                }
                // A number worked out: not known here.
                _ => true,
            })
        };
        let mut seen: Vec<&str> = Vec::new();
        for a in arms {
            for p in a.pattern.iter().chain(&a.extra) {
                if crate::lower::when_pattern(p, self.src) {
                    continue;
                }
                let (name, args) = match p {
                    Expr::DotIdent { name, .. } | Expr::Member { name, .. } | Expr::Ident(name) => (self.text(*name), &[][..]),
                    Expr::Call { callee, args, .. } => match &**callee {
                        Expr::DotIdent { name, .. } | Expr::Member { name, .. } | Expr::Ident(name) => (self.text(*name), &args[..]),
                        _ => return,
                    },
                    // `case let x:` or a value of its own.
                    _ => return,
                };
                if !names.iter().any(|(n, _)| *n == name) {
                    // A name that stands for every case, or for one by value.
                    return;
                }
                // With a condition, or a value in it, it is not for all.
                let word = matches!(p, Expr::Call { callee, .. } if self.word_before_case(callee).is_some());
                let whole = a.guard.is_none() && args.iter().all(|x| self.takes_any(x) || word && matches!(x, Expr::Ident(_)));
                if whole {
                    seen.push(name);
                }
            }
        }
        let _ = args;
        let missing: Vec<&str> =
            names.iter().filter(|(n, v)| !seen.contains(n) && (payload || !same(n, *v, &seen))).map(|(n, _)| *n).collect();
        // Cases given the same number.
        let number = |v: Option<&'a Expr>| match v {
            Some(Expr::Int(s)) => Some(s.text(self.ix.src(self.ix.decls[*id].file))),
            _ => None,
        };
        let missing: Vec<&str> = missing
            .into_iter()
            .filter(|m| {
                let v = names.iter().find(|(n, _)| n == m).and_then(|(_, v)| number(*v));
                v.is_none() || !names.iter().any(|(n, w)| seen.contains(n) && number(*w) == v)
            })
            .collect();
        if missing.is_empty() || names.is_empty() {
            return;
        }
        self.left_cases(span, &missing);
        let list = missing.iter().take(4).map(|m| format!("`.{m}`")).collect::<Vec<_>>().join(", ");
        let more = if missing.len() > 4 { format!(" and {} more", missing.len() - 4) } else { String::new() };
        let t = self.ix.show(on);
        self.refuse(span, format!("the `switch` leaves out {list}{more} of `{t}`: add the arm, or a `default`"));
    }

    /// A pattern that every value fits.
    fn takes_any(&self, p: &Expr) -> bool {
        match p {
            Expr::Ident(s) => {
                self.text(*s) == "?" || self.text(*s) == "_" || self.after_word(*s, "let") || self.after_word(*s, "var") || self.after_word(*s, "ref") || {
                    // `int x`
                    let rest = self.src.get(s.hi as usize..).unwrap_or("").trim_start();
                    rest.starts_with(|c: char| c.is_alphabetic() || c == '_')
                }
            }
            Expr::CondDecl { .. } => true,
            Expr::Prefix { .. } => true,
            Expr::Tuple { elems, .. } => elems.iter().all(|e| self.takes_any(e)),
            _ => false,
        }
    }
}
