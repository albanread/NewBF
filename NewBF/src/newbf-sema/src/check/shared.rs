//! N46: the members that several projects add to one type.
//!
//! Two projects that do not see each other may each add a field or a method of
//! one name to a type of a third, and each then means its own; so may a project
//! say `new` of what one it depends on has added. Lowering knows a member by its
//! name, so here the ones of every project but the first that has the name get a
//! name of their own ([`newbf_ir::PROJECT_MARK`] and the project's number), at
//! the declaration and wherever it is meant. Constructors have no name: each
//! that another project than the type's own adds takes one parameter more, of a
//! class that stands for the project.
//!
//! Which one a name means is upstream's rule: those of the projects that the
//! code sees (projects.rs), and of two alike the one whose project sees the
//! other's. In a generic method a call whose arguments are of its own type
//! parameters is left to lowering, for each instance: [`newbf_ir::SEEN_MARK`].
//!
//! A program of one project has none of this, and pays nothing for it.

use newbf_ir::{PROJECT_MARK, SEEN_MARK};
use newbf_lexer::Span;
use newbf_parser::{Expr, Member, MethodBody, Modifier, TypeKind};

use super::conv::Val;
use super::infer::{Cand, Checker};
use super::ty::{Index, Mem, Part, Ty, has, member_name, modifiers};
use crate::fxmap::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Shared<'a> {
    /// The members that have a name of their own, by the file and the place of
    /// their name: the project.
    marks: HashMap<(usize, u32), u16>,
    names: HashSet<&'a str>,
    /// And the types that have them.
    on: HashSet<(usize, &'a str)>,
}

/// Where a member's name is, or the member.
fn place_of(m: &Member) -> Option<Span> {
    match m {
        Member::Field { name, .. } | Member::Method { name, .. } | Member::Property { name, .. } | Member::Mixin { name, .. } => Some(*name),
        Member::Constructor { span, .. } => Some(*span),
        _ => None,
    }
}

impl<'a> Index<'a> {
    /// Whether the code that is read sees what `part` declares.
    pub(super) fn in_sight(&self, part: Part<'a>) -> bool {
        self.from.get() == 0 || crate::projects::sees(self.from.get(), self.project(part))
    }

    /// The projects of the types that `t` is made of.
    fn projects_in(&self, t: &Ty, out: &mut Vec<u16>) {
        match t {
            Ty::Named(i, args) => {
                out.push(self.files[self.decls[*i].file].project);
                args.iter().for_each(|a| self.projects_in(a, out));
            }
            Ty::Array(t, _) | Ty::Ptr(t) | Ty::Nullable(t) | Ty::Sized(t, _) => self.projects_in(t, out),
            Ty::Tuple(e) => e.iter().for_each(|(_, t)| self.projects_in(t, out)),
            _ => {}
        }
    }

    pub(super) fn project(&self, part: Part<'a>) -> u16 {
        self.files[part.file].project
    }

