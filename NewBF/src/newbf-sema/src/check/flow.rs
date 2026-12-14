//! The order things happen in: a variable has a value before it is read, and
//! a method that gives a value ends with a `return`.
//!
//! N40: where upstream takes more than the paths alone allow, so does this
//! (`BfDeferredLocalAssignData`): what the right side of `&&` sets outside an
//! `if`, and what either arm of `?:` sets, is set; a `break` out of a
//! `repeat` takes nothing away; a variable of an inner block that an `else`
//! sets has its value from there on.

use newbf_lexer::Span;
use newbf_parser::{BinOp, Expr, InterpPart, PrefixKw, Stmt, SwitchArm, Type, TypeKind, UnOp};

use super::infer::Checker;
use super::ty::{Ty, attr_named};

/// The variables without a value yet. `None`: this place is never reached.
type Unset = Option<Vec<usize>>;

/// A method that gives its values one by one has no end to mind.
fn yields(s: &Stmt) -> bool {
    match s {
        Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } | Stmt::Error(_) => true,
        Stmt::Block { stmts, .. } => stmts.iter().any(yields),
        Stmt::If { then, els, .. } => yields(then) || els.as_deref().is_some_and(yields),
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::For { body, .. } | Stmt::ForEach { body, .. } => yields(body),
        Stmt::Switch { arms, .. } => arms.iter().any(|a| a.body.iter().any(yields)),
        _ => false,
    }
}

struct Var<'a> {
    name: &'a str,
    at: Span,
    reported: bool,
    /// It was given a value somewhere above.
    touched: bool,
    /// It has its value for good, as upstream has it.
    done: bool,
    /// It refers to what it holds: an object, a pointer, an array.
    refers: bool,
}

/// Which variables are older than the branch or the loop being read: those
/// before `from`. `None`: in no branch at all.
#[derive(Clone, Copy)]
struct Region {
    from: Option<usize>,
    /// The branch is an `else` inside another branch or loop.
    inner_else: bool,
}

struct Flow<'a, 'c, 'i, 'x> {
    c: &'c mut Checker<'a, 'i>,
    vars: Vec<Var<'a>>,
    /// The names in scope; `None` for one that always has a value.
    scope: Vec<(&'a str, Option<usize>)>,
    /// The constants of the method, with their truth where it is plain.
    consts: Vec<(&'a str, Option<bool>)>,
    /// The `out` parameters, by their number in `vars`.
    outs: usize,
    /// The fields to fill in, the same way.
    fields: std::ops::Range<usize>,
    ret_at: Span,
    at: Unset,
    /// What is unset where each loop or `switch` is left: its label, whether
    /// `continue` knows it, and the states at its `break`s.
    exits: Vec<(Option<&'a str>, bool, Vec<Unset>)>,
    region: Region,
    /// The variables without a value whose type is a class.
    objects: Vec<&'a str>,
    /// Reading the condition of an `if`.
    in_if: bool,
    /// Inside a `defer`: how many loops are around it.
    deferred: Option<usize>,
    /// Which of `exits` are those of a `switch`.
    switches: Vec<usize>,
    _x: std::marker::PhantomData<&'x ()>,
}

/// Where two ways meet: without a value if it is without one on either.
fn meet(a: Unset, b: Unset) -> Unset {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(mut a), Some(b)) => {
            for v in b {
                if !a.contains(&v) {
                    a.push(v);
                }
            }
            Some(a)
        }
    }
}

/// Both were read: without a value only if neither gave it one.
fn both(a: Unset, b: Unset) -> Unset {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(a), Some(b)) => Some(a.into_iter().filter(|v| b.contains(v)).collect()),
    }
}

impl<'a> Checker<'a, '_> {
    /// Read the body of a method in the order it runs.
    pub fn flow(&mut self, body: &'a Stmt, must_return: bool) {
        let ret = self.method.ret.clone().unwrap_or(Ty::Unknown);
        if yields(body) {
            return;
        }
        let outs = std::mem::take(&mut self.outs);
        let n = outs.len();
        // N43: and the fields that a struct's constructor has to fill in; a
        // parameter of the name stands before them.
        let (fields, params) = std::mem::take(&mut self.fields);
        let mut f = Flow {
            c: self,
            vars: outs
                .iter()
                .copied()
                .chain(fields.iter().map(|f| (*f, false)))
                .map(|(name, refers)| Var { name, at: body.span(), reported: false, touched: false, done: false, refers })
                .collect(),
            scope: (fields.iter().enumerate().map(|(i, f)| (*f, Some(n + i))))
                .chain(params.into_iter().map(|p| (p, None)))
                .chain(outs.iter().enumerate().map(|(i, o)| (o.0, Some(i))))
                .collect(),
            consts: Vec::new(),
            outs: n,
            fields: n..n + fields.len(),
            ret_at: body.span(),
            at: Some((0..n + fields.len()).collect()),
            exits: Vec::new(),
            region: Region { from: None, inner_else: false },
            objects: Vec::new(),
            in_if: false,
            deferred: None,
            switches: Vec::new(),
            _x: std::marker::PhantomData,
        };
        f.stmt(body);
        let ends = f.at.is_some();
        let hi = body.span().hi.saturating_sub(1);
        f.ret_at = Span { lo: hi, ..body.span() };
        f.leaves();
        if ends && must_return && ret != Ty::Void {
            let end = body.span();
            let end = Span { lo: end.hi.saturating_sub(1), ..end };
            let t = self.ix.show(&ret);
            let what = if ret.is_unknown() && t.contains('?') { "a value".to_string() } else { format!("a `{t}`") };
            self.refuse(end, format!("the method must return {what}, and can end here without one"));
        }
    }
}

