//! What a type must have: the types it names, the methods its interfaces and
//! its abstract bases ask for.

use super::conv::Tri;
use newbf_lexer::Span;
use newbf_parser::{Expr, Member, MethodBody, Modifier, Param, Type, TypeKind};

use super::infer::Checker;
use super::ty::{Found, Mem, Part, Ty, has, modifiers};

/// Types of upstream's corlib that ours lacks. (The compiler makes a few of
/// them itself.)
const UPSTREAM: &str = include_str!("upstream_types.txt");

impl<'a> Checker<'a, '_> {
    /// `new Nam()`: no type is called that.
    pub fn no_made_type(&mut self, made: &'a Expr) {
        let (core, n) = match made {
            Expr::Generic { base, args, .. } => (&**base, args.len()),
            e => (e, 0),
        };
        if let Expr::Ident(name) = core
            && self.miscounted(*name, n)
        {
            return;
        }
        let (Expr::Ident(name) | Expr::Member { name, .. }) = core else { return };
        let mut e = core;
        while let Expr::Member { base, .. } = e {
            e = &**base;
        }
        let Expr::Ident(first) = e else { return };
        let (n, first) = (self.text(*name), self.text(*first));
        if !self.ix.is_named(n) && self.find_local(first).is_none() && self.bare_member(first).is_none() {
            self.no_type(core.span(), *name);
        }
    }

    /// N43: whether `name` is a type that does not take `n` type arguments,
    /// which is said.
    pub fn miscounted(&mut self, name: Span, n: usize) -> bool {
        let s = self.text(name);
        let Some(ids) = self.ix.by_name.get(s) else { return false };
        let known = |&i: &usize| {
            let d = &self.ix.decls[i];
            d.td().is_some_and(|t| t.kind != TypeKind::Extension) && d.outer.is_none_or(|o| self.ix.decls[o].gps.is_empty()) && d.gps.len() != n
        };
        if ids.is_empty()
            || !ids.iter().all(known)
            || n == 0 && (self.src[name.hi as usize..].trim_start().starts_with('<') || self.ix.chain(self.place.decl).any(|i| ids.contains(&i)))
            || self.find_local(s).is_some()
            || self.bare_member(s).is_some()
            || self.ix.decls.iter().any(|d| d.ns.split('.').any(|n| n == s))
        {
            return false;
        }
        let mut takes: Vec<usize> = ids.iter().map(|&i| self.ix.decls[i].gps.len()).collect();
        takes.sort_unstable();
        takes.dedup();
        let text = takes.iter().map(|k| if *k == 0 { "none".to_string() } else { k.to_string() }).collect::<Vec<_>>().join(" or ");
        let m = match (&takes[..], n) {
            ([0], _) => format!("`{s}` is no generic type, and takes no type arguments"),
            ([1], _) => format!("`{s}` takes 1 type argument, not {}", if n == 0 { "none".into() } else { n.to_string() }),
            _ => format!("`{s}` takes {text} type arguments, not {}", if n == 0 { "none".into() } else { n.to_string() }),
        };
        self.refuse(name, m);
        true
    }

    pub fn no_type(&mut self, at: Span, name: Span) {
        if self.corlib_base() {
            return;
        }
        self.say_no_type(at, name);
    }

    fn say_no_type(&mut self, at: Span, name: Span) {
        let n = self.text(name);
        if !self.names_type(Some(name)) || matches!(n, "var" | "let") {
            return;
        }
        match UPSTREAM.lines().find(|l| l.strip_prefix('-').unwrap_or(l) == n) {
            None => {
                let hint = match n {
                    "string" => Some("String"),
                    "object" => Some("Object"),
                    "char" => Some("char8"),
                    "byte" => Some("uint8"),
                    "sbyte" => Some("int8"),
                    "short" => Some("int16"),
                    "ushort" => Some("uint16"),
                    "long" => Some("int64"),
                    "ulong" => Some("uint64"),
                    "boolean" => Some("bool"),
                    _ => self.ix.like_type(n),
                };
                let hint = hint.map_or(String::new(), |h| format!(": is it `{h}`?"));
                self.refuse(at, format!("the type `{n}` does not exist{hint}"));
            }
            Some(l) if l.starts_with('-') => self.refuse(at, format!("NewBF's corlib has no `{n}` yet")),
            Some(_) => {}
        }
    }

    /// Whether `name` may be a `typealias` of the program.
    fn names_alias(&self, name: Span) -> bool {
        let alias = |&i: &usize| matches!(self.ix.decls[i].kind, super::ty::DeclKind::Alias(_)) && self.ix.files[self.ix.decls[i].file].user;
        self.ix.by_name.get(self.text(name)).is_some_and(|v| v.iter().any(alias))
    }

    /// The `typealias` at `at` is written out: lowering knows an alias by its
    /// simple name, and few of what it can stand for.
    pub fn unalias(&mut self, at: Span, name: Span, t: &Ty) -> bool {
        let n = self.text(name);
        if !self.names_alias(name) || t.is_unknown() || matches!(t, Ty::Named(i, _) if self.ix.decls[*i].name == n) {
            return false;
        }
        let Some(w) = self.written(t) else { return false };
        // (Of `A<B<C>>` the inner type's span ends before the `>>`.)
        let mut at = at;
        let count = |c: char, at: Span| self.text(at).matches(c).count();
        while count('<', at) > count('>', at) && self.src.as_bytes().get(at.hi as usize) == Some(&b'>') {
            at.hi += 1;
        }
        self.put(at, w);
        true
    }

    /// N41: a type of another namespace is named with it, or after a `using`.
    pub fn in_sight(&mut self, name: Span, arity: usize) {
        let before = self.src[..name.lo as usize].trim_end();
        if self.corlib_base() || before.ends_with("::") || self.quiet > 0 {
            return;
        }
        let n = self.text(name);
        if let Some(ns) = self.ix.out_of_sight(n, arity, &self.place) {
            let m = format!("the type `{n}` is in the namespace `{ns}`: write `{ns}.{n}`, or `using {ns};`");
            self.refuse(name, m);
        } else if let Some((one, two, used)) = self.ix.one_of_two(n, arity, &self.place) {
            let m = if used {
                format!("`{n}` is `{one}.{n}` or `{two}.{n}`, as `using` names both namespaces: write which")
            } else {
                format!("the type `{n}` is in the namespace `{one}`, and another in `{two}`: write `{one}.{n}` or `{two}.{n}`")
            };
            self.refuse(name, m);
        }
    }

    /// The same of what is between `<` and `>`.
    pub fn known_args(&mut self, args: &'a [Type]) {
        for a in args {
            // (An argument may be a constant's name.)
            if let Type::Path { segments, .. } = a
                && segments.iter().all(|s| s.args.is_empty())
                && segments.first().is_some_and(|s| {
                    let n = self.text(s.name);
                    self.find_local(n).is_some() || self.bare_member(n).is_some()
                })
            {
                continue;
            }
            self.known_type(a);
        }
    }

    /// Every name in `t` is the name of some type.
    pub fn known_type(&mut self, t: &'a Type) {
        match t {
            // (`List<decltype(n)>`)
            Type::Computed { .. } => {
                self.decltype(t);
            }
            Type::Path { segments, span } => {
                match (self.ix.resolve(t, &self.place), &segments[..]) {
                    (Found::Nothing, [.., s]) => self.no_type(*span, s.name),
                    (Found::Maybe, [s]) => {
                        self.miscounted(s.name, s.args.len());
                    }
                    _ => {}
                }
                if let [one] = &segments[..] {
                    self.in_sight(one.name, one.args.len());
                }
                if segments.iter().any(|s| !s.args.is_empty())
                    && let Ty::Named(id, args) = self.ix.ty(t, &self.place)
                {
                    self.met_by(id, &args, *span);
                }
                if let Some(s) = segments.last()
                    && self.names_alias(s.name)
                {
                    let t = self.ix.ty(t, &self.place);
                    if self.unalias(*span, s.name, &t) {
                        return;
                    }
                }
                for s in segments {
                    self.known_args(&s.args);
                }
            }
            Type::Sized { inner, size, .. } => {
                // Lowering reads a number alone.
                if !matches!(**size, newbf_parser::Expr::Int(_))
                    && let Some(n) = self.const_int(size)
                {
                    self.put(size.span(), n.to_string());
                }
                if self.const_int(size).is_some_and(|n| n < 0) {
                    self.refuse(size.span(), "an array cannot have less than no elements".into());
                }
                let told = self.out.len();
                self.only_constant(size, "the size of a fixed-size array");
                // (Lowering made a pointer of it.)
                let mut open = self.text(size.span()) == "?";
                crate::lower::walk_exprs(size, &mut |x| {
                    let Expr::Ident(s) = x else { return true };
                    let n = self.text(*s);
                    open |= self.place.gps.contains(&n) || self.ix.chain(self.place.decl).any(|i| self.ix.decls[i].gps.contains(&n));
                    true
                });
                if told == self.out.len() && !open && self.const_int(size).is_none() {
                    let n = self.text(size.span());
                    self.refuse(size.span(), format!("the size of a fixed-size array: NewBF cannot work out what `{n}` is before the program runs"));
                }
                self.known_type(inner)
            }
            Type::Nullable { inner, span, .. } => {
                // (`struct Nullable<T> where T : struct`.)
                let of = self.ix.ty(inner, &self.place);
                if self.ix.is_class_like(&of) {
                    let of = self.ix.show(&of);
                    self.refuse(*span, format!("`{of}?`: only a struct, an enum or a number can be nullable, and a `{of}` can be null as it is"));
                }
                self.known_type(inner)
            }
            Type::Pointer { inner, .. } | Type::Array { inner, .. } => self.known_type(inner),
            Type::Tuple { elems, .. } => elems.iter().for_each(|e| self.known_type(e)),
            Type::Function { return_ty, params, .. } => {
                self.known_type(return_ty);
                params.iter().for_each(|p| self.known_type(p));
            }
            _ => {}
        }
    }

    /// Whether the arguments of the type `id` are what its `where` clauses ask.
    pub fn met_by(&mut self, id: usize, args: &[Ty], at: Span) {
        let d = &self.ix.decls[id];
        if !self.ix.files[d.file].user {
            // N43: our corlib's types name few interfaces, so of its own types
            // it is asked of the keys alone, whose mistakes are made.
            if matches!(d.name, "Dictionary" | "HashSet")
                && self.quiet == 0
                && let Some(t) = args.first()
                && self.hashable(t, 0) == Tri::No
            {
                let have = self.ix.show(t);
                let n = if d.name == "HashSet" { "T" } else { "TKey" };
                let why = match t {
                    Ty::Param(_) => format!("`{have}` need not be here; write `where {have} : IHashable`"),
                    Ty::Tuple(_) => format!("`{have}` is not; a struct with `int GetHashCode()` can be"),
                    _ => format!("`{have}` is not; write `: IHashable` and an `int GetHashCode()`"),
                };
                self.refuse(at, format!("`{}` wants `{n} : IHashable`, which {why}", d.name));
            }
            return;
        }
        if args.len() != d.gps.len() {
            return;
        }
        let map: Vec<(&'a str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
        if let Some(td) = d.td() {
            let part = Part { td, file: d.file };
            let place = self.ix.place_in(id, part);
            self.unmet(&td.constraints, d.file, &place, &map, d.name, at);
        }
    }

    /// Whether `t` is an `IHashable`, as a key has to be.
    fn hashable(&self, t: &Ty, depth: u32) -> Tri {
        if depth > 8 {
            return Tri::Maybe;
        }
        match t {
            Ty::Tuple(_) => Tri::No,
            Ty::Nullable(of) => self.hashable(of, depth + 1),
            Ty::Param(p) => {
                let p: &str = p;
                let here = self.place.gps.contains(&p) || self.ix.chain(self.place.decl).any(|i| self.ix.decls[i].gps.contains(&p));
                if here && !self.method.nested && self.asked_of(p).is_empty() { Tri::No } else { Tri::Maybe }
            }
            Ty::Named(id, _) => {
                let d = &self.ix.decls[*id];
                let value = d.is(TypeKind::Struct) || d.is(TypeKind::Enum) && self.ix.has_payload(*id);
                if !value || !self.ix.files[d.file].user || self.ix.is_typed_prim(*id) {
                    return Tri::Maybe;
                }
                for p in &d.parts {
                    let src = self.ix.src(p.file);
                    if !p.td.attributes.is_empty() {
                        // (An attribute may give it more.)
                        return Tri::Maybe;
                    }
                    for b in &p.td.bases {
                        if let Type::Path { segments, .. } = b
                            && segments.last().is_some_and(|s| s.name.text(src) == "IHashable")
                        {
                            return Tri::Yes;
                        }
                    }
                }
                let mut out = Tri::No;
                for b in self.ix.bases(*id).iter().flatten() {
                    let Ty::Named(j, _) = b else { return Tri::Maybe };
                    if self.ix.decls[*j].is(TypeKind::Struct) && self.hashable(b, depth + 1) != Tri::No
                        || !self.ix.files[self.ix.decls[*j].file].user
                    {
                        out = Tri::Maybe;
                    }
                }
                out
            }
            _ => Tri::Maybe,
        }
    }

    /// Say which of the `where` clauses `map` does not meet, where it is sure.
    pub fn unmet(
        &mut self,
        wheres: &'a [newbf_parser::WhereClause],
        file: usize,
        place: &super::ty::Place<'a>,
        map: &[(&'a str, Ty)],
        name: &str,
        at: Span,
    ) {
        if self.quiet > 0 {
            return;
        }
        let src = self.ix.src(file);
        for w in wheres {
            let Some((n, t)) = map.iter().find(|(n, _)| *n == w.name.text(src)) else { continue };
            let Some(k) = w.constraints.iter().find(|k| {
                let met = match t {
                    Ty::Param(p) => self.param_meets(p, k, place, map, src),
                    Ty::Named(id, a) if k.span().text(src).trim() == "new" => {
                        if self.makes_only_with(*id, a) { Tri::No } else { Tri::Maybe }
                    }
                    _ => self.meets_one(t, k, src, place, map),
                };
                met == Tri::No
            }) else { continue };
            let k = k.span().text(src).trim();
            let have = self.ix.show(t);
            if k == "new" && !matches!(t, Ty::Param(_)) {
                return self.refuse(at, format!("`{name}` wants `{n} : new`, and `{have}` has no constructor without arguments"));
            }
            return self.refuse(
                at,
                match t {
                    Ty::Param(_) => format!("`{name}` wants `{n} : {k}`, which `{have}` need not be here; write `where {have} : {k}`"),
                    _ => format!("`{name}` wants `{n} : {k}`, which `{have}` is not"),
                },
            );
        }
    }

    /// What the method and the types around ask of their type parameter `p`.
    pub fn asked_of(&self, p: &str) -> Vec<(&'a Type, usize)> {
        let file = self.place.file;
        let mut out: Vec<(&'a Type, usize)> = Vec::new();
        let mut add = |ws: &'a [newbf_parser::WhereClause], file: usize| {
            for w in ws.iter().filter(|w| w.name.text(self.ix.src(file)) == p) {
                out.extend(w.constraints.iter().map(|k| (k, file)));
            }
        };
        if let Some(Member::Method { constraints, .. } | Member::Mixin { constraints, .. }) = self.of {
            add(constraints, file);
        }
        for i in self.ix.chain(self.place.decl) {
            self.ix.decls[i].parts.iter().for_each(|q| add(&q.td.constraints, q.file));
        }
        out
    }

    /// The members `n` that the `where` clauses give a type parameter.
    pub fn asked_members(&self, p: &str, n: &str) -> Vec<super::ty::Mem<'a>> {
        for (a, file) in self.asked_of(p) {
            let at = super::ty::Place { file, ..self.place.clone() };
            let t = self.ix.ty(a, &at);
            if matches!(t, Ty::Named(..)) {
                let (one, _) = self.ix.members(&t, n);
                let all = self.ix.methods(&t, n);
                let m = if all.len() > one.len() { all } else { one };
                if !m.is_empty() {
                    return m;
                }
            }
        }
        Vec::new()
    }

    /// Whether every `p` there can be here meets `k`.
    fn param_meets(&self, p: &str, k: &'a Type, at: &super::ty::Place<'a>, map: &[(&'a str, Ty)], src: &str) -> Tri {
        let b = match self.ix.ty(k, at).subst(map) {
            Ty::Named(b, _) if self.ix.files[self.ix.decls[b].file].user => Some(b),
            _ => None,
        };
        let here = self.place.gps.iter().any(|g| *g == p)
            || self.ix.chain(self.place.decl).any(|i| self.ix.decls[i].gps.contains(&p));
        if !here || self.method.nested {
            return Tri::Maybe;
        }
        let text = k.span().text(src).trim();
        if text == "var" {
            return Tri::Yes;
        }
        let asked = self.asked_of(p);
        if asked.is_empty() {
            return if b.is_some() || matches!(text, "class" | "struct" | "enum" | "interface" | "new" | "delete") { Tri::No } else { Tri::Maybe };
        }
        let Some(b) = b else { return Tri::Maybe };
        let mut all = Tri::No;
        for (a, file) in asked {
            let at = super::ty::Place { file, ..self.place.clone() };
            match (a.span().text(self.ix.src(file)).trim(), self.ix.ty(a, &at)) {
                ("class" | "struct" | "new" | "delete", _) => {}
                (_, Ty::Named(i, _)) => match self.ix.derives(i, b) {
                    Tri::Yes => return Tri::Yes,
                    Tri::Maybe => all = Tri::Maybe,
                    Tri::No => {}
                },
                _ => all = Tri::Maybe,
            }
        }
        all
    }

    /// A type around has a base outside the program, whose own types the
    /// corlib may lack.
    fn corlib_base(&self) -> bool {
        self.ix.chain(self.place.decl).any(|i| {
            self.ix.bases_deep(i).iter().any(|&b| !self.ix.files[self.ix.decls[b].file].user || self.ix.bases(b).iter().any(Option::is_none))
        })
    }

    /// A type named as a base or in a `where` clause (which asks nothing
    /// where the corlib lacks it).
    pub fn asked_type(&mut self, t: &'a Type, clause: bool) {
        if let Type::Path { segments, span } = t
            && let Some(s) = segments.last()
            && !matches!(self.text(s.name), "class" | "struct" | "enum" | "interface" | "new" | "delete" | "var" | "concrete" | "unmanaged" | "comptype")
            && matches!(self.ix.resolve(t, &self.place), Found::Nothing)
            && !(clause && UPSTREAM.lines().any(|l| l.strip_prefix('-').unwrap_or(l) == self.text(s.name)))
        {
            self.say_no_type(*span, s.name);
        }
    }

    /// Whether the name could be one a programmer wrote for a type.
    fn names_type(&self, s: Option<Span>) -> bool {
        s.is_some_and(|s| {
            let t = self.text(s);
            t.starts_with(|c: char| c.is_alphabetic() || c == '_') && t.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    }

    /// N41: the member of the type's own declaration that the member `m` of
    /// its extension `part` takes the place of: one of that name, with the
    /// same parameters (upstream's rule within a project; `new` only keeps its
    /// warning away). Where `m` says `new`, that of an extension before it
    /// (of another project, upstream). Not where the extension is for some
    /// type arguments only.
    fn hidden_by(&self, m: &'a Member, id: usize, part: Part<'a>) -> Option<(&'a Member, Part<'a>)> {
        let root = *self.ix.decls[id].parts.first()?;
        let ours = [TypeKind::Class, TypeKind::Struct, TypeKind::Enum];
        if part.td.kind != TypeKind::Extension || !part.td.constraints.is_empty() || !ours.contains(&root.td.kind) {
            return None;
        }
        if has(modifiers(m), Modifier::New) {
            let before: Vec<Part<'a>> = self.ix.decls[id].parts[1..].iter().copied().take_while(|p| !std::ptr::eq(p.td, part.td)).collect();
            let free = |p: &&Part<'a>| p.td.constraints.is_empty() && self.ix.files[p.file].user;
            if let Some(x) = before.iter().rev().filter(free).find_map(|p| Some((self.same_in(m, id, part, *p)?, *p))) {
                return Some(x);
            }
        }
        Some((self.same_in(m, id, part, root)?, root))
    }

    /// The member of `root` with the name and the parameters that `m` of
    /// `part` has.
    fn same_in(&self, m: &'a Member, id: usize, part: Part<'a>, root: Part<'a>) -> Option<&'a Member> {
        type Sig<'a> = (&'a str, &'a [Param], usize, bool);
        fn sig<'a>(m: &'a Member, src: &'a str) -> Option<Sig<'a>> {
            match m {
                Member::Method { name, params, generic_params, modifiers, explicit_iface: None, .. } => {
                    Some((name.text(src), params, generic_params.len(), has(modifiers, Modifier::Static)))
                }
                Member::Property { name, index_params, modifiers, explicit_iface: None, .. } => {
                    Some((name.text(src), index_params, usize::MAX, has(modifiers, Modifier::Static)))
                }
                _ => None,
            }
        }
        let (src, root_src) = (self.ix.files[part.file].src, self.ix.files[root.file].src);
        let mine = sig(m, src)?;
        if !mine.0.starts_with(|c: char| c.is_alphabetic() || c == '_') || ["this", "operator"].contains(&mine.0) {
            return None;
        }
        let args: Vec<Ty> = self.ix.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
        let map: Vec<(&str, Ty)> = part.td.generic_params.iter().map(|g| g.name.text(src)).zip(args).collect();
        let (mut at, root_place) = (self.ix.place_in(id, part), self.ix.place_in(id, root));
        at.gps.extend(part.td.generic_params.iter().map(|g| g.name.text(src)));
        fn own<'a>(m: &'a Member, src: &'a str) -> Vec<&'a str> {
            match m {
                Member::Method { generic_params, .. } => generic_params.iter().map(|g| g.name.text(src)).collect(),
                _ => Vec::new(),
            }
        }
        let my_own = own(m, src);
        at.gps.extend(&my_own);
        root.td.members.iter().find(|r| {
            let mut root_at = root_place.clone();
            let its_own = own(r, root_src);
            root_at.gps.extend(&its_own);
            let mut map = map.clone();
            map.extend(my_own.iter().copied().zip(its_own.iter().map(|n| Ty::Param((*n).into()))));
            sig(r, root_src).is_some_and(|r| {
                (r.0, r.1.len(), r.2, r.3) == (mine.0, mine.1.len(), mine.2, mine.3)
                    && r.1.iter().zip(mine.1).all(|(a, b)| {
                        let how = |p: &Param| p.modifier.map(|(m, _)| m).filter(|m| *m != newbf_parser::ParamModifier::Params);
                        let (x, y) = (self.ix.ty(&a.ty, &root_at), self.ix.ty(&b.ty, &at).subst(&map));
                        // (A type parameter is as good as a type here.)
                        let filled: Vec<(&str, Ty)> = root_at.gps.iter().map(|g| (*g, Ty::Prim(super::ty::Prim::Int))).collect();
                        how(a) == how(b) && x == y && !x.subst(&filled).is_unknown()
                    })
            })
        })
    }

    /// The name that what an extension hides is compiled under: only the
    /// extension's `base.M` still finds it.
    fn hidden_name(&self, n: &str, id: usize, of: Part<'a>) -> String {
        match self.ix.decls[id].parts.iter().position(|p| std::ptr::eq(p.td, of.td)) {
            None => format!("{n}{}0", newbf_ir::ROOT_MARK),
            Some(k) => format!("{n}{}{k}", newbf_ir::ROOT_MARK),
        }
    }

    /// Whether what `m` takes the place of, and so on to the type's own, has
    /// its slot from this type and not from a base.
    fn begins_slot(&self, m: &'a Member, id: usize, part: Part<'a>) -> bool {
        match self.hidden_by(m, id, part) {
            Some((old, at)) => self.begins_slot(old, id, at),
            None => has(modifiers(m), Modifier::Virtual) || has(modifiers(m), Modifier::Abstract),
        }
    }

    /// N42: the method of the type itself that `base.M()` means in `m` of an
    /// extension for some type arguments only (`where T : IDisposable`).
    fn root_of(&self, m: &'a Member, id: usize, part: Part<'a>) -> Option<&'a Member> {
        let root = *self.ix.decls[id].parts.first()?;
        let calls = matches!(m, Member::Method { .. }) && m.span().text(self.ix.files[part.file].src).contains("base.");
        if !calls || part.td.kind != TypeKind::Extension || part.td.constraints.is_empty() || !self.ix.files[root.file].user {
            return None;
        }
        let old = self.same_in(m, id, part, root)?;
        let bound = [Modifier::Virtual, Modifier::Abstract, Modifier::Override];
        (!bound.iter().any(|b| has(modifiers(old), *b)) && matches!(old, Member::Method { generic_params, .. } if generic_params.is_empty())).then_some(old)
    }

    /// That one gets the name `base.M` is compiled as, and one of its own name
    /// that calls it, for the types that the extension is not for.
    fn keep_root(&mut self, m: &'a Member, id: usize, part: Part<'a>) {
        let Some(old @ Member::Method { name, params, body, .. }) = self.root_of(m, id, part) else { return };
        let root = self.ix.decls[id].parts[0];
        let again = |x: &Part<'a>| !std::ptr::eq(x.td, part.td) && x.td.members.iter().any(|y| self.root_of(y, id, *x).is_some_and(|o| std::ptr::eq(o, old)));
        if self.quiet > 0 || self.ix.decls[id].parts.iter().take_while(|p| !std::ptr::eq(p.td, part.td)).any(again) {
            return;
        }
        let src = self.ix.files[root.file].src;
        let at = match body {
            newbf_parser::MethodBody::Block(b) => b.span().lo,
            newbf_parser::MethodBody::Expr(e) => src[..e.span().lo as usize].rfind("=>").unwrap_or(0) as u32,
            _ => return,
        };
        let n = name.text(src);
        let hidden = self.hidden_name(n, id, root);
        let word = |p: &Param| match p.modifier {
            Some((newbf_parser::ParamModifier::Ref, _)) => "ref ",
            Some((newbf_parser::ParamModifier::Out, _)) => "out ",
            _ => "",
        };
        let args: Vec<String> = params.iter().filter_map(|p| Some(format!("{}{}", word(p), p.name?.text(src)))).collect();
        let head = &src[old.span().lo as usize..at as usize];
        let edit = |at: u32, over: u32, text: String| super::Edit { file: root.file - self.first, at, order: 1 << 41, over, text };
        let edits = [edit(name.lo, name.hi - name.lo, hidden.clone()), edit(old.span().hi, 0, format!(" {head} => {hidden}({});", args.join(", ")))];
        self.edits.extend(edits);
    }

    /// Give what the extension `part` hides another name.
    fn hide_roots(&mut self, id: usize, part: Part<'a>) {
        for m in &part.td.members {
            self.keep_root(m, id, part);
            // Of two extensions neither is nearer: upstream can't choose at a
            // call. (Two of the same text are the same whichever it is, and a
            // generator's later rounds say the same method with another body.)
            let before: Vec<Part<'a>> = self.ix.decls[id].parts.iter().copied().take_while(|p| !std::ptr::eq(p.td, part.td)).collect();
            let free = |p: &Part<'a>| p.td.kind == TypeKind::Extension && p.td.constraints.is_empty() && self.ix.files[p.file].user && self.ix.files[p.file].name != "<generated>";
            if free(&part) && !has(modifiers(m), Modifier::New) && before.iter().any(|p| free(p) && self.ix.project(*p) == self.ix.project(part) && self.same_in(m, id, part, *p).is_some_and(|o| o.span().text(self.ix.files[p.file].src) != self.text(m.span()))) {
                let (Member::Method { name, .. } | Member::Property { name, .. }) = m else { continue };
                let message = format!("two extensions of `{}` declare `{}` with the same parameters", self.ix.decls[id].name, self.text(*name));
                self.refuse(*name, message);
                continue;
            }
            let Some((old, root)) = self.hidden_by(m, id, part) else { continue };
            // (N46: one of another project has a name of its own: shared.rs.)
            if self.told_apart(m, part) || self.told_apart(old, root) {
                continue;
            }
            let (Member::Method { name, modifiers: mods, .. } | Member::Property { name, modifiers: mods, .. }) = m else { continue };
            let (Member::Method { name: was, modifiers: old_mods, .. } | Member::Property { name: was, modifiers: old_mods, .. }) = old
            else {
                continue;
            };
            if !self.ix.files[root.file].user {
                let message = format!("an extension that replaces the corlib's `{}` is not supported yet", self.text(*name));
                self.refuse(*name, message);
                continue;
            }
            let of = |mods: &[(Modifier, Span)], k: Modifier| mods.iter().find(|(m, _)| *m == k).map(|(_, s)| *s);
            let edit = |at: Span, text: String| super::Edit { file: root.file - self.first, at: at.lo, order: 1 << 41, over: at.hi - at.lo, text };
            let mut edits = Vec::new();
            if has(old_mods, Modifier::Abstract) {
                edits.push(edit(old.span(), String::new()));
            } else {
                edits.push(edit(*was, self.hidden_name(self.text(*name), id, root)));
                // (The slot of a base's method is the extension's now.)
                if !self.begins_slot(old, id, root) {
                    edits.extend(of(old_mods, Modifier::Override).map(|s| edit(s, String::new())));
                }
            }
            if self.quiet == 0 {
                self.edits.extend(edits);
            }
            if self.begins_slot(old, id, root)
                && let Some(s) = of(mods, Modifier::Override)
            {
                self.put(s, "virtual".into());
            }
        }
    }

    /// `base.M` in an extension that hides its type's `M`: that one, and so
    /// `base` is the object itself. The type of `base`, then.
    pub fn base_of_extension(&mut self, at: Span) -> Option<Ty> {
        let id = self.place.decl?;
        let of = self.of?;
        let part = *self.ix.decls[id].parts.iter().find(|p| p.td.members.iter().any(|x| std::ptr::eq(x, of)))?;
        if part.td.kind != TypeKind::Extension {
            return None;
        }
        let rest = &self.src[at.hi as usize..];
        let name = rest.trim_start().strip_prefix('.')?.trim_start();
        let n = &name[..name.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(name.len())];
        let lo = at.hi + (rest.len() - name.len()) as u32;
        let named = |m: &&'a Member| matches!(m, Member::Method { name, .. } | Member::Property { name, .. } if self.text(*name) == n);
        let root = part.td.members.iter().filter(named).find_map(|m| self.root_of(m, id, part).map(|old| (old, self.ix.decls[id].parts[0])));
        let (_, hidden) = part.td.members.iter().filter(named).find_map(|m| self.hidden_by(m, id, part)).or(root)?;
        let apart = part.td.members.iter().any(|m| self.told_apart(m, part) && matches!(self.hidden_by(m, id, part), Some((_, p)) if std::ptr::eq(p.td, hidden.td)));
        let hidden = if apart { self.name_apart(n, id, hidden) } else { self.hidden_name(n, id, hidden) };
        self.taken(lo + n.len() as u32);
        self.put(at, "this".into());
        self.put(Span { lo, hi: lo + n.len() as u32, ..at }, hidden);
        Some(self.this().ty)
    }

    pub fn type_rules(&mut self, id: usize, part: Part<'a>) {
        let td: &'a newbf_parser::TypeDecl = part.td;
        self.hide_roots(id, part);
        self.declared_twice(id, part);
        self.methods_twice(part);
        self.overrides_nothing(id, part);
        self.pointers_apart(part);
        self.type_twice(id, part);
        let was = self.place.decl;
        for b in &td.bases {
            self.asked_type(b, false);
            self.known_type(b);
        }
        for w in &td.constraints {
            w.constraints.iter().for_each(|k| self.asked_type(k, true));
        }
        self.place.decl = was;
        if !matches!(td.kind, TypeKind::Class | TypeKind::Struct) || has(&td.modifiers, Modifier::Static) {
            return;
        }
        let args: Vec<Ty> = self.ix.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
        let me = self.ix.named(id, args);
        let is_abstract = has(&td.modifiers, Modifier::Abstract);
        // (The whole type is asked: what any project adds may be the answer.)
        let from = self.ix.from.replace(0);
        if !is_abstract {
            self.abstract_left(&me, td.name);
        }
        self.interfaces_left(&me, td.name, is_abstract);
        self.ix.from.set(from);
    }

    /// N42: two fields, or a field and a property, of one name in one body,
    /// or in a type and an extension whose project sees the other (one that
    /// says `new` has storage of its own, and one that nobody sees as well).
    fn declared_twice(&mut self, id: usize, part: Part<'a>) {
        let mut seen: crate::fxmap::HashSet<&'a str> = Default::default();
        for m in &part.td.members {
            // N44: (they were taken, and what was read of them was anything.)
            if part.td.kind == TypeKind::Interface {
                match m {
                    Member::Field { name, .. } => self.refuse(*name, "an interface has no fields: make it a property".to_string()),
                    Member::Constructor { span, .. } => self.refuse(*span, "an interface has no constructors".to_string()),
                    _ => {}
                }
            }
            let (what, name) = match m {
                Member::Field { name, .. } => ("field", name),
                Member::Property { name, explicit_iface: None, index_params, .. } if index_params.is_empty() => ("property", name),
                Member::EnumCase { name, .. } => ("case", name),
                _ => continue,
            };
            let n = self.text(*name);
            if n.starts_with(|c: char| c.is_alphabetic() || c == '_') && !seen.insert(n) {
                self.refuse(*name, format!("a {what} named `{n}` has already been declared in `{}`", self.text(part.td.name)));
                continue;
            }
            if self.ix.decls[id].parts.len() < 2 || !matches!(m, Member::Field { .. }) || has(modifiers(m), Modifier::New) {
                continue;
            }
            let me = self.ix.decls[id].parts.iter().position(|p| std::ptr::eq(p.td, part.td));
            let first = self.ix.own(id, &[], n).into_iter().find(|o| {
                matches!(o.m, Member::Field { .. }) && self.ix.decls[id].parts.iter().position(|p| std::ptr::eq(p.td, o.part.td)) < me
            });
            if let Some(o) = first {
                let f = &self.ix.files[o.part.file];
                let at = format!("{}:{}", f.name, crate::lower::line_of(f.src, o.m.span()));
                self.refuse(*name, format!("a field named `{n}` has already been declared in `{}`, at {at}", self.ix.decls[id].name));
            }
        }
    }

    /// N44: two indexers, or two operators of one symbol, that differ only in
    /// what a pointer or an array is of: lowering does not tell them apart.
    fn pointers_apart(&mut self, part: Part<'a>) {
        let mut seen: Vec<(String, Vec<Ty>, Span)> = Vec::new();
        for m in &part.td.members {
            let (name, params) = match m {
                Member::Method { name, params, .. } if self.text(*name).starts_with("operator") => (*name, params),
                Member::Property { name, index_params, .. } if !index_params.is_empty() => (*name, index_params),
                _ => continue,
            };
            let n: String = self.text(name).split_whitespace().collect();
            if n.strip_prefix("operator").is_some_and(|r| r.starts_with(char::is_alphabetic)) {
                continue;
            }
            let tys: Vec<Ty> = params.iter().map(|p| self.ix.ty(&p.ty, &self.place)).collect();
            let like = |a: &Ty, b: &Ty| a == b || matches!((a, b), (Ty::Ptr(_) | Ty::Array(..), Ty::Ptr(_) | Ty::Array(..)));
            if let Some((_, _, first)) = seen.iter().find(|(k, t, _)| *k == n && *t != tys && t.len() == tys.len() && t.iter().zip(&tys).all(|(a, b)| like(a, b))) {
                let line = crate::lower::line_of(self.src, *first);
                let what = if n == "this" { "indexer" } else { "operator" };
                self.refuse(name, format!("NewBF does not tell this {what} from the one at line {line}: they differ only in what a pointer or an array is of"));
            }
            seen.push((n, tys, name));
        }
    }

    /// An `override` in a class that no class it derives from has a member of
    /// that name for: upstream refuses it. (Before, it was taken as a new
    /// method, so a slip in its name, or an event renamed in a drawn window,
    /// left a method nothing called.) Only where every base is known, and by
    /// name alone, so that no good program is refused.
    fn overrides_nothing(&mut self, id: usize, part: Part<'a>) {
        if part.td.kind != TypeKind::Class {
            return;
        }
        let chain = self.ix.bases_deep(id);
        if chain.iter().any(|&b| self.ix.bases(b).iter().any(Option::is_none)) {
            return;
        }
        // (Each class derives from Object, which is not written.)
        let Some(object) = self.ix.corlib("Object").filter(|&o| !self.ix.decls[o].parts.is_empty()) else { return };
        let above: Vec<usize> = chain[1..].iter().copied().chain([object]).collect();
        let mut names: crate::fxmap::HashSet<&'a str> = Default::default();
        for &b in &above {
            for p in &self.ix.decls[b].parts {
                if self.ix.files[p.file].name == "<generated>" || p.td.members.iter().any(|m| self.text_in(m, *p).contains("Comptime")) {
                    return;             // (what a type writes for itself is not known here)
                }
                let src = self.ix.files[p.file].src;
                for m in &p.td.members {
                    if let Member::Method { name, .. } | Member::Property { name, .. } = m {
                        names.insert(name.text(src));
                    }
                }
            }
        }
        for m in &part.td.members {
            if let Member::Method { name, modifiers: mods, explicit_iface: None, .. } = m
                && let Some((_, at)) = mods.iter().find(|(k, _)| *k == Modifier::Override)
                && !names.contains(self.text(*name))
            {
                let message = format!("`{}` is `override`, but no class that `{}` derives from has a `{}` to override", self.text(*name), self.ix.decls[id].name, self.text(*name));
                self.refuse(*at, message);
            }
        }
    }

    fn text_in(&self, m: &'a Member, p: Part<'a>) -> &'a str {
        m.span().text(self.ix.files[p.file].src)
    }

    /// N43: two methods of one name in one body that take the same: lowering
    /// had the first of them.
    fn methods_twice(&mut self, part: Part<'a>) {
        // N45: one slot cannot hold each type's copy. (Such a method ran
        // without a table, or had no body to run.)
        for m in &part.td.members {
            if let Member::Method { name, generic_params, modifiers: mods, .. } = m
                && !generic_params.is_empty()
                && part.td.kind != TypeKind::Interface
                && let Some((k, at)) = mods.iter().find(|(m, _)| matches!(m, Modifier::Virtual | Modifier::Abstract | Modifier::Override))
            {
                let k = format!("{k:?}").to_lowercase();
                let message = format!("`{}` is generic, so it cannot be `{k}`: no slot holds a method for each type", self.text(*name));
                self.refuse(*at, message);
            }
        }
        type Told = (String, Vec<(Option<newbf_parser::ParamModifier>, Ty)>);
        let mut seen: crate::fxmap::HashMap<String, Vec<(Told, Span)>> = Default::default();
        for m in &part.td.members {
            let (what, name, gps, params, wheres, attributes, ret) = match m {
                Member::Method { name, generic_params, params, constraints, attributes, explicit_iface: None, return_ty, .. } => {
                    ("", *name, &generic_params[..], &params[..], &constraints[..], attributes, Some(return_ty))
                }
                // (`this { … }` of the fields: as many as one likes.)
                Member::Constructor { span, .. } if crate::lower::is_init_block(*span, self.src) => continue,
                Member::Constructor { span, generic_params, params, constraints, attributes, modifiers, .. } => {
                    let what = if has(modifiers, Modifier::Static) { "static this" } else { "this" };
                    (what, *span, &generic_params[..], &params[..], &constraints[..], attributes, None)
                }
                Member::Mixin { name, generic_params, params, constraints, attributes, .. } => {
                    ("mixin ", *name, &generic_params[..], &params[..], &constraints[..], attributes, None)
                }
                Member::Destructor { span, modifiers, attributes, .. } => {
                    let what = if has(modifiers, Modifier::Static) { "static ~this" } else { "~this" };
                    (what, *span, &[][..], &[][..], &[][..], attributes, None)
                }
                _ => continue,
            };
            // (`[Comptime]`, `[AllowAppend]`, `[Checked]` are others to it.)
            if !attributes.is_empty() || matches!(ret, Some(Type::Function { is_delegate: false, .. })) {
                continue;
            }
            let shown: String = if what.ends_with("this") {
                what.rsplit(' ').next().unwrap_or(what).into()
            } else {
                self.text(name).split_whitespace().collect::<Vec<_>>().join("")
            };
            if what.is_empty() && !shown.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                continue;
            }
            let key = if what.ends_with("this") { what.to_string() } else { format!("{what}{shown}") };
            let own: Vec<(&str, Ty)> = gps.iter().enumerate().map(|(i, g)| (self.text(g.name), Ty::Param(format!("\u{1}{i}").into()))).collect();
            let mut at = self.place.clone();
            at.gps.extend(gps.iter().map(|g| self.text(g.name)));
            let mut told: Vec<_> = params
                .iter()
                .map(|p| {
                    (p.modifier.map(|m| m.0), self.ix.ty(&p.ty, &at).subst(&own))
                })
                .collect();
            if shown.starts_with("operator")
                && let Some(r) = ret
            {
                told.push((None, self.ix.ty(r, &at).subst(&own)));
            }
            if told.iter().any(|(_, t)| t.is_open()) {
                continue;
            }
            let asks: String = wheres.iter().map(|w| self.text(w.span)).collect::<String>().split_whitespace().collect();
            let mutates = [Modifier::Mut, Modifier::Implicit, Modifier::Explicit].map(|k| has(modifiers(m), k));
            let told = (format!("{asks} {mutates:?} {}", gps.len()), told);
            let all = seen.entry(key).or_default();
            if let Some((_, first)) = all.iter().find(|(t, _)| *t == told) {
                let line = crate::lower::line_of(self.src, *first);
                let kind = if what == "mixin " { "a mixin" } else if what.ends_with("this") { "a" } else { "a method" };
                let msg = match kind {
                    "a" => format!("`{shown}` with these parameters has already been declared, at line {line}"),
                    k => format!("{k} `{shown}` with these parameters has already been declared, at line {line}"),
                };
                let at = Span { hi: name.hi.min(name.lo + 4), ..name };
                self.refuse(if what.ends_with("this") { at } else { name }, msg);
            } else {
                all.push((told, name));
            }
        }
    }

    /// N43: two types of one name in one place.
    fn type_twice(&mut self, id: usize, part: Part<'a>) {
        let d = &self.ix.decls[id];
        if part.td.kind == TypeKind::Extension || d.name.starts_with('{') || d.name.is_empty() {
            return;
        }
        let Some(first) = self.ix.twin_of(id) else { return };
        let o = &self.ix.decls[first];
        let f = &self.ix.files[o.file];
        let Some(td) = o.td() else { return };
        let at = format!("{}:{}", f.name, crate::lower::line_of(f.src, td.name));
        let apart = f.project != self.ix.files[d.file].project;
        let more = if apart { " (by another project, whose types NewBF does not tell apart yet)" } else { "" };
        self.refuse(part.td.name, format!("a type named `{}` has already been declared here, at {at}{more}", d.name));
    }

    /// The abstract methods of the bases that nobody wrote.
    fn abstract_left(&mut self, me: &Ty, at: Span) {
        let mut seen: Vec<(String, usize)> = Vec::new();
        let mut t = me.clone();
        for depth in 0..40 {
            let Ty::Named(id, args) = &t else { break };
            let d = &self.ix.decls[*id];
            let name = d.name;
            let map: Vec<(&str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
            // (What an extension overrides in its own type comes first.)
            for (p, abstracts) in d.parts.iter().map(|p| (p, false)).chain(d.parts.iter().map(|p| (p, true))) {
                let src = self.ix.src(p.file);
                for m in &p.td.members {
                    let mods = modifiers(m);
                    if has(mods, Modifier::Abstract) != abstracts {
                        continue;
                    }
                    let (n, arity) = match m {
                        Member::Method { name, params, .. } => (name.text(src).to_string(), params.len()),
                        Member::Property { name, accessors, .. } => {
                            // A getter in one place, a setter in another.
                            let abs = has(mods, Modifier::Abstract);
                            let n = name.text(src);
                            for a in accessors {
                                let key = (format!("{n} {}", a.kind.as_str()), 0);
                                if abs && depth > 0 && !seen.contains(&key) {
                                    self.left_member(at, Mem { m, owner: *id, part: *p, map: map.clone() }, false);
                                    self.refuse(at, format!("`{}` leaves out `{name}.{n}`, which is abstract", self.ix.show(me), name = d.name));
                                }
                                seen.push(key);
                            }
                            continue;
                        }
                        _ => continue,
                    };
                    let key = (n, arity);
                    if has(mods, Modifier::Abstract) {
                        if depth > 0 && !seen.contains(&key) {
                            let n = &key.0;
                            self.left_member(at, Mem { m, owner: *id, part: *p, map: map.clone() }, false);
                            self.refuse(at, format!("`{}` leaves out `{name}.{n}()`, which is abstract", self.ix.show(me)));
                        }
                    }
                    seen.push(key);
                }
            }
            if self.ix.bases(*id).iter().any(Option::is_none) {
                break;
            }
            match self.ix.base_class(*id) {
                Some(b) if b != t => t = b.subst(&map),
                _ => break,
            }
        }
    }

    /// The members an interface asks for that the type does not have.
    fn interfaces_left(&mut self, me: &Ty, at: Span, is_abstract: bool) {
        let Ty::Named(id, args) = me else { return };
        let d = &self.ix.decls[*id];
        let map: Vec<(&str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
        let bases = self.ix.bases(*id);
        if bases.iter().any(Option::is_none) {
            // (An `IHashable`, which our corlib has as no type. A class has
            // its `Object`'s method.)
            let says = |p: &Part<'a>| p.td.bases.iter().any(|b| b.span().text(self.ix.src(p.file)).rsplit('.').next() == Some("IHashable"));
            if d.is_value()
                && d.parts.iter().any(says)
                && d.parts.iter().all(|p| p.td.attributes.is_empty())
                && !self.ix.is_typed_prim(*id)
                && bases.iter().flatten().all(|b| matches!(b, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface)))
                && self.ix.methods(me, "GetHashCode").is_empty()
            {
                let m = format!("`{}` does not implement `IHashable.GetHashCode()`", self.ix.show(me));
                self.refuse(at, m);
            }
            return;
        }
        // A base that is not known may have them.
        for b in self.ix.bases_deep(*id) {
            if self.ix.bases(b).iter().any(Option::is_none) {
                return;
            }
        }
        let mut todo: Vec<Ty> = bases.into_iter().flatten().map(|b| b.subst(&map)).collect();
        let mut seen: Vec<usize> = Vec::new();
        while let Some(i) = todo.pop() {
            let Ty::Named(iid, iargs) = &i else { continue };
            let idecl = &self.ix.decls[*iid];
            if !idecl.is(TypeKind::Interface) || seen.contains(iid) {
                continue;
            }
            seen.push(*iid);
            let imap: Vec<(&str, Ty)> = idecl.gps.iter().copied().zip(iargs.iter().cloned()).collect();
            todo.extend(self.ix.bases(*iid).into_iter().flatten().map(|b| b.subst(&imap)));
            // (The corlib asks for less, or more, than upstream's.)
            if !self.ix.files[idecl.file].user && !matches!(idecl.name, "IDisposable" | "IEnumerator" | "IEnumerable") {
                continue;
            }
            for p in idecl.parts.iter().take(1) {
                for m in &p.td.members {
                    self.has_member(me, &i, m, *p, &imap, at, is_abstract);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn has_member(&mut self, me: &Ty, iface: &Ty, m: &'a Member, part: Part<'a>, map: &[(&'a str, Ty)], at: Span, is_abstract: bool) {
        let src = self.ix.src(part.file);
        let mods = modifiers(m);
        let (n, arity) = match m {
            // One with a body has a default.
            Member::Method { name, params, body: MethodBody::None, generic_params, .. }
                if !has(mods, Modifier::Concrete) && generic_params.is_empty() =>
            {
                (name.text(src), params.len())
            }
            Member::Property { name, accessors, index_params, .. }
                if accessors.iter().all(|a| matches!(a.body, MethodBody::None)) =>
            {
                (name.text(src), index_params.len())
            }
            _ => return,
        };
        if n.starts_with("operator") {
            return;
        }
        let Ty::Named(iid, _) = iface else { return };
        // All of that name, of the type and its bases.
        let mut mine: Vec<Mem<'a>> = Vec::new();
        for b in self.chain_of(me) {
            if let Ty::Named(i, a) = &b {
                mine.extend(self.ix.own(*i, a, n));
            }
        }
        let place = self.ix.place_in(*iid, part);
        let wanted: Vec<Ty> = match m {
            Member::Method { params, .. } => params.iter().map(|p| self.ix.ty(&p.ty, &place).subst(map)).collect(),
            _ => Vec::new(),
        };
        let fits = |x: &Mem<'a>| match (m, x.m) {
            (Member::Method { .. }, Member::Method { params, .. }) => {
                params.len() == arity && self.same_params(x, params, &wanted)
            }
            (Member::Property { accessors, .. }, Member::Property { accessors: mine, index_params, modifiers, .. }) => {
                index_params.len() == arity
                    && (has(modifiers, Modifier::Ref) || accessors.iter().all(|a| mine.iter().any(|b| b.kind == a.kind)) || index_params.is_empty() && !mine.is_empty())
            }
            // (A field may stand for a property: upstream says no; the
            // compiler's own do.)
            (Member::Property { .. }, Member::Field { .. }) => false,
            _ => false,
        };
        // N43: one that fits, and why it is none all the same.
        let gives: Option<Ty> = match m {
            Member::Method { return_ty, .. } => Some(self.ix.ty(return_ty, &place).subst(map)),
            _ => None,
        };
        let is_struct = matches!(me, Ty::Named(i, _) if self.ix.decls[*i].is_value());
        let fault = |x: &Mem<'a>| {
            let (Member::Method { modifiers: theirs, return_ty, explicit_iface, .. }, Some(want)) = (x.m, &gives) else { return None };
            if !self.ix.files[x.part.file].user {
                return None;
            }
            let ret = self.ix.ty(return_ty, &self.ix.place_in(x.owner, x.part)).subst(&x.map);
            let sure = |t: &Ty| match t {
                Ty::Void | Ty::Prim(_) | Ty::Ptr(_) | Ty::Array(..) => !t.is_open(),
                Ty::Named(i, a) => a.is_empty() && !self.ix.decls[*i].is(TypeKind::Interface),
                _ => false,
            };
            let show = self.ix.show(&ret);
            if explicit_iface.is_none() && !has(theirs, Modifier::Public) {
                Some("the one it has is not `public`".to_string())
            } else if has(theirs, Modifier::Static) != has(mods, Modifier::Static) {
                Some(format!("the one it has is {}`static`", if has(theirs, Modifier::Static) { "" } else { "not " }))
            } else if sure(&ret) && sure(want) && ret != *want {
                Some(format!("the one it has gives `{show}` and not `{}`", self.ix.show(want)))
            } else if is_struct && self.ix.files[part.file].user && explicit_iface.is_none() && has(theirs, Modifier::Mut) && !has(mods, Modifier::Mut) {
                Some("the one it has is `mut`, which the interface's has to be too".to_string())
            } else {
                None
            }
        };
        let mut close = None;
        for x in mine.iter().filter(|x| fits(x)) {
            match fault(x) {
                None => return,
                Some(f) => close = close.or(Some(f)),
            }
        }
        // A default given by another interface, or by an extension of this.
        let i = self.ix.show(iface);
        let given = self.ix.methods(me, n).iter().filter(|x| self.ix.decls[x.owner].is(TypeKind::Interface)).any(|x| match x.m {
            Member::Method { body, params, .. } => !matches!(body, MethodBody::None) && params.len() == arity,
            Member::Property { accessors, .. } => accessors.iter().any(|a| !matches!(a.body, MethodBody::None)),
            _ => false,
        });
        if given {
            return;
        }
        let _ = is_abstract;
        let call = if matches!(m, Member::Method { .. }) { "()" } else { "" };
        let close = match close {
            Some(c) => format!("; {c}"),
            None if mine.is_empty() => String::new(),
            None => "; the one it has takes other parameters".to_string(),
        };
        let me = self.ix.show(me);
        if close.is_empty() {
            let Ty::Named(iid, _) = iface else { return };
            self.left_member(at, Mem { m, owner: *iid, part, map: map.to_vec() }, true);
        }
        self.refuse(at, format!("`{me}` does not implement `{i}.{n}{call}`{close}"));
    }

    fn chain_of(&self, t: &Ty) -> Vec<Ty> {
        let mut out = vec![t.clone()];
        let mut at = t.clone();
        for _ in 0..40 {
            let Ty::Named(id, args) = &at else { break };
            let map: Vec<(&str, Ty)> = self.ix.decls[*id].gps.iter().copied().zip(args.iter().cloned()).collect();
            match self.ix.base_class(*id) {
                Some(b) if b != at => {
                    at = b.subst(&map);
                    out.push(at.clone());
                }
                _ => break,
            }
        }
        out
    }

    fn same_params(&self, x: &Mem<'a>, params: &'a [Param], wanted: &[Ty]) -> bool {
        let place = self.ix.place_in(x.owner, x.part);
        params.iter().zip(wanted).all(|(p, w)| {
            let t = self.ix.ty(&p.ty, &place).subst(&x.map);
            // (`Self` in an interface is the type; parameters are compared
            // only where both are plain.)
            let plain = |t: &Ty| match t {
                Ty::Prim(_) => true,
                Ty::Named(i, a) => a.is_empty() && !self.ix.decls[*i].is(TypeKind::Interface),
                _ => false,
            };
            t == *w || t.is_unknown() || w.is_unknown() || !(plain(&t) && plain(w) || matches!((&t, w), (Ty::Prim(_), _) | (_, Ty::Prim(_))))
        })
    }
}