    /// Find the members that need names of their own.
    pub(super) fn find_shared(&mut self) {
        if !self.files.iter().any(|f| f.project > 1) {
            return;
        }
        let mut shared = Shared::default();
        // (A namespace's `static { }` blocks are one type.)
        let mut globals: HashMap<&str, (Vec<usize>, Vec<Part<'a>>)> = HashMap::default();
        for i in self.globals() {
            let g = globals.entry(&self.decls[i].ns).or_default();
            g.0.push(i);
            g.1.extend(&self.decls[i].parts);
        }
        let types = self.decls.iter().enumerate().filter(|d| !d.1.name.starts_with('{')).map(|(i, d)| (vec![i], d.parts.clone()));
        let types: Vec<_> = types.chain(globals.into_values()).collect();
        for (ids, parts) in &types {
            let Some(root) = parts.first() else { continue };
            let mut first: HashMap<&'a str, u16> = HashMap::default();
            let mut all: Vec<(&'a str, u16, usize, u32)> = Vec::new();
            for p in parts {
                let (src, project) = (self.files[p.file].src, self.project(*p));
                for m in &p.td.members {
                    let (Some(name), Some(at)) = (member_name(m, src), place_of(m)) else { continue };
                    let plain = name.starts_with(|c: char| c.is_alphabetic() || c == '_') && name != "this" && !name.starts_with("operator");
                    if project == 0 || !plain && name != "$ctor" {
                        continue;
                    }
                    let explicit = matches!(m, Member::Method { explicit_iface: Some(_), .. } | Member::Property { explicit_iface: Some(_), .. });
                    if explicit || name == "$ctor" && (has(modifiers(m), Modifier::Static) || crate::lower::is_init_block(at, src)) {
                        continue;
                    }
                    let least = first.entry(name).or_insert(project);
                    *least = project.min(*least);
                    // (What overrides is the one it overrides.)
                    if !has(modifiers(m), Modifier::Override) {
                        all.push((name, project, p.file, at.lo));
                    }
                }
            }
            let own = self.project(*root);
            for (name, project, file, at) in all {
                let apart = if name == "$ctor" { own != 0 && project != own } else { project != first[name] };
                if apart {
                    shared.marks.insert((file, at), project);
                    shared.names.insert(name);
                    shared.on.extend(ids.iter().map(|i| (*i, name)));
                }
            }
        }
        self.shared = shared;
    }

    /// Whether anything of the program is told apart by its project.
    pub(super) fn any_shared(&self) -> bool {
        self.files.iter().any(|f| f.project > 1)
    }

    /// Whether some type has several members called `name`, of projects that
    /// are told apart.
    pub(super) fn is_shared(&self, name: &str) -> bool {
        !self.shared.names.is_empty() && self.shared.names.contains(name)
    }

    /// The project whose mark the name of `m` has.
    pub(super) fn mark_of(&self, m: &Mem<'a>) -> Option<u16> {
        if self.shared.names.is_empty() {
            return None;
        }
        if let Some(p) = self.shared.marks.get(&(m.part.file, place_of(m.m)?.lo)) {
            return Some(*p);
        }
        let name = member_name(m.m, self.files[m.part.file].src)?;
        if !has(modifiers(m.m), Modifier::Override) || !self.is_shared(name) {
            return None;
        }
        let from = self.from.replace(self.project(m.part));
        let old = self.base_class(m.owner).map(|b| self.members(&b, name).0);
        self.from.set(from);
        let old = old?;
        old.iter().find(|o| alike(o.m, m.m)).and_then(|o| self.mark_of(o))
    }

    /// Of `all`, the members of one name that the code sees, those that none of
    /// a nearer project stands before.
    pub(super) fn nearest(&self, all: &mut Vec<Mem<'a>>) {
        let hidden: Vec<bool> = all.iter().map(|m| all.iter().any(|o| self.before(o, m))).collect();
        let mut h = hidden.iter();
        all.retain(|_| !h.next().unwrap());
    }

    fn before(&self, a: &Mem<'a>, b: &Mem<'a>) -> bool {
        let (p, q) = (self.project(a.part), self.project(b.part));
        p != q && q != 0 && crate::projects::sees(p, q) && !has(modifiers(b.m), Modifier::Override) && self.same_call(a, b)
    }

    /// Whether a use that means `a` may as well mean `b`.
    fn same_call(&self, a: &Mem<'a>, b: &Mem<'a>) -> bool {
        match (a.m, b.m) {
            (Member::Field { .. } | Member::Property { .. }, Member::Field { .. } | Member::Property { .. }) => true,
            (Member::Method { params: x, generic_params: g, .. }, Member::Method { params: y, generic_params: h, .. })
            | (Member::Constructor { params: x, generic_params: g, .. }, Member::Constructor { params: y, generic_params: h, .. }) => {
                let (at, of) = (self.place_in(a.owner, a.part), self.place_in(b.owner, b.part));
                x.len() == y.len()
                    && g.len() == h.len()
                    && x.iter().zip(y).all(|(x, y)| {
                        let (s, t) = (self.ty(&x.ty, &at).subst(&a.map), self.ty(&y.ty, &of).subst(&b.map));
                        let text = || x.ty.span().text(self.files[a.part.file].src) == y.ty.span().text(self.files[b.part.file].src);
                        x.modifier.map(|m| m.0) == y.modifier.map(|m| m.0) && if s.is_unknown() || t.is_unknown() { text() } else { s == t }
                    })
            }
            _ => false,
        }
    }
}

/// Whether the two have as many parameters.
fn alike(a: &Member, b: &Member) -> bool {
    match (a, b) {
        (Member::Method { params: a, .. }, Member::Method { params: b, .. }) => a.len() == b.len(),
        (Member::Property { .. }, Member::Property { .. }) => true,
        _ => false,
    }
}

impl<'a> Checker<'a, '_> {
    /// The member `m` gets its own name where it is declared.
    pub(super) fn mark_declared(&mut self, m: &'a Member, id: usize) {
        if !self.ix.any_shared() {
            return;
        }
        let Some(mem) = self.ix.mem_of(m, id) else { return };
        self.marks_apart(&mem);
        let Some(p) = self.ix.mark_of(&mem) else { return };
        match m {
            Member::Constructor { span, params, .. } => {
                let of = self.stand_in(p);
                let end = match params.last() {
                    Some(l) => l.default.as_ref().map_or(l.name.map_or(l.ty.span().hi, |n| n.hi), |d| d.span().hi),
                    None => {
                        let text = self.text(*span);
                        let Some(open) = text.find("this").and_then(|i| text[i..].find('(').map(|o| i + o + 1)) else { return };
                        span.lo + open as u32
                    }
                };
                // (A default before it is one no more: each call writes it.)
                let comma = if params.is_empty() { "" } else { ", " };
                self.before_paren(end, format!("{comma}{of} {PROJECT_MARK}"));
            }
            _ => {
                if let Some(at) = place_of(m) {
                    self.mark(at, p);
                    self.serves(&mem, at, p);
                }
            }
        }
    }

    /// An interface that the project gives the type with it is served by the
    /// member as it is called there: `int32 ISized.Size() => Size__…();`.
    fn serves(&mut self, m: &Mem<'a>, at: Span, p: u16) {
        if has(modifiers(m.m), Modifier::Static) {
            return;
        }
        let n = self.text(at);
        let ix = self.ix;
        for part in ix.decls[m.owner].parts.iter().filter(|x| ix.project(**x) == p) {
            for b in &part.td.bases {
                let t = ix.ty(b, &ix.place_in(m.owner, *part));
                let Ty::Named(i, args) = &t else { continue };
                if !ix.decls[*i].is(TypeKind::Interface) || ix.members(&t, n).0.is_empty() {
                    continue;
                }
                let face = ix.own(*i, args, n).into_iter().any(|o| ix.same_call(&o, m));
                let Member::Method { return_ty, params, generic_params, .. } = m.m else {
                    return self.refuse(at, format!("several projects declare a `{n}`, and this one is for an interface: NewBF does not tell that apart yet"));
                };
                if !face && ix.methods(&t, n).iter().all(|o| !ix.same_call(o, m)) {
                    continue;
                }
                let plain = params.iter().all(|p| p.modifier.is_none() && p.default.is_none() && p.name.is_some());
                if !face || !generic_params.is_empty() || !plain {
                    return self.refuse(at, format!("several projects declare a `{n}`, and this one is for an interface: NewBF does not tell that apart yet"));
                }
                let given: Vec<String> = params.iter().map(|p| format!("{} {}", self.text(p.ty.span()), self.text(p.name.unwrap_or(at)))).collect();
                let args: Vec<&str> = params.iter().filter_map(|p| Some(self.text(p.name?))).collect();
                let text = format!(" {} {}.{n}({}) => {n}{PROJECT_MARK}{p}({});", self.text(return_ty.span()), b.span().text(ix.src(part.file)), given.join(", "), args.join(", "));
                self.edit_at(m.m.span().hi, text);
            }
        }
    }

    /// Whether `m`, which is no `override`, has a name of its own.
    pub(super) fn told_apart(&self, m: &'a Member, part: Part<'a>) -> bool {
        !self.ix.shared.names.is_empty() && place_of(m).is_some_and(|at| self.ix.shared.marks.contains_key(&(part.file, at.lo)))
    }

    /// The name of the one called `n` that is declared in `part`.
    pub(super) fn name_apart(&self, n: &str, id: usize, part: Part<'a>) -> String {
        let of = part.td.members.iter().filter(|m| member_name(m, self.ix.src(part.file)) == Some(n)).find_map(|m| self.ix.mark_of(&self.ix.mem_of(m, id)?));
        of.map_or_else(|| n.to_string(), |p| format!("{n}{PROJECT_MARK}{p}"))
    }

    /// The name that ends at `at` is written already.
    pub(super) fn taken(&mut self, at: u32) {
        if self.quiet == 0 {
            self.marked.insert((self.place.file, at));
        }
    }

    /// What is not told apart by projects is refused.
    fn marks_apart(&mut self, m: &Mem<'a>) {
        let Some(name) = member_name(m.m, self.src) else { return };
        let p = self.ix.project(m.part);
        let op = name.starts_with("operator") || name == "this";
        let mixin = matches!(m.m, Member::Mixin { .. });
        if !op && !(mixin && self.ix.mark_of(m).is_some()) {
            return;
        }
        let root = self.ix.decls[m.owner].parts[0];
        if std::ptr::eq(root.td, m.part.td) || root.td.name.text(self.ix.src(root.file)).starts_with('{') {
            return;
        }
        let from = self.ix.from.replace(0);
        let twin = self.ix.own(m.owner, &[], name).into_iter().find(|o| {
            let q = self.ix.project(o.part);
            q != 0 && q < p && (mixin || alike_types(self.ix, o, m))
        });
        self.ix.from.set(from);
        if let Some(o) = twin
            && let Some(at) = place_of(m.m)
        {
            let f = &self.ix.files[o.part.file];
            let of = format!("{}:{}", f.name, crate::lower::line_of(f.src, o.m.span()));
            let what = if mixin { format!("the mixin `{name}`") } else { format!("`{name}`") };
            self.refuse(at, format!("{what} of `{}` is declared by another project too, at {of}: NewBF does not tell these apart yet", self.ix.decls[m.owner].name));
        }
    }

    fn mark(&mut self, at: Span, p: u16) {
        let key = (self.place.file, at.hi);
        if self.quiet == 0 && self.marked.insert(key) {
            let file = self.place.file - self.first;
            self.edits.push(super::Edit { file, at: at.hi, order: -1, over: 0, text: format!("{PROJECT_MARK}{p}") });
        }
    }

    /// Two projects that this code sees have such a member, and neither sees the
    /// other's.
    fn one_of_two(&mut self, m: &Mem<'a>, at: Span) {
        let Some(n) = member_name(m.m, self.ix.src(m.part.file)) else { return };
        if self.quiet > 0 || !self.ix.is_shared(n) || self.ix.project(m.part) == 0 {
            return;
        }
        let args: Vec<Ty> = m.map.iter().map(|x| x.1.clone()).collect();
        let plain = |m: &Member| !has(modifiers(m), Modifier::Override) && !has(modifiers(m), Modifier::Static) | !matches!(m, Member::Constructor { .. });
        let all = self.ix.own(m.owner, &args, n);
        // (`[NoExtension]this()` means one that is hidden here.)
        if !all.iter().any(|o| std::ptr::eq(o.m, m.m)) {
            return;
        }
        if let Some(o) = all.iter().find(|o| self.ix.project(o.part) != self.ix.project(m.part) && plain(o.m) && plain(m.m) && self.ix.same_call(m, o)) {
            let place = |x: &Mem<'a>| {
                let f = &self.ix.files[x.part.file];
                format!("{}:{}", f.name, crate::lower::line_of(f.src, place_of(x.m).unwrap_or(x.m.span())))
            };
            let what = if n == "$ctor" { "constructor like this one".to_string() } else { format!("`{n}` like this one") };
            self.refuse(at, format!("ambiguous: `{}` has a {what} at {} and another at {}", self.ix.decls[m.owner].name, place(m), place(o)));
        }
    }