impl<'a> Flow<'a, '_, '_, '_> {
    fn text(&self, s: Span) -> &'a str {
        self.c.text(s)
    }

    fn declare(&mut self, name: &'a str) {
        self.scope.push((name, None));
    }

    fn set(&mut self, name: &str) {
        let id = self.scope.iter().rev().find(|(n, _)| *n == name).and_then(|(_, v)| *v);
        let Some(id) = id else { return };
        if let Some(at) = &mut self.at {
            at.retain(|v| *v != id);
        }
        self.vars[id].touched = true;
        self.vars[id].done |= self.region.inner_else && self.region.from.is_some_and(|f| id >= f);
    }

    /// In a branch or a loop of its own.
    fn within<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let from = Some(self.vars.len());
        let was = std::mem::replace(&mut self.region, Region { from, inner_else: false });
        let r = f(self);
        self.region = was;
        r
    }

    fn read(&mut self, s: Span) {
        self.read_as(s, false);
    }

    /// `part`: only a member of what it holds is read.
    fn read_as(&mut self, s: Span, part: bool) {
        let n = self.text(s);
        let Some(id) = self.scope.iter().rev().find(|(m, _)| *m == n).and_then(|(_, v)| *v) else { return };
        let v = &self.vars[id];
        if v.done || part && v.touched || self.fields.contains(&id) {
            return;
        }
        if self.at.as_ref().is_some_and(|a| a.contains(&id)) && !v.reported {
            self.vars[id].reported = true;
            let v = &self.vars[id];
            let (name, _) = (v.name, v.at);
            self.c.refuse(s, format!("`{name}` is read before it has a value"));
        }
    }

    /// The method is left here: each `out` parameter has a value.
    fn leaves(&mut self) {
        let Some(at) = &self.at else { return };
        if let Some(&v) = at.iter().find(|&&v| v < self.outs && !self.vars[v].reported && !self.vars[v].done) {
            self.vars[v].reported = true;
            let n = self.vars[v].name;
            self.c.refuse(self.ret_at, format!("the method can end here without a value for the `out` parameter `{n}`"));
        }
        let Some(at) = &self.at else { return };
        let left: Vec<usize> = at.iter().copied().filter(|v| self.fields.contains(v) && !self.vars[*v].reported).collect();
        if !left.is_empty() {
            let names: Vec<String> = left.iter().map(|&v| format!("`{}`", self.vars[v].name)).collect();
            left.iter().for_each(|&v| self.vars[v].reported = true);
            let m = format!("the constructor of a struct gives every field a value, and can end here without one for {}", names.join(", "));
            self.c.refuse(self.ret_at, m);
        }
    }

    /// All the fields may have their values now: `this` was given away.
    fn filled(&mut self) {
        if let Some(at) = &mut self.at
            && !self.fields.is_empty()
        {
            at.retain(|v| !self.fields.contains(v));
        }
    }

    /// The field `name` of `this` is set (or a property, which sets what it
    /// likes).
    fn set_own(&mut self, name: &'a str) {
        if let Some(v) = self.fields.clone().find(|&v| self.vars[v].name == name) {
            if let Some(at) = &mut self.at {
                at.retain(|x| *x != v);
            }
        } else if self.c.own_method(name) {
            self.filled();
        }
    }

    fn scoped(&mut self, s: &'a Stmt) {
        let n = self.scope.len();
        self.stmt(s);
        self.scope.truncate(n);
    }

    fn block(&mut self, stmts: &'a [Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Block { stmts, .. } => {
                let n = self.scope.len();
                let label = self.label_of(s.span());
                if label.is_some() {
                    self.exits.push((label, false, Vec::new()));
                }
                self.block(stmts);
                if label.is_some() {
                    self.leave();
                }
                self.scope.truncate(n);
            }
            Stmt::Expr { expr, .. } => self.expr(expr),
            Stmt::Local { ty, name, init, .. } => {
                let text = self.text(*name);
                match (ty, init) {
                    (_, Some(e)) => {
                        self.expr(e);
                        if self.text(s.span()).trim_start().starts_with("const") {
                            let v = self.constant(e).flatten();
                            self.consts.push((text, v));
                        }
                        if text.starts_with('(') {
                            for n in text.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|n| !n.is_empty()) {
                                self.declare(n);
                            }
                        } else {
                            self.declare(text);
                        }
                    }
                    (Some(t), None) if self.needs_value(t) => {
                        let id = self.vars.len();
                        self.vars.push(Var { name: text, at: *name, reported: false, touched: false, done: false, refers: false });
                        self.scope.push((text, Some(id)));
                        let held = self.c.ix.ty(t, &self.c.place);
                        self.vars[id].refers = self.c.refers(&held);
                        self.objects.retain(|o| *o != text);
                        if self.c.is_class(&self.c.ix.ty(t, &self.c.place)) {
                            self.objects.push(text);
                        }
                        if let Some(at) = &mut self.at {
                            at.push(id);
                        }
                    }
                    _ => self.declare(text),
                }
            }
            Stmt::Locals { decls, .. } => self.block(decls),
            Stmt::If { cond, then, els, .. } => {
                let n = self.scope.len();
                let was = self.region;
                let no = self.within(|f| {
                    f.in_if = true;
                    let (yes, no) = f.cond(cond);
                    f.in_if = false;
                    f.at = yes;
                    f.scoped(then);
                    no
                });
                let after = std::mem::replace(&mut self.at, no);
                if let Some(e) = els {
                    // (Upstream takes the bounds of the branch around.)
                    let from = was.from.or(Some(self.vars.len()));
                    self.region = Region { from, inner_else: was.from.is_some() };
                    self.scoped(e);
                    self.region = was;
                }
                self.at = meet(after, self.at.take());
                self.scope.truncate(n);
            }
            Stmt::While { cond, body, .. } => {
                let n = self.scope.len();
                let (yes, no) = self.cond(cond);
                self.at = yes;
                self.exits.push((self.label_of(s.span()), true, Vec::new()));
                self.within(|f| f.scoped(body));
                self.at = no;
                self.leave();
                self.scope.truncate(n);
            }
            Stmt::DoWhile { body, cond, .. } => {
                self.exits.push((self.label_of(s.span()), true, Vec::new()));
                self.within(|f| f.scoped(body));
                if matches!(cond, Expr::Ident(s) if self.text(*s).is_empty()) {
                    // `do { … }`, which runs once.
                } else {
                    // (`continue` comes here with more unset than this: the
                    // condition is read as upstream reads it.)
                    let was = self.at.is_none();
                    if was {
                        self.at = Some(Vec::new());
                    }
                    let (_, no) = self.cond(cond);
                    self.at = no;
                }
                let (_, _, states) = self.exits.pop().unwrap_or_default();
                if self.at.is_none() {
                    for s in states {
                        self.at = meet(self.at.take(), s);
                    }
                }
            }
            Stmt::For { init, init_extra, cond, update, update_extra, body, .. } => {
                let n = self.scope.len();
                for s in init.iter().map(|b| &**b).chain(init_extra) {
                    self.stmt(s);
                }
                let no = match cond {
                    Some(c) => {
                        let (yes, no) = self.cond(c);
                        self.at = yes;
                        no
                    }
                    None => None,
                };
                self.exits.push((self.label_of(s.span()), true, Vec::new()));
                self.within(|f| f.scoped(body));
                for u in update.iter().chain(update_extra) {
                    if self.at.is_some() {
                        self.expr(u);
                    }
                }
                self.at = no;
                self.leave();
                self.scope.truncate(n);
            }
            Stmt::ForEach { name, iter, body, .. } => {
                let n = self.scope.len();
                self.expr(iter);
                for w in self.text(*name).split(|c: char| !c.is_alphanumeric() && c != '_').filter(|n| !n.is_empty()) {
                    self.declare(w);
                }
                let before = self.at.clone();
                self.exits.push((self.label_of(s.span()), true, Vec::new()));
                self.within(|f| f.scoped(body));
                // `for (int i < 2)` runs at least once.
                if !matches!(iter, Expr::Int(s) if crate::lower::parse_int(self.text(*s)) > 0) {
                    self.at = before;
                }
                self.leave();
                self.scope.truncate(n);
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    self.expr(e);
                }
                self.ret_at = s.span();
                if self.deferred.is_some() {
                    self.c.refuse(s.span(), "a `defer` cannot have a `return` in it".into());
                }
                self.leaves();
                self.at = None;
            }
            Stmt::Break { label, .. } => {
                let l = label.map(|l| self.text(l));
                self.jumps(s.span(), "break", l);
                let at = self.at.take();
                let to = match l {
                    Some(l) => self.exits.iter_mut().rev().find(|(n, _, _)| *n == Some(l)),
                    None => self.exits.iter_mut().rev().find(|(_, is_loop, _)| *is_loop),
                };
                if let Some((_, _, states)) = to {
                    states.push(at);
                }
            }
            Stmt::Continue { label, .. } => {
                self.jumps(s.span(), "continue", label.map(|l| self.text(l)));
                self.at = None;
            }
            Stmt::Defer { body, .. } => {
                // It runs later; what it sets is not set yet.
                let before = self.at.clone();
                let was = self.deferred.replace(self.exits.len());
                self.scoped(body);
                self.deferred = was;
                self.at = before;
            }
            Stmt::Switch { scrutinee, arms, span } => self.switch(*span, scrutinee, arms),
            Stmt::LocalFunction { name, .. } | Stmt::MixinDecl { name, .. } => self.declare(self.c.text(*name)),
            Stmt::Empty(_) | Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } | Stmt::Error(_) => {}
        }
        // `goto`-like leaving by a call that does not come back is in `expr`.
    }

    /// N43: a `break` or a `continue` has a loop around it to leave.
    fn jumps(&mut self, at: Span, word: &str, label: Option<&str>) {
        // (A mixin's is of the loop that it is put into.)
        if self.c.in_mixin() {
            return;
        }
        let to = match label {
            Some(l) => self.exits.iter().rposition(|(n, _, _)| *n == Some(l)),
            None => self.exits.iter().enumerate().rposition(|(i, (_, is_loop, _))| *is_loop && !(word == "continue" && self.switches.contains(&i))),
        };
        match (to, label) {
            (None, Some(l)) => self.c.refuse(at, format!("`{word} {l}`: nothing around it is called `{l}`")),
            (None, None) => self.c.refuse(at, format!("`{word}` has no loop around it to leave")),
            (Some(n), _) if self.deferred.is_some_and(|d| n < d) => {
                self.c.refuse(at, format!("a `defer` cannot have a `{word}` in it that leaves it"));
            }
            _ => {}
        }
    }

    /// The innermost loop or block ends: its `break`s meet here.
    fn leave(&mut self) {
        if let Some((_, _, states)) = self.exits.pop() {
            for s in states {
                self.at = meet(self.at.take(), s);
            }
        }
    }

    /// `name: while (…)`
    fn label_of(&self, s: Span) -> Option<&'a str> {
        let b = crate::lower::before_comments(self.c.src.get(..s.lo as usize)?)?.trim_end();
        let i = b.rfind(|c: char| !c.is_alphanumeric() && c != '_').map_or(0, |i| i + 1);
        let before = b[..i].trim_end();
        // (A line's comment before it.)
        let before = match before.rfind('\n').map_or(before, |n| &before[n + 1..]) {
            l if l.contains("//") => "",
            _ => before,
        };
        // (`case x:` before a block is no label.)
        (!b[i..].is_empty() && (before.is_empty() || before.ends_with([';', '{', '}', ':', '/', ')']))).then_some(&b[i..])
    }

    fn switch(&mut self, span: Span, on: &'a Expr, arms: &'a [SwitchArm]) {
        self.expr(on);
        let start = self.at.clone();
        let mut out: Unset = None;
        let mut falls: Unset = None;
        // `break` in an arm leaves the `switch`.
        self.switches.push(self.exits.len());
        self.exits.push((self.label_of(span), true, Vec::new()));
        let mut default = false;
        let mut dots = false;
        for a in arms {
            let n = self.scope.len();
            default |= a.pattern.is_none();
            self.at = start.clone();
            for p in a.pattern.iter().chain(&a.extra) {
                if crate::lower::when_pattern(p, self.c.src) {
                    self.expr(p);
                    continue;
                }
                dots |= self.is_case(p);
                self.pattern(p);
            }
            if let Some(g) = &a.guard {
                let (yes, _) = self.cond(g);
                self.at = yes;
            }
            self.at = meet(self.at.take(), falls.take());
            self.within(|f| f.block(&a.body));
            let falls_on = a.body.iter().any(|s| matches!(s, Stmt::Expr { expr: Expr::Ident(s), .. } if self.text(*s) == "fallthrough"))
                || a.body.last().is_some_and(|s| self.text(s.span()).starts_with("fallthrough"));
            if falls_on {
                falls = self.at.take();
            } else {
                out = meet(out, self.at.take());
            }
            self.scope.truncate(n);
        }
        // (A `switch` on an enum that leaves a case out is refused as such.)
        if !default && !dots {
            out = meet(out, start);
        }
        self.at = out;
        self.switches.pop();
        self.leave();
    }

    fn is_case(&self, p: &Expr) -> bool {
        match p {
            Expr::DotIdent { .. } | Expr::Member { .. } => true,
            Expr::Call { callee, .. } => self.is_case(callee) || matches!(**callee, Expr::Ident(_)),
            Expr::Ident(s) => self.c.after_word(*s, "let") || self.c.after_word(*s, "var") || self.text(*s).starts_with(char::is_uppercase),
            Expr::Bool(_) => true,
            Expr::Tuple { elems, .. } => elems.iter().any(|e| self.is_case(e)),
            _ => false,
        }
    }

    fn pattern(&mut self, p: &'a Expr) {
        match p {
            Expr::Call { args, .. } => args.iter().for_each(|a| self.pattern(a)),
            Expr::Tuple { elems, .. } => elems.iter().for_each(|a| self.pattern(a)),
            Expr::Named { value, .. } => self.pattern(value),
            Expr::Prefix { kw: PrefixKw::Out, operand, .. } => self.out(operand),
            Expr::Ident(s) => {
                if self.c.after_word(*s, "let") || self.c.after_word(*s, "var") {
                    self.declare(self.c.text(*s));
                } else if let Some(n) = self.follows(*s) {
                    self.declare(n);
                } else {
                    self.read(*s);
                }
            }
            Expr::CondDecl { name, .. } => self.declare(self.c.text(*name)),
            Expr::DotIdent { .. } | Expr::Member { .. } => {}
            e => self.expr(e),
        }
    }

    /// The name after a type, in `int x`.
    fn follows(&self, s: Span) -> Option<&'a str> {
        let rest = self.c.src.get(s.hi as usize..)?.strip_prefix(' ')?.trim_start();
        let n = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
        (rest.starts_with(|c: char| c.is_alphabetic() || c == '_') && !matches!(&rest[..n], "when" | "is" | "as" | "case" | "in" | "else"))
            .then_some(&rest[..n])
    }

    fn out(&mut self, e: &'a Expr) {
        match e {
            Expr::Ident(s) => {
                if self.c.after_word(*s, "let") || self.c.after_word(*s, "var") {
                    self.declare(self.c.text(*s));
                } else if let Some(n) = self.follows(*s) {
                    self.declare(n);
                } else {
                    self.set(self.c.text(*s));
                }
            }
            Expr::Paren { inner, .. } => self.out(inner),
            e => self.target(e),
        }
    }

    /// The place an assignment writes to.
    fn target(&mut self, e: &'a Expr) {
        match e {
            Expr::Ident(s) => {
                let n = self.c.text(*s);
                if self.fields.is_empty() || self.scope.iter().any(|(m, _)| *m == n) { self.set(n) } else { self.set_own(n) }
            }
            Expr::This(_) => self.filled(),
            Expr::Member { base, name, .. } if matches!(**base, Expr::This(_)) && !self.fields.is_empty() => self.set_own(self.c.text(*name)),
            Expr::Paren { inner, .. } => self.target(inner),
            // `n.x = 1` and `a[0] = 1` through a reference write to what it
            // refers to, so it needs its value first.
            Expr::Member { base, .. } | Expr::Index { base, .. } if self.referred(base).is_some() => {
                if let Expr::Index { args, .. } = e {
                    args.iter().for_each(|a| self.expr(a));
                }
                if let Some(s) = self.referred(base) {
                    self.read_as(s, true);
                }
            }
            // A struct filled in field by field: as if all at once.
            Expr::Member { base, .. } => self.target(base),
            Expr::Index { base, args, .. } => {
                args.iter().for_each(|a| self.expr(a));
                self.target(base);
            }
            Expr::Tuple { elems, .. } => elems.iter().for_each(|a| self.target(a)),
            e => self.expr(e),
        }
    }

    /// The variable that `e` is, or is a part of, where that is a class's, a
    /// pointer or an array.
    fn referred(&self, e: &'a Expr) -> Option<Span> {
        match e {
            Expr::Ident(s) => {
                let n = self.text(*s);
                let id = self.scope.iter().rev().find(|(m, _)| *m == n)?.1?;
                self.vars[id].refers.then_some(*s)
            }
            Expr::Paren { inner, .. } => self.referred(inner),
            Expr::Member { base, .. } | Expr::Index { base, .. } => self.referred(base),
            _ => None,
        }
    }

    /// N43: what the right side of an `&&` or a `||` declared (the names from
    /// `n` on) has no value where that side was not read. (Upstream refuses
    /// to declare anything there.)
    fn skipped(&mut self, n: usize, at: &mut Unset) {
        let Some(at) = at else { return };
        for (name, id) in &mut self.scope[n..] {
            let id = *id.get_or_insert_with(|| {
                self.vars.push(Var { name, at: self.ret_at, reported: false, touched: false, done: false, refers: false });
                self.vars.len() - 1
            });
            if !at.contains(&id) {
                at.push(id);
            }
        }
    }

    /// What is unset where `e` is true, and where it is false.
    fn cond(&mut self, e: &'a Expr) -> (Unset, Unset) {
        match e {
            Expr::Paren { inner, .. } => self.cond(inner),
            Expr::Bool(s) => {
                let at = self.at.take();
                if self.text(*s) == "true" { (at, None) } else { (None, at) }
            }
            Expr::Unary { op: UnOp::Not, operand, .. } => {
                let (a, b) = self.cond(operand);
                (b, a)
            }
            Expr::Binary { op: BinOp::And, lhs, rhs, .. } => {
                let (yes, mut no) = self.cond(lhs);
                self.at = yes.clone();
                let n = self.scope.len();
                let (yes2, no2) = self.cond(rhs);
                self.skipped(n, &mut no);
                if self.in_if {
                    return (yes2, meet(no, no2));
                }
                let after = meet(yes2.clone(), no2.clone());
                let set = |v: &usize| yes.as_ref().is_some_and(|y| y.contains(v)) && after.as_ref().is_some_and(|a| !a.contains(v));
                let no = no.map(|no| no.into_iter().filter(|v| !set(v)).collect());
                (yes2, meet(no, no2))
            }
            Expr::Binary { op: BinOp::Or, lhs, rhs, .. } => {
                let (mut yes, no) = self.cond(lhs);
                self.at = no;
                let n = self.scope.len();
                let (yes2, no) = self.cond(rhs);
                self.skipped(n, &mut yes);
                (meet(yes, yes2), no)
            }
            e => {
                self.expr(e);
                match self.constant(e) {
                    Some(Some(true)) => (self.at.take(), None),
                    Some(Some(false)) => (None, self.at.take()),
                    // Known to the compiler and not here: nothing after it
                    // is said to be reached without a value.
                    Some(None) => (self.at.take(), None),
                    None => (self.at.clone(), self.at.take()),
                }
            }
        }
    }

    /// Whether `e` is a constant, and its truth where that is plain.
    fn constant(&self, e: &'a Expr) -> Option<Option<bool>> {
        match e {
            Expr::Bool(s) => Some(Some(self.text(*s) == "true")),
            Expr::Int(_) | Expr::Char(_) | Expr::SizeOf { .. } | Expr::OffsetOf { .. } | Expr::TypeOf { .. } => Some(None),
            Expr::Paren { inner, .. } => self.constant(inner),
            Expr::Unary { operand, .. } => self.constant(operand).map(|_| None),
            Expr::Binary { lhs, rhs, .. } => {
                self.constant(lhs)?;
                self.constant(rhs).map(|_| None)
            }
            Expr::Prefix { kw: PrefixKw::Sizeof | PrefixKw::Alignof | PrefixKw::Strideof | PrefixKw::Typeof, .. } => Some(None),
            Expr::Ident(s) => {
                let n = self.text(*s);
                if self.scope.iter().any(|(m, _)| *m == n) {
                    return self.consts.iter().rev().find(|(m, _)| *m == n).map(|(_, v)| *v);
                }
                let (m, _) = self.c.bare_member(n)?;
                self.const_field(m.m)
            }
            Expr::Member { base, name, .. } => {
                if let Expr::TypeOf { .. } = **base {
                    return Some(None);
                }
                let Expr::Ident(b) = &**base else { return None };
                let t = self.c.ix.generic_here(&[self.text(*b)], Vec::new(), &self.c.place)?;
                let (m, _) = self.c.ix.members(&t, self.text(*name));
                self.const_field(m.first()?.m)
            }
            _ => None,
        }
    }

    fn const_field(&self, m: &'a newbf_parser::Member) -> Option<Option<bool>> {
        match m {
            newbf_parser::Member::Field { modifiers, init, .. } if super::ty::has(modifiers, newbf_parser::Modifier::Const) => {
                Some(match init {
                    Some(Expr::Bool(_)) => match init.as_ref().map(|e| e.span()) {
                        Some(s) => Some(s.hi - s.lo == 4),
                        None => None,
                    },
                    _ => None,
                })
            }
            _ => None,
        }
    }

    fn value(&mut self, e: &'a Expr) {
        let (yes, no) = self.cond(e);
        self.at = meet(yes, no);
    }

    fn expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Ident(s) => self.read(*s),
            Expr::Paren { inner, .. } | Expr::Named { value: inner, .. } => self.expr(inner),
            Expr::Unary { op: UnOp::AddrOf, operand, .. } => self.target(operand),
            Expr::Binary { op: BinOp::And | BinOp::Or, .. } | Expr::Unary { op: UnOp::Not, .. } => self.value(e),
            Expr::Unary { operand, .. } | Expr::PostInc { operand, .. } | Expr::PostDec { operand, .. } => self.expr(operand),
            Expr::Binary { op: BinOp::Case, lhs, rhs, .. } => {
                self.expr(lhs);
                self.pattern(rhs);
            }
            Expr::Binary { op: BinOp::Is | BinOp::As, lhs, .. } => self.expr(lhs),
            Expr::Binary { op: BinOp::NullCoalesce, lhs, rhs, .. } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            Expr::Binary { lhs, rhs, .. } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            Expr::Assign { op, target, value, .. } => {
                if *op != newbf_parser::AssignOp::Assign {
                    self.expr(target);
                }
                self.expr(value);
                self.target(target);
            }
            Expr::Ternary { cond, then, els, .. } => {
                let (yes, no) = self.cond(cond);
                self.at = yes;
                self.expr(then);
                let a = std::mem::replace(&mut self.at, no);
                self.expr(els);
                self.at = both(a, self.at.take());
            }
            Expr::Call { callee, args, .. } => {
                // `nameof(x)`, `sizeof(x)` read nothing.
                let word = match &**callee {
                    Expr::Ident(s) => self.text(*s),
                    _ => "",
                };
                if matches!(word, "nameof" | "comptype" | "decltype" | "rettype" | "default" | "typeof" | "sizeof" | "alignof" | "strideof") {
                    return;
                }
                if !self.fields.is_empty()
                    && match &**callee {
                        Expr::Ident(s) => self.c.own_method(self.c.text(*s)),
                        Expr::Generic { .. } => true,
                        Expr::Member { base, .. } => matches!(**base, Expr::This(_) | Expr::Base(_)),
                        _ => false,
                    }
                {
                    self.filled();
                }
                match &**callee {
                    // A method's name, unless it is a variable.
                    Expr::Generic { .. } => {}
                    // `s.this(…)`
                    Expr::Member { base, name, .. } if self.text(*name) == "this" => self.target(base),
                    Expr::Member { base, .. } => self.receiver(base),
                    c => self.expr(c),
                }
                for a in args {
                    match a {
                        Expr::Ident(s) if self.c.after_word(*s, "var") || self.c.after_word(*s, "let") => self.declare(self.c.text(*s)),
                        a => self.expr(a),
                    }
                }
                let n = match &**callee {
                    Expr::Ident(s) => self.text(*s),
                    Expr::Member { name, .. } => self.text(*name),
                    _ => "",
                };
                if self.c.ix.no_return.contains(n) {
                    self.at = None;
                }
            }
            Expr::MixinCall { callee, args, .. } => {
                // It may set what it is given, and it may not come back.
                self.filled();
                for a in args {
                    match a {
                        Expr::Ident(s) => self.set(self.c.text(*s)),
                        a => self.expr(a),
                    }
                }
                let n = match &**callee {
                    Expr::Ident(s) => self.text(*s),
                    Expr::Member { name, .. } => self.text(*name),
                    _ => "",
                };
                if self.c.ix.leaving_mixins.contains(n) {
                    self.at = None;
                }
            }
            Expr::Index { base, args, .. } => {
                self.expr(base);
                args.iter().for_each(|a| self.expr(a));
            }
            Expr::This(_) => self.filled(),
            Expr::Member { base, .. } => match &**base {
                Expr::This(_) => {}
                // Upstream does not look at the object a member is read of.
                Expr::Ident(s) if self.is_object(*s) => self.read_as(*s, true),
                b => self.receiver(b),
            },
            Expr::Prefix { kw, operand, .. } => match kw {
                PrefixKw::Out => self.out(operand),
                PrefixKw::Ref | PrefixKw::Mut if !self.fields.is_empty() => {
                    self.expr(operand);
                    self.target(operand);
                }
                PrefixKw::Sizeof | PrefixKw::Alignof | PrefixKw::Strideof | PrefixKw::Typeof | PrefixKw::Nameof | PrefixKw::Comptype | PrefixKw::Default => {}
                PrefixKw::New | PrefixKw::Scope | PrefixKw::Append | PrefixKw::Box => self.made(operand),
                _ => self.expr(operand),
            },
            Expr::Cast { operand, .. } => self.expr(operand),
            Expr::CondDecl { name, init, .. } => {
                self.expr(init);
                self.declare(self.c.text(*name));
            }
            Expr::Tuple { elems, .. } => elems.iter().for_each(|a| self.expr(a)),
            Expr::Block { stmts, value, .. } => {
                let n = self.scope.len();
                self.block(stmts);
                if let Some(v) = value {
                    self.expr(v);
                }
                self.scope.truncate(n);
            }
            Expr::Initializer { base, entries, .. } => {
                self.expr(base);
                for e in entries {
                    match e {
                        Expr::Assign { value, .. } => self.expr(value),
                        Expr::Block { .. } => {}
                        e => self.expr(e),
                    }
                }
            }
            // It runs later, or elsewhere.
            Expr::Lambda { span, params, body } => self.lambda(*span, params, body),
            Expr::Interp { parts, .. } => {
                for p in parts {
                    if let InterpPart::Hole(h) = p {
                        self.expr(h);
                    }
                }
            }
            _ => {}
        }
    }

    /// `x.F()`, `x.f`: a name that is a type's is no variable.
    fn receiver(&mut self, e: &'a Expr) {
        self.expr(e);
    }

    /// Whether the name is a variable that holds an object.
    fn is_object(&self, s: Span) -> bool {
        self.objects.contains(&self.text(s))
    }

    /// N43: a lambda copies the variables that it reads where it is made, so
    /// they have their values by then. (One with a `[&]` before it refers to
    /// them, and may come first.)
    fn lambda(&mut self, span: Span, params: &'a [Span], body: &'a Stmt) {
        let src = self.c.src;
        let listed = src.get(..span.lo as usize).is_none_or(|b| b.trim_end().ends_with(']'));
        let head = self.text(span).split("=>").next().unwrap_or("").trim_start();
        if listed || head.starts_with('[') || params.is_empty() && !matches!(head.trim_end(), "" | "()") {
            return;
        }
        let Some(at) = self.at.clone() else { return };
        let fields = std::mem::replace(&mut self.fields, 0..0);
        let outs = std::mem::take(&mut self.outs);
        let exits = std::mem::take(&mut self.exits);
        let switches = std::mem::take(&mut self.switches);
        let deferred = self.deferred.take();
        let marks: Vec<(bool, bool)> = self.vars.iter().map(|v| (v.touched, v.done)).collect();
        let ret_at = self.ret_at;
        self.at = Some(at.iter().copied().filter(|v| !fields.contains(v)).collect());
        let n = self.scope.len();
        params.iter().for_each(|p| self.declare(self.c.text(*p)));
        self.within(|f| f.stmt(body));
        self.scope.truncate(n);
        for (v, (touched, done)) in self.vars.iter_mut().zip(marks) {
            (v.touched, v.done) = (touched, done);
        }
        self.ret_at = ret_at;
        (self.fields, self.outs, self.exits) = (fields, outs, exits);
        (self.switches, self.deferred, self.at) = (switches, deferred, Some(at));
    }

    /// What is after `new`: a type, with arguments.
    fn made(&mut self, e: &'a Expr) {
        match e {
            Expr::Call { callee, args, .. } => {
                if let Expr::Index { args, .. } = &**callee {
                    args.iter().for_each(|a| self.expr(a));
                }
                args.iter().for_each(|a| self.expr(a));
            }
            Expr::Index { args, .. } => args.iter().for_each(|a| self.expr(a)),
            Expr::Initializer { base, entries, .. } => {
                self.made(base);
                for e in entries {
                    match e {
                        Expr::Assign { value, .. } => self.expr(value),
                        Expr::Block { .. } => {}
                        e => self.expr(e),
                    }
                }
            }
            Expr::Ident(_) | Expr::Member { .. } | Expr::Generic { .. } => {}
            e => self.expr(e),
        }
    }

    /// Whether a variable of the type `t` is without a value until it is
    /// given one. (A struct without fields has none to give; an array of a
    /// fixed size is filled in place.)
    fn needs_value(&self, t: &'a Type) -> bool {
        match self.c.ix.ty(t, &self.c.place) {
            Ty::Prim(_) | Ty::Ptr(_) | Ty::Array(..) | Ty::Nullable(_) | Ty::Fn { .. } => true,
            Ty::Named(i, _) => {
                let d = &self.c.ix.decls[i];
                if d.is(TypeKind::Class) || d.is(TypeKind::Interface) {
                    return true;
                }
                if d.is(TypeKind::Enum) {
                    return true;
                }
                d.parts.iter().any(|p| {
                    let src = self.c.ix.src(p.file);
                    p.td.members.iter().any(|m| {
                        matches!(m, newbf_parser::Member::Field { modifiers, .. }
                            if !super::ty::has(modifiers, newbf_parser::Modifier::Static) && !super::ty::has(modifiers, newbf_parser::Modifier::Const))
                    }) && !attr_named(&p.td.attributes, src, "Union")
                })
            }
            _ => false,
        }
    }
}
