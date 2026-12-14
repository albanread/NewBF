//! N43: what goes round without end: a type that derives from itself or holds
//! itself, a generic type that needs a longer one of its own, an alias or a
//! constant made of itself. Upstream refuses each; NewBF ran out of stack, or
//! never ended. Looked for before anything else is read, and nothing is
//! lowered where one is found.

use newbf_parser::{Expr, Member, MethodBody, Modifier, Type, TypeKind};

use super::Refusal;
use super::ty::{DeclKind, Index, Place, Ty, has};

/// How long the arguments of a generic type are: `G<G<T>>` is 2.
fn depth(t: &Ty) -> usize {
    let all = |l: &[Ty]| l.iter().map(depth).max().unwrap_or(0);
    match t {
        Ty::Named(_, a) => 1 + all(a),
        Ty::Array(t, _) | Ty::Sized(t, _) | Ty::Ptr(t) | Ty::Nullable(t) => 1 + depth(t),
        Ty::Tuple(e) => 1 + e.iter().map(|(_, t)| depth(t)).max().unwrap_or(0),
        _ => 0,
    }
}

struct Cycles<'a, 'x> {
    ix: &'x Index<'a>,
    out: Vec<Refusal>,
}

impl<'a> Cycles<'a, '_> {
    fn refuse(&mut self, file: usize, at: newbf_lexer::Span, message: String) {
        let f = &self.ix.files[file];
        let line = crate::lower::line_of(f.src, at);
        if !self.out.iter().any(|r| r.file == f.name && r.line == line) {
            self.out.push(Refusal { file: f.name.to_string(), line, message, unsure: false, after: Vec::new(), near: crate::places::near(f.src, at.lo) });
        }
    }

    /// The types that a `id<args>` holds in itself, and where each is written.
    fn held(&self, id: usize, args: &[Ty], refs: bool) -> Vec<(Ty, usize, newbf_lexer::Span)> {
        let d = &self.ix.decls[id];
        let map: Vec<(&str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
        let mut out = Vec::new();
        for p in &d.parts {
            let at = self.ix.place_in(id, *p);
            let mut add = |t: &'a Type| out.push((self.ix.ty(t, &at).subst(&map), p.file, t.span()));
            for m in &p.td.members {
                match m {
                    Member::Field { modifiers, ty, .. } if !has(modifiers, Modifier::Static) && !has(modifiers, Modifier::Const) => add(ty),
                    Member::Property { modifiers, ty, accessors, .. }
                        if !has(modifiers, Modifier::Static)
                            && !has(modifiers, Modifier::Abstract)
                            && !d.is(TypeKind::Interface)
                            && !accessors.is_empty()
                            && accessors.iter().all(|a| matches!(a.body, MethodBody::None)) =>
                    {
                        add(ty);
                    }
                    Member::EnumCase { payload, .. } => payload.iter().for_each(|p| add(&p.ty)),
                    _ => {}
                }
            }
            if refs || d.is_value() {
                let at = Place { decl: d.outer, ..at };
                for b in &p.td.bases {
                    out.push((self.ix.ty(b, &at).subst(&map), p.file, b.span()));
                }
            }
        }
        out
    }

    /// Whether a value of `t` has one of the type `id` in it.
    fn holds(&self, t: &Ty, id: usize, seen: &mut Vec<Ty>, way: &mut Vec<String>) -> bool {
        match t {
            Ty::Sized(t, n) => *n != Some(0) && self.holds(t, id, seen, way),
            Ty::Nullable(t) => self.holds(t, id, seen, way),
            Ty::Tuple(e) => e.iter().any(|(_, t)| self.holds(t, id, seen, way)),
            Ty::Named(i, _) if *i == id => true,
            Ty::Named(i, a) if self.ix.decls[*i].is_value() && seen.len() < 200 => {
                if seen.contains(t) {
                    return false;
                }
                seen.push(t.clone());
                way.push(self.ix.show(t));
                if self.held(*i, a, false).iter().any(|(t, ..)| self.holds(t, id, seen, way)) {
                    return true;
                }
                way.pop();
                false
            }
            _ => false,
        }
    }

    /// `class A : B`, `class B : A`.
    fn bases(&mut self, id: usize) {
        let d = &self.ix.decls[id];
        let Some(td) = d.td() else { return };
        // A base that is declared inside of it.
        let inside = self.ix.place_in(id, d.parts[0]);
        for b in &td.bases {
            if let Ty::Named(i, _) = self.ix.ty(b, &inside)
                && self.ix.chain(self.ix.decls[i].outer).any(|o| o == id)
            {
                let (b_text, n) = (self.ix.show(&Ty::Named(i, [].into())), d.name);
                self.refuse(d.file, b.span(), format!("`{n}` cannot derive from `{b_text}`, which is declared in `{n}` itself"));
                return;
            }
        }
        let mut todo = vec![(id, vec![id])];
        let mut seen = vec![id];
        while let Some((at, way)) = todo.pop() {
            for b in self.ix.bases(at).into_iter().flatten() {
                let Ty::Named(b, _) = b else { continue };
                if b == id {
                    let names: Vec<String> = way.iter().chain([&id]).map(|i| format!("`{}`", self.ix.decls[*i].name)).collect();
                    let m = format!("`{}` derives from itself: {}", d.name, names.join(" from "));
                    self.refuse(d.file, td.name, m);
                    return;
                }
                if !seen.contains(&b) {
                    seen.push(b);
                    todo.push((b, way.iter().copied().chain([b]).collect()));
                }
            }
        }
    }

    /// `struct S { S mS; }`, `class G<T> { G<G<T>> mG; }`.
    fn fields(&mut self, id: usize) {
        let d = &self.ix.decls[id];
        let own: Vec<Ty> = d.gps.iter().map(|g| Ty::Param((*g).into())).collect();
        if d.is_value() {
            for (t, file, at) in self.held(id, &own, false) {
                let mut way = Vec::new();
                if self.ix.files[file].user && self.holds(&t, id, &mut Vec::new(), &mut way) {
                    let through = if way.is_empty() { String::new() } else { format!(" (by way of `{}`)", way.join("`, `")) };
                    let m = format!("a `{0}` cannot have a `{0}` in it{through}: it would have no end; a `{0}*` or a class can be", d.name);
                    self.refuse(file, at, m);
                }
            }
        }
        if own.is_empty() {
            return;
        }
        let mut seen: Vec<Ty> = Vec::new();
        let mut todo = vec![Ty::Named(id, own.into())];
        while let Some(t) = todo.pop() {
            if depth(&t) > 24 {
                let (at, file) = d.td().map_or((newbf_lexer::Span::new(newbf_lexer::FileId(0), 0, 0), d.file), |t| (t.name, d.file));
                self.refuse(file, at, format!("`{}` has no end: to be made it needs longer and longer types of its own", d.name));
                return;
            }
            if seen.len() > 400 || seen.contains(&t) {
                continue;
            }
            seen.push(t.clone());
            match &t {
                Ty::Named(i, a) if !a.is_empty() && self.ix.files[self.ix.decls[*i].file].user => {
                    todo.extend(self.held(*i, a, true).into_iter().map(|h| h.0));
                }
                Ty::Array(t, _) | Ty::Sized(t, _) | Ty::Ptr(t) | Ty::Nullable(t) => todo.push((**t).clone()),
                Ty::Tuple(e) => todo.extend(e.iter().map(|e| e.1.clone())),
                _ => {}
            }
        }
    }

    /// `typealias A = B`, `typealias B = A`.
    fn alias(&mut self, id: usize, target: &'a Type) {
        let d = &self.ix.decls[id];
        let (mut at, mut to) = (Place { decl: d.outer, ..self.ix.place_of(id) }, target);
        for _ in 0..40 {
            let Type::Path { segments, .. } = to else { return };
            let [s] = &segments[..] else { return };
            let Some(next) = self.ix.found(s.name.text(self.ix.src(at.file)), s.args.len(), &at) else { return };
            if next == id {
                self.refuse(d.file, target.span(), format!("`{}` is an alias of itself", d.name));
                return;
            }
            let n = &self.ix.decls[next];
            let DeclKind::Alias(t) = &n.kind else { return };
            (at, to) = (Place { decl: n.outer, ..self.ix.place_of(next) }, t);
        }
    }

    /// `const int A = B;`, `const int B = A;`
    fn consts(&mut self, id: usize) {
        let d = &self.ix.decls[id];
        let mut all: Vec<(&'a str, &'a Expr, usize)> = Vec::new();
        for p in &d.parts {
            for m in &p.td.members {
                if let Member::Field { modifiers, name, init: Some(i), .. } = m
                    && has(modifiers, Modifier::Const)
                {
                    all.push((name.text(self.ix.src(p.file)), i, p.file));
                }
            }
        }
        let uses = |e: &'a Expr, file: usize| {
            let mut out: Vec<&'a str> = Vec::new();
            crate::lower::walk_exprs(e, &mut |x| {
                if let Expr::Ident(s) = x {
                    out.push(s.text(self.ix.src(file)));
                }
                !matches!(x, Expr::Lambda { .. } | Expr::Prefix { .. } | Expr::SizeOf { .. } | Expr::TypeOf { .. })
            });
            out
        };
        let mut found = Vec::new();
        for (n, e, file) in &all {
            let mut todo = uses(e, *file);
            let mut seen: Vec<&str> = Vec::new();
            while let Some(u) = todo.pop() {
                if u == *n {
                    found.push((*file, e.span(), format!("the constant `{n}` is made of itself")));
                    break;
                }
                if !seen.contains(&u)
                    && let Some((_, e, f)) = all.iter().find(|a| a.0 == u)
                {
                    seen.push(u);
                    todo.extend(uses(e, *f));
                }
            }
        }
        for (file, at, m) in found {
            self.refuse(file, at, m);
        }
    }
}

pub(super) fn cycles(ix: &Index<'_>) -> Vec<Refusal> {
    let mut c = Cycles { ix, out: Vec::new() };
    let user: Vec<usize> = (0..ix.decls.len()).filter(|&i| ix.files[ix.decls[i].file].user).collect();
    for &i in &user {
        if let DeclKind::Alias(t) = &ix.decls[i].kind {
            c.alias(i, t);
        }
        c.bases(i);
    }
    // (What a type holds is looked for along its bases.)
    if c.out.is_empty() {
        for &i in &user {
            if ix.decls[i].td().is_some() {
                c.fields(i);
                c.consts(i);
            }
        }
    }
    c.out
}