    /// `name` means `m`.
    pub(super) fn mark_use(&mut self, m: &Mem<'a>, name: Span) {
        if matches!(m.m, Member::Method { .. }) {
            self.one_of_two(m, name);
        }
        if self.quiet == 0
            && !matches!(m.m, Member::Constructor { .. })
            && let Some(p) = self.ix.mark_of(m)
        {
            self.mark(name, p);
        }
    }

    /// `name` is one of `mems`, which a type parameter has by its `where`.
    pub(super) fn mark_asked(&mut self, mems: &[Mem<'a>], name: Span) {
        let Some(m) = mems.first() else { return };
        let p = self.ix.mark_of(m);
        if mems.iter().any(|o| self.ix.mark_of(o) != p) {
            let n = self.text(name);
            return self.refuse(name, format!("several projects declare a `{n}`, and NewBF cannot tell here which is meant"));
        }
        self.mark_use(m, name);
    }

    /// A call of one of `cands` with arguments of the code's own type
    /// parameters, or of types that are not known here: lowering finds which it
    /// is, for each instance.
    pub(super) fn mark_seen(&mut self, cands: &[Cand<'a>], vals: &[Val], name: Span) -> bool {
        let n = self.text(name);
        if !self.ix.is_shared(n) || !cands.iter().any(|c| self.ix.shared.on.contains(&(c.mem.owner, n))) {
            return false;
        }
        if !vals.iter().any(|v| v.ty.is_unknown() && !matches!(v.ty, Ty::Null) || is_open(&v.ty)) {
            return false;
        }
        if self.quiet > 0 || self.marked.contains(&(self.place.file, name.hi)) {
            return true;
        }
        let told = |c: &Cand<'a>| match c.mem.m {
            Member::Method { generic_params, modifiers, .. } => {
                generic_params.is_empty()
                    && ![Modifier::Virtual, Modifier::Override, Modifier::Abstract].iter().any(|m| has(modifiers, *m))
                    && !self.ix.decls[c.mem.owner].is(TypeKind::Interface)
            }
            _ => false,
        };
        if !cands.iter().all(told) || cands.iter().all(|c| self.ix.mark_of(&c.mem).is_some()) {
            self.refuse(name, format!("several projects declare a `{n}`, and NewBF cannot tell here which is meant"));
            return true;
        }
        self.marked.insert((self.place.file, name.hi));
        let (file, p) = (self.place.file - self.first, self.ix.from.get());
        self.edits.push(super::Edit { file, at: name.hi, order: -1, over: 0, text: format!("{SEEN_MARK}{p}") });
        true
    }

    /// The class that stands for the project `p`, which is declared once.
    fn stand_in(&mut self, p: u16) -> String {
        let name = format!("{PROJECT_MARK}{p}");
        if self.quiet == 0 && self.marked.insert((usize::MAX, u32::from(p)))
            && let Some(f) = self.ix.files.iter().position(|f| f.project == p)
        {
            let at = self.ix.files[f].src.len() as u32;
            self.edits.push(super::Edit { file: f - self.first, at, order: i64::MAX, over: 0, text: format!("\nclass {name} {{ }}\n") });
        }
        name
    }

    /// The constructor `m` is called by the arguments that end at `span`.
    pub(super) fn mark_ctor(&mut self, m: &Mem<'a>, args: &[Expr], span: Span) {
        if self.quiet > 0 {
            return;
        }
        self.one_of_two(m, span);
        if let Some(p) = self.ix.mark_of(m) {
            let of = self.stand_in(p);
            let comma = if args.is_empty() { "" } else { ", " };
            self.edits.push(super::Edit { file: self.place.file - self.first, at: span.hi - 1, order: i64::MAX, over: 0, text: format!("{comma}({of})null") });
        }
    }

    /// The constructor without arguments of `t`, if it is one that another
    /// project than its own has added: what to write for it.
    fn plain_ctor_of(&mut self, t: &Ty) -> Option<String> {
        let Ty::Named(id, args) = t else { return None };
        if !self.ix.is_shared("$ctor") {
            return None;
        }
        let all = self.ix.own(*id, args, "$ctor");
        let plain = |m: &&Mem<'a>| {
            !has(modifiers(m.m), Modifier::Static)
                && matches!(m.m, Member::Constructor { params, span, .. } if params.is_empty() && !crate::lower::is_init_block(*span, self.ix.src(m.part.file)))
        };
        let p = all.iter().find(plain).and_then(|m| self.ix.mark_of(m))?;
        Some(format!("({})null", self.stand_in(p)))
    }

    /// A constructor that says nothing of its base's runs the one that its own
    /// project sees.
    pub(super) fn mark_base_ctor(&mut self, m: &'a Member, id: usize) {
        let Member::Constructor { chain: None, body, modifiers, .. } = m else { return };
        if has(modifiers, Modifier::Static) || !self.ix.any_shared() || !self.ix.decls[id].is(TypeKind::Class) {
            return;
        }
        let Some(b) = self.ix.base_class(id) else { return };
        let Some(given) = self.plain_ctor_of(&b) else { return };
        let at = match body {
            MethodBody::Block(s) => s.span().lo,
            MethodBody::Expr(e) => self.src[..e.span().lo as usize].rfind("=>").unwrap_or(0) as u32,
            MethodBody::None => return,
        };
        self.edit_at(at, format!(" : base({given}) "));
    }

    /// And so does a class without one.
    pub(super) fn mark_no_ctor(&mut self, id: usize, part: Part<'a>) {
        let d = &self.ix.decls[id];
        if !self.ix.any_shared() || !d.is(TypeKind::Class) || !std::ptr::eq(part.td, d.parts[0].td) || has(&part.td.modifiers, Modifier::Static) {
            return;
        }
        let from = self.ix.from.replace(0);
        let made = self.ix.own(id, &[], "$ctor").iter().any(|m| !has(modifiers(m.m), Modifier::Static) && !self.is_init_block(m));
        self.ix.from.set(from);
        if made {
            return;
        }
        let Some(b) = self.ix.base_class(id) else { return };
        if let Some(given) = self.plain_ctor_of(&b) {
            self.edit_at(part.td.span.hi - 1, format!(" public this() : base({given}) {{ }} "));
        }
    }

    /// `a == b` with an `operator==` of a project that this code does not see,
    /// which lowering would find: it is none here.
    pub(super) fn unseen_operator(&mut self, op: &str, lhs: &Expr, rhs: &Expr, l: &Ty, r: &Ty) {
        if self.quiet > 0 {
            return;
        }
        let between = self.src.get(lhs.span().hi as usize..rhs.span().lo as usize).unwrap_or("");
        // Two arrays of a fixed size are compared by code that belongs to their
        // type: it sees what the projects of that see, and not this one.
        if let (Ty::Sized(x, _), Ty::Sized(y, _), "==" | "!=") = (l, r, op)
            && x == y
            && let Ty::Named(i, _) = &**x
            && !self.ix.files[self.ix.decls[*i].file].user
            && let Some(at) = between.find(op)
            && !between.contains("===")
            && !between.contains("!==")
        {
            let mut of = Vec::new();
            self.ix.projects_in(x, &mut of);
            let gives = |from| {
                let was = self.ix.from.replace(from);
                let is = self.declares_op(op, x, x);
                self.ix.from.set(was);
                is
            };
            if gives(0) && !of.into_iter().any(|p| gives(if p == 0 { u16::MAX } else { p })) {
                self.edit_at(lhs.span().hi + at as u32 + 2, "=".into());
            }
            return;
        }
        if !self.ix.any_shared() || self.ix.from.get() == 0 {
            return;
        }
        let here = self.declares_op(op, l, r);
        let from = self.ix.from.replace(0);
        let some = self.declares_op(op, l, r);
        self.ix.from.set(from);
        if here || !some {
            return;
        }
        if matches!(op, "==" | "!=") && self.is_class(l) && self.is_class(r)
            && let Some(at) = between.find(op)
        {
            return self.edit_at(lhs.span().hi + at as u32 + 2, "=".into());
        }
        self.refuse(lhs.span(), format!("the `operator{op}` of these is of a project that this one does not depend on: NewBF does not tell that apart yet"));
    }

    /// Whether an operator of the types is declared for `l op r` (`!=` is the
    /// opposite of `==`).
    fn declares_op(&self, op: &str, l: &Ty, r: &Ty) -> bool {
        self.ix.symbol_gives(op, &[l, r]).is_some() || op == "!=" && self.ix.symbol_gives("==", &[l, r]).is_some()
    }
}

fn alike_types<'a>(ix: &Index<'a>, a: &Mem<'a>, b: &Mem<'a>) -> bool {
    let of = |m: &Mem<'a>| -> Option<Vec<Ty>> {
        let at = ix.place_in(m.owner, m.part);
        match m.m {
            Member::Method { params, .. } | Member::Property { index_params: params, .. } => Some(params.iter().map(|p| ix.ty(&p.ty, &at)).collect()),
            _ => None,
        }
    };
    of(a) == of(b)
}

/// Whether a type parameter is in `t`.
fn is_open(t: &Ty) -> bool {
    match t {
        Ty::Param(_) => true,
        Ty::Array(t, _) | Ty::Ptr(t) | Ty::Nullable(t) | Ty::Sized(t, _) => is_open(t),
        Ty::Named(_, a) => a.iter().any(is_open),
        Ty::Tuple(e) => e.iter().any(|(_, t)| is_open(t)),
        _ => false,
    }
}
