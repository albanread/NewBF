//! The walk over the program's methods: the type of each expression, and the
//! places a value must convert to the type that is wanted.

use std::rc::Rc;

use newbf_lexer::Span;
use newbf_parser::{
    AccessorKind, AssignOp, BinOp, Expr, InterpPart, Item, Member, MethodBody, Modifier, Param, ParamModifier, PrefixKw,
    Stmt, Type, TypeDecl, TypeKind, UnOp,
};

use super::Refusal;
use super::ask::What;
use super::conv::{Tri, Val};
use super::ty::{Found, Index, Mem, Part, Place, Prim, Ty, dotted, has, modifiers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LocalKind {
    Var,
    Let,
    /// A parameter that is not `ref`, `out` or `mut`: it cannot be changed.
    Param,
}

#[derive(Clone)]
pub(super) struct Local<'a> {
    pub name: &'a str,
    pub val: Val,
    pub kind: LocalKind,
    /// Its type is written at its declaration.
    pub declared: bool,
    /// Its value is a `new T()` or a `scope T()`.
    made: bool,
    /// It is a lambda's parameter.
    lambda: bool,
    /// It is a local function: what it takes and gives.
    func: Option<(Vec<Ty>, Ty)>,
    /// How few and how many arguments a local function takes.
    counts: (usize, usize),
    /// N42: the same of a generic one, and its type parameters.
    generic: Option<Rc<Generic<'a>>>,
    /// The refusal of what it is made of.
    fault: Option<usize>,
    /// N42: where an argument (`let x`) declares it.
    at: u32,
    /// N44: the how many-th local it is.
    nth: usize,
    /// N44: it is a mixin inside a method.
    mixin: Option<(&'a [Param], &'a Stmt)>,
    /// N47: a local function, as it is written.
    pub stmt: Option<&'a Stmt>,
}

struct Generic<'a> {
    gps: Vec<&'a str>,
    takes: Vec<Ty>,
    gives: Ty,
}

/// The method whose body is being read.
#[derive(Clone, Default)]
pub(super) struct Method {
    pub is_static: bool,
    pub is_mut: bool,
    pub is_ctor: bool,
    /// What `return` gives.
    pub ret: Option<Ty>,
    /// In a lambda or a local function.
    pub nested: bool,
    /// N44: copied from an interface, whose `I.F` are meant there.
    copied: bool,
    /// Where its own locals begin: a lambda may name its parameters as it
    /// likes.
    base: usize,
    /// The types `return` gave, in a lambda whose own is to be found.
    rets: Vec<Ty>,
}

/// What `gps` stand for in `p`, where a `v` is given.
pub(super) fn bind_to<'s>(p: &Ty, v: &Ty, gps: &[&'s str], out: &mut Vec<(&'s str, Ty)>) {
    match (p, v) {
        (Ty::Param(n), t) if !t.is_open() && !matches!(t, Ty::Null | Ty::Void) => {
            if let Some(g) = gps.iter().find(|g| ***g == **n) {
                match out.iter_mut().find(|(m, _)| m == g) {
                    Some((_, x)) if x != t => *x = Ty::Unknown,
                    Some(_) => {}
                    None => out.push((g, t.clone())),
                }
            }
        }
        (Ty::Named(a, x), Ty::Named(b, y)) if a == b => x.iter().zip(y.iter()).for_each(|(a, b)| bind_to(a, b, gps, out)),
        (Ty::Array(a, _), Ty::Array(b, _)) | (Ty::Ptr(a), Ty::Ptr(b)) | (Ty::Nullable(a), Ty::Nullable(b)) | (Ty::Sized(a, _), Ty::Sized(b, _)) => bind_to(a, b, gps, out),
        (Ty::Tuple(x), Ty::Tuple(y)) if x.len() == y.len() => x.iter().zip(y.iter()).for_each(|(a, b)| bind_to(&a.1, &b.1, gps, out)),
        (Ty::Fn { ret: r, params: x, .. }, Ty::Fn { ret: s, params: y, .. }) if x.len() == y.len() => {
            bind_to(r, s, gps, out);
            x.iter().zip(y.iter()).for_each(|(a, b)| bind_to(a, b, gps, out));
        }
        _ => {}
    }
}

/// A method, constructor or indexer that a call may mean.
pub(super) struct Cand<'a> {
    pub mem: Mem<'a>,
    pub params: &'a [Param],
    pub ret: Ty,
    /// Each parameter's type; `Unknown` for one given by `ref`.
    pub tys: Vec<Ty>,
    /// Its own type parameters.
    pub gps: Vec<&'a str>,
}

/// N45: see [`Checker::told`].
enum Told {
    /// `=> M`: what each `M` takes.
    Method(Vec<Vec<Ty>>),
    /// `(.)x`: the `x`.
    Cast(Val),
    /// `new box x`: the type of `x`.
    Box(Ty),
    /// `(1, "a")`: the elements.
    Tuple(Vec<Val>),
}

pub(super) struct Checker<'a, 'x> {
    pub ix: &'x Index<'a>,
    pub out: Vec<Refusal>,
    pub edits: Vec<super::Edit>,
    /// N45: an argument of the call was made what it points to.
    through_ptr: bool,
    /// The number of the program's first file.
    pub first: usize,
    /// The edits that go with the own names of methods told apart by their
    /// `where` clauses (by the type and the name of them), and those of them
    /// that a call means for which only lowering, with the type arguments
    /// at hand, can choose: these keep the one name.
    twin_edits: Vec<(std::ops::Range<usize>, (usize, &'a str))>,
    open_twins: crate::fxmap::HashSet<(usize, &'a str)>,
    /// Where a name of [`Index::same_names`] was read, by file and place.
    same_read: crate::fxmap::HashSet<(usize, u32)>,
    seen: crate::fxmap::HashSet<(usize, u32, String)>,
    /// The refusal that the statement read now, or a variable in it, has had.
    fault: Option<usize>,
    pub place: Place<'a>,
    /// The member that is read.
    pub of: Option<&'a Member>,
    pub src: &'a str,
    pub method: Method,
    pub locals: Vec<Local<'a>>,
    /// Reading `: this(…)` or `: base(…)`.
    pub chaining: bool,
    /// The `out` parameters of the method, and whether what they hold refers
    /// to something (an object, a pointer, an array).
    pub outs: Vec<(&'a str, Ty)>,
    /// N43: the fields that a struct's constructor has to give a value, and
    /// the names of its parameters.
    pub fields: (Vec<(&'a str, Ty)>, Vec<&'a str>),
    /// Above zero: nothing is reported.
    /// The tuple read next is a variable's whole value: its constants have the
    /// types they have alone.
    whole_body: Option<u32>,
    plain_tuple: bool,
    /// N44: what the calls and sums in this statement gave when they were asked quietly:
    /// each link of `a.B().C().D()` asks for those before it more than once.
    asked: crate::fxmap::HashMap<(usize, [usize; 5]), Vec<(Ty, Val)>>,
    /// How many locals were bound.
    binds: usize,
    /// N45: what an argument is whose type only its parameter tells, by its place.
    told: crate::fxmap::HashMap<(usize, u32), Told>,
    /// N43: the `a - b` read next is a variable's whole value, and nothing
    /// says of what type that is.
    alone: bool,
    any_values: bool,
    /// N47: the names that a `let` before the whole case declares.
    worded: Vec<Span>,
    pub quiet: u32,
    /// Above zero: in the arguments of a `[Friend]` call, which it is for too.
    friend: u32,
    /// N42: names that two locals had at once.
    hidden: crate::fxmap::HashSet<&'a str>,
    /// What the last call takes where its `.. x` stands.
    given_ty: Option<Ty>,
    /// N43: what is noted now is a generic method's receiver.
    note_all: bool,
    /// N43: how many loops of the method are around.
    rounds: u32,
    /// The expressions without a type, where someone asks for them, and how
    /// many expressions were read.
    pub untyped: Option<Vec<Untyped>>,
    pub read: usize,
    /// N42: the members of [`Index::hidden`] that generic code asks of a type
    /// parameter: the name, and the interface or class that its `where` names.
    pub vias: Vec<(String, String)>,
    /// N42: set while a lambda is read to see whether a type suits it: the
    /// members that no number has, met so far.
    trial: Option<u32>,
    /// N42: where the method of the last `=> M` is named.
    bound: Option<u32>,
    pub warnings: Vec<String>,
    /// N46: where a name has had its project's mark (shared.rs).
    pub marked: crate::fxmap::HashSet<(usize, u32)>,
    /// N46: reading `: [NoExtension]this()`.
    own_only: bool,
}

/// An expression whose type this pass did not find.
pub(super) struct Untyped {
    pub file: usize,
    pub at: Span,
    pub kind: &'static str,
    /// Every expression in it has a type.
    pub first: bool,
}

/// What the class is called that a static field of an enum is put in.
const APART: &str = "__nbapart";

/// N43: the name of `.Name`, `.Name(…)` (`.` itself of `.(…)`).
/// The two that a ternary chooses from, or that `|`, `&` and `^` are between.
fn cases_of(e: &Expr) -> Option<[&Expr; 2]> {
    match e {
        Expr::Ternary { then, els, .. } => Some([then, els]),
        Expr::Binary { op: BinOp::BitOr | BinOp::BitAnd | BinOp::BitXor, lhs, rhs, .. } => Some([lhs, rhs]),
        _ => None,
    }
}

/// N47: the first name in `.A | .B` and `b ? .A : .B`.
fn case_in(e: &Expr) -> Option<Span> {
    cases_of(crate::lower::strip_parens(e))?.into_iter().find_map(|e| match crate::lower::strip_parens(e) {
        Expr::DotIdent { name, .. } => Some(*name),
        e => case_in(e),
    })
}

fn dot_name(e: &Expr) -> Option<Span> {
    match e {
        Expr::Named { value, .. } => dot_name(value),
        Expr::DotIdent { name, .. } => Some(*name),
        Expr::Call { callee, .. } => dot_name(callee),
        _ => None,
    }
}

/// What comes after this place, but for comments.
fn comes(mut after: &str) -> Option<char> {
    loop {
        after = after.trim_start();
        after = match after.as_bytes() {
            [b'/', b'/', ..] => &after[after.find('\n')?..],
            [b'/', b'*', ..] => &after[after.find("*/")? + 2..],
            _ => return after.chars().next(),
        };
    }
}

/// Whether the value of `e` may be a string literal's.
fn gives_literal(e: &Expr) -> bool {
    match e {
        Expr::Str(_) => true,
        Expr::Paren { inner, .. } => gives_literal(inner),
        Expr::Binary { op: BinOp::Add, lhs, rhs, .. } => gives_literal(lhs) && gives_literal(rhs),
        Expr::Ternary { then, els, .. } => gives_literal(then) || gives_literal(els),
        _ => false,
    }
}

/// The one `a?.b` of `a?.b.c`.
fn first_asked(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Member { base, conditional: true, .. } => (!asks_null(base)).then_some(e),
        Expr::Member { base, .. } => first_asked(base),
        _ => None,
    }
}

/// Whether `e` is of a chain with a `?.` in it.
fn asks_null(e: &Expr) -> bool {
    match e {
        Expr::Member { conditional: true, .. } => true,
        Expr::Member { base, .. } | Expr::Index { base, .. } | Expr::Generic { base, .. } => asks_null(base),
        Expr::Call { callee, .. } => asks_null(callee),
        _ => false,
    }
}

/// The `?` of `F<int, ?>(x)`.
fn left_open(t: &Ty) -> bool {
    matches!(t, Ty::Param(n) if &**n == "?")
}

fn kind_of(e: &Expr) -> &'static str {
    match e {
        Expr::Int(_) | Expr::Float(_) | Expr::Char(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null(_) => "literal",
        Expr::Interp { .. } => "interpolated",
        Expr::Ident(_) => "name",
        Expr::This(_) | Expr::Base(_) => "this",
        Expr::Paren { .. } => "paren",
        Expr::Unary { .. } | Expr::PostInc { .. } | Expr::PostDec { .. } => "unary",
        Expr::Binary { op: BinOp::Is | BinOp::As, .. } => "is, as",
        Expr::Binary { op: BinOp::NullCoalesce, .. } => "??",
        Expr::Binary { op: BinOp::Range | BinOp::ClosedRange, .. } => "range",
        Expr::Binary { .. } => "binary",
        Expr::Assign { .. } => "assign",
        Expr::Ternary { .. } => "?:",
        Expr::Call { callee, .. } => match &**callee {
            Expr::DotIdent { .. } => "call .X()",
            Expr::Member { .. } => "call a.b()",
            Expr::Ident(_) => "call f()",
            Expr::Generic { .. } => "call f<T>()",
            _ => "call",
        },
        Expr::MixinCall { .. } => "mixin",
        Expr::Index { .. } => "index",
        Expr::Member { conditional: true, .. } => "a?.b",
        Expr::Member { .. } => "a.b",
        Expr::DotIdent { .. } => ".x",
        Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope | PrefixKw::Append | PrefixKw::Box, .. } => "new",
        Expr::Prefix { .. } => "prefix",
        Expr::Generic { .. } => "a<T>",
        Expr::Cast { .. } => "cast",
        Expr::Block { .. } => "block",
        Expr::Tuple { .. } => "tuple",
        Expr::Initializer { .. } => "initializer",
        Expr::Lambda { .. } => "lambda",
        _ => "other",
    }
}

/// N42: whether more than one character is between the quotes of `'…'`.
fn long_char(text: &str) -> bool {
    let Some(t) = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) else { return false };
    let Some(esc) = t.strip_prefix('\\') else { return t.chars().nth(1).is_some() };
    let rest = match esc.as_bytes().first() {
        Some(b'x') => esc.get(3..),
        Some(b'u') => esc.find('}').map(|i| &esc[i + 1..]),
        _ => esc.get(1..),
    };
    rest.is_some_and(|r| !r.is_empty())
}

impl<'a, 'x> Checker<'a, 'x> {
    pub fn new(ix: &'x Index<'a>) -> Self {
        Checker {
            ix,
            edits: Vec::new(),
            through_ptr: false,
            twin_edits: Vec::new(),
            trial: None,
            bound: None,
            warnings: Vec::new(),
            marked: Default::default(),
            own_only: false,
            open_twins: Default::default(),
            same_read: Default::default(),
            first: ix.files.iter().position(|f| f.user).unwrap_or(0),
            out: Vec::new(),
            seen: Default::default(),
            place: Place::default(),
            of: None,
            src: "",
            method: Method::default(),
            locals: Vec::new(),
            chaining: false,
            outs: Vec::new(),
            fields: Default::default(),
            quiet: 0,
            friend: 0,
            hidden: Default::default(),
            given_ty: None,
            note_all: false,
            rounds: 0,
            plain_tuple: false,
            whole_body: None,
            asked: Default::default(),
            binds: 0,
            told: Default::default(),
            alone: false,
            any_values: false,
            worded: Vec::new(),
            untyped: None,
            read: 0,
            fault: None,
            vias: Vec::new(),
        }
    }

    /// N42: `t.M()` in generic code means the `M` of what `T : IFace` names,
    /// whatever a type given for `T` has of that name beside it.
    fn via(&mut self, p: &str, name: Span) {
        let n = self.text(name);
        if self.quiet == 0 && self.ix.is_shared(n) {
            let mems = self.asked_members(p, n);
            self.mark_asked(&mems, name);
        }
        if self.quiet > 0 || !self.ix.hidden.contains(n) {
            return;
        }
        let mems = self.asked_members(p, n);
        let Some(m) = mems.first() else { return };
        if mems.iter().any(|m| matches!(m.m, Member::Method { generic_params, .. } if !generic_params.is_empty())) {
            return;
        }
        let key = (n.to_string(), self.ix.decls[m.owner].name.to_string());
        let k = self.vias.iter().position(|v| *v == key).unwrap_or_else(|| {
            self.vias.push(key);
            self.vias.len() - 1
        });
        self.edit(name.hi, format!("{}{k}", newbf_ir::VIA_MARK));
    }

    pub fn finish(mut self) -> (Vec<Refusal>, Vec<super::Edit>) {
        self.leave_same();
        for (edits, group) in &self.twin_edits {
            if self.open_twins.contains(group) {
                for e in &mut self.edits[edits.clone()] {
                    e.text = newbf_ir::user_name(&e.text).into_owned();
                }
            }
        }
        (self.out, self.edits)
    }

    /// A name of methods told apart by name that is written where this pass did
    /// not find which is meant: they all keep the one name.
    fn leave_same(&mut self) {
        let ix = self.ix;
        if ix.same_names.is_empty() {
            return;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        for (f, file) in ix.files.iter().enumerate().filter(|(_, f)| f.user) {
            let mut at = 0;
            for line in file.src.split_inclusive('\n') {
                let code = line.find("//").map_or(line, |i| &line[..i]);
                let mut rest = 0;
                while let Some(i) = code[rest..].find(word) {
                    let lo = rest + i;
                    let n = code[lo..].find(|c| !word(c)).unwrap_or(code.len() - lo);
                    rest = lo + n;
                    let next = code[rest..].trim_start().chars().next().unwrap_or(' ');
                    // (The name of a type too: only a call can be meant.)
                    let quoted = !line.contains("$\"") && code[..lo].matches('"').count() % 2 == 1;
                    let means = !quoted && if ix.is_named(&code[lo..rest]) { next == '(' } else { !(word(next) || ".*[?".contains(next)) };
                    if means
                        && let Some(name) = ix.same_names.get(&code[lo..rest])
                        && !self.same_read.contains(&(f, (at + lo) as u32))
                    {
                        self.open_twins.insert((usize::MAX, *name));
                    }
                }
                at += line.len();
            }
        }
    }

    /// The first file that is read is `file`.
    pub fn read_from(&mut self, file: usize) {
        self.first = file;
    }

    /// Put `text` behind what ends at the byte `at`.
    fn edit(&mut self, at: u32, text: String) {
        if self.quiet == 0 {
            let (file, order) = (self.place.file - self.first, self.edits.len() as i64);
            // (The type of one `.Of(1)`, asked for by two that know it.)
            if text.starts_with(char::is_alphabetic)
                && self.edits.iter().rev().take(32).any(|e| e.at == at && e.file == file && e.over == 0 && e.text == text)
            {
                return;
            }
            self.edits.push(super::Edit { file, at, order, over: 0, text });
        }
    }

    pub(super) fn edit_at(&mut self, at: u32, text: String) {
        self.edit(at, text);
    }

    /// Put `text` in the place of `e`.
    pub fn put(&mut self, e: Span, text: String) {
        let file = self.place.file - self.first;
        if self.quiet == 0 && !self.edits.iter().any(|x| x.file == file && x.at == e.lo && x.over > 0) {
            // (Inside what is put around it later, for what was put in it before.)
            let order = (1 << 40) - self.edits.len() as i64;
            self.edits.push(super::Edit { file, at: e.lo, order, over: e.hi - e.lo, text });
        }
    }

    /// Put `e` between `open` and `close`.
    fn wrap(&mut self, e: Span, open: String, close: &str) {
        if self.quiet == 0 {
            let (file, n) = (self.place.file - self.first, self.edits.len() as i64);
            self.edits.push(super::Edit { file, at: e.lo, order: (1 << 40) - n, over: 0, text: open });
            self.edits.push(super::Edit { file, at: e.hi, order: n, over: 0, text: close.into() });
        }
    }

    /// Tell lowering the type of `e`, which is about to be indexed, read
    /// member by member or walked, where it would not find it alone: of an
    /// element, of what a call gives, of a name whose type is not written.
    /// `State.Next()` in a class whose property `State` is of the enum `State`:
    /// the property is meant where `member` is not static. (Lowering takes the
    /// name of an enum for the enum.)
    fn own_not_type(&mut self, e: &'a Expr, t: &Ty, member: &str) {
        let Expr::Ident(s) = e else { return };
        let n = self.text(*s);
        let Ty::Named(id, _) = t else { return };
        if self.ix.decls[*id].name != n || !self.ix.decls[*id].is(TypeKind::Enum) || self.find_local(n).is_some() {
            return;
        }
        let of_value = |m: &Mem<'a>| match m.m {
            Member::Method { modifiers, .. } | Member::Property { modifiers, .. } => !has(modifiers, Modifier::Static),
            _ => false,
        };
        let (m, _) = self.ix.members(t, member);
        if !m.first().is_some_and(of_value) && !(m.is_empty() && matches!(member, "Underlying" | "HasFlag" | "ToString" | "GetHashCode")) {
            return;
        }
        let Some((own, _)) = self.bare_members(n) else { return };
        match own.first().map(|m| (m.m, m.owner)) {
            Some((Member::Field { modifiers, .. } | Member::Property { modifiers, .. }, owner)) => {
                if !has(modifiers, Modifier::Static) {
                    self.edit(s.lo, "this.".into());
                } else if self.ix.decls[owner].gps.is_empty()
                    && let Some(t) = self.written(&Ty::Named(owner, Rc::new([])))
                {
                    self.edit(s.lo, format!("{t}."));
                }
            }
            _ => {}
        }
    }

    fn note(&mut self, e: &'a Expr, t: &Ty) {
        // (`a?.b` is asked with what follows it: `stays_null`.)
        if asks_null(e) {
            return;
        }
        if self.quiet > 0 || !matches!(t, Ty::Array(..) | Ty::Ptr(_) | Ty::Named(..) | Ty::Sized(_, Some(_))) {
            return;
        }
        let (mut root, mut through) = (e, false);
        loop {
            match root {
                Expr::Paren { inner, .. } => root = inner,
                Expr::Member { base, conditional: false, .. } => (root, through) = (base, true),
                _ => break,
            }
        }
        // (`typeof(X).GetCustomAttribute<…>()` is folded as it is written.)
        if matches!(t, Ty::Named(i, _) if self.ix.decls[*i].name == "Type") {
            return;
        }
        // A lambda's parameter that is an enum or a character is a number there.
        if let (Expr::Ident(s), Ty::Named(i, _)) = (e, t)
            && self.method.nested
            && self.ix.decls[*i].is(TypeKind::Enum)
            && !self.ix.has_payload(*i)
            && self.find_local(self.text(*s)).is_some_and(|l| l.lambda)
            && let Some(t) = self.written(t)
        {
            self.wrap(e.span(), format!("(({t})("), "))");
            return;
        }
        let alone = match root {
            Expr::This(_) | Expr::Base(_) | Expr::Cast { .. } | Expr::Str(_) | Expr::DotIdent { .. } => true,
            // (A struct's address, or a member of what is made, is told.)
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, .. } => !through && !matches!(t, Ty::Ptr(_) | Ty::Array(..)),
            Expr::Prefix { .. } => true,
            Expr::Ident(s) => {
                // (The type of a `var x = new T()` is found there.)
                self.find_local(self.text(*s)).is_none_or(|l| l.declared || l.kind == LocalKind::Param)
            }
            _ => false,
        };
        let alone = alone && !self.note_all;
        // A member's array or pointer may be a type argument or an element of a
        // tuple: `list.Back`, `pair.0`.
        let alone = alone
            && !(matches!(t, Ty::Array(..) | Ty::Ptr(_)) && self.is_property(e))
            && !self.of_argument(e, t)
            && (matches!(e, Expr::Ident(_)) || !matches!(t, Ty::Sized(..)));
        if !alone && let Some(w) = self.written(t) {
            // (An enum is a number in lowering, which a cast names again.)
            if matches!((e, t), (Expr::Call { .. }, Ty::Named(i, _)) if self.ix.decls[*i].is(TypeKind::Enum) && !self.ix.has_payload(*i)) {
                self.wrap(e.span(), format!("(({w})("), "))");
                return;
            }
            // (N44: `(b ? "x" : "y").Length`, `("a" + "b").Length`: texts to
            // lowering, until a cast says that they are objects.)
            let mut core = e;
            while let Expr::Paren { inner, .. } = core {
                core = inner;
            }
            if matches!(core, Expr::Ternary { .. } | Expr::Binary { .. }) && matches!(t, Ty::Named(i, _) if self.ix.decls[*i].name == "String") {
                self.wrap(e.span(), format!("(({w})("), "))");
                return;
            }
            self.wrap(e.span(), format!("{}{w}*/", super::NOTE), ")");
        }
    }

    fn of_argument(&mut self, e: &'a Expr, t: &Ty) -> bool {
        let Expr::Member { base, .. } = e else { return false };
        matches!(t, Ty::Array(..) | Ty::Ptr(_))
            && match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                Ty::Tuple(_) => true,
                Ty::Named(_, args) => !args.is_empty(),
                _ => false,
            }
    }

    /// A pointer about to be printed shows its type and its address.
    fn show_ptr(&mut self, e: &'a Expr, to: &Ty) {
        let of = if *to == Ty::Void { "null".into() } else { format!("\"{}*\"", self.ix.show(to)) };
        self.wrap(e.span(), "__NewBFPointer((void*)(".into(), &format!("), {of})"));
    }

    /// Arithmetic on a small whole number and a constant is done in the small
    /// type, where nothing else is wanted (`let b = a * 2` of an `int8`).
    fn narrow(&mut self, e: &'a Expr, t: &Ty) {
        fn core<'e>(e: &'e Expr) -> &'e Expr {
            match e {
                Expr::Paren { inner, .. } => core(inner),
                e => e,
            }
        }
        if let Ty::Prim(p) = t
            && p.is_int()
            && !p.is_char()
            && let Expr::Binary { op, .. } = core(e)
            // (N43: an `int64` is what `u - 1` of a `uint32 u` gives.)
            && (p.size() < 8 || *p == Prim::I64 && *op == BinOp::Sub)
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
        {
            self.wrap(e.span(), format!("(({})(", p.name()), "))");
        }
    }

    /// Say which enum, or which kind of character, `e` is, where it is about
    /// to be printed or boxed: lowering knows the number only.
    fn name_it(&mut self, e: &'a Expr, t: &Ty) {
        self.narrow(e, t);
        // An array is no object here: its type's name, or `null`.
        if matches!(t, Ty::Array(..)) {
            let close = format!(") == null ? \"null\" : \"{}\")", self.ix.show(t));
            self.wrap(e.span(), "((".into(), &close);
            return;
        }
        fn loses(c: &Checker<'_, '_>, t: &Ty) -> bool {
            match t {
                Ty::Named(i, _) => c.ix.decls[*i].is(TypeKind::Enum) && !c.ix.has_payload(*i),
                Ty::Prim(p) => p.is_char(),
                // N42: what `T` stands for may be one of these.
                Ty::Param(_) => true,
                Ty::Nullable(t) => loses(c, t),
                Ty::Tuple(e) => e.iter().any(|(_, t)| loses(c, t)),
                _ => false,
            }
        }
        let erased = loses(self, t);
        let known = match e {
            // (`'é'` is a number to lowering, and prints as one.)
            Expr::Char(s) => matches!(t, Ty::Prim(Prim::C8)) || !self.text(*s).starts_with('\''),
            Expr::Cast { .. } | Expr::Named { .. } => true,
            Expr::Ident(s) => {
                self.find_local(self.text(*s)).is_some_and(|l| l.declared && (l.kind == LocalKind::Param || !matches!(t, Ty::Param(_))))
            }
            _ => false,
        };
        if erased
            && !known
            && let Some(w) = self.written(t)
        {
            // (Of a `T?` and a tuple lowering is told the type alone.)
            let told = matches!(t, Ty::Nullable(_) | Ty::Tuple(_));
            self.wrap(e.span(), if told { format!("{}{w}*/", super::NOTE) } else { format!("({w})(") }, ")");
        }
    }

    /// `x.GetType()` of an `x` that has no type with it, a `t`: it is that of
    /// its declaration.
    fn type_of(&mut self, x: &'a Expr, name: Span, call: Span, t: &Ty) -> Val {
        if let Some(w) = self.written(t)
            && self.quiet == 0
        {
            if matches!(t, Ty::Param(_)) {
                // (Of an object, its own; else what `T` is.)
                self.put(Span { lo: name.lo, ..call }, format!("__GetType(typeof({w}))"));
            } else if only_reads(x) {
                self.put(call, format!("typeof({w})"));
            } else if matches!(t, Ty::Prim(_) | Ty::Named(..)) {
                self.wrap(x.span(), format!("((Object)({w})("), "))");
            }
        }
        Val::of(self.ix.corlib_ty("Type"))
    }

    /// `t` as the code here can write it.
    pub fn written(&self, t: &Ty) -> Option<String> {
        let list = |a: &[Ty]| a.iter().map(|t| self.written(t)).collect::<Option<Vec<_>>>().map(|v| v.join(", "));
        Some(match t {
            Ty::Prim(p) => p.name().into(),
            Ty::Const(n) => format!("const {n}"),
            Ty::Param(n) if self.place.gps.iter().any(|g| **g == **n) => n.to_string(),
            Ty::Param(n) if self.ix.chain(self.place.decl).any(|i| self.ix.decls[i].gps.iter().any(|g| **g == **n)) => n.to_string(),
            Ty::Named(id, args) => {
                let mut path: Vec<&str> = self.ix.chain(Some(*id)).map(|i| self.ix.decls[i].name).collect();
                path.reverse();
                path.retain(|p| !p.starts_with('{'));
                // The shortest name that means it here.
                let k = (0..path.len()).rev().find(|&k| {
                    self.ix.generic_here(&path[k..], args.to_vec(), &self.place).as_ref() == Some(t)
                });
                let name = match k {
                    Some(k) => path[k..].join("."),
                    // N43: one of a namespace that no `using` names, which
                    // lowering finds by its name where it is the only one.
                    None => {
                        let top = self.ix.chain(Some(*id)).filter(|&i| !self.ix.decls[i].name.starts_with('{')).last()?;
                        let ns = &self.ix.decls[top].ns;
                        // (The program's own `Pool`, which lowering gives a
                        // name apart from the corlib's, here too.)
                        if ns.is_empty() && self.ix.files[self.ix.decls[top].file].user {
                            return Some(match list(args)? {
                                a if a.is_empty() => path.join("."),
                                a => format!("{}<{a}>", path.join(".")),
                            });
                        }
                        if ns.is_empty() {
                            return None;
                        }
                        let one = self.ix.by_name.get(path[0]).is_some_and(|l| l.len() == 1);
                        if one { path.join(".") } else { format!("{ns}.{}", path.join(".")) }
                    }
                };
                if args.is_empty() { name } else { format!("{name}<{}>", list(args)?) }
            }
            Ty::Ptr(t) => format!("{}*", self.written(t)?),
            Ty::Array(t, 1) => format!("{}[]", self.written(t)?),
            Ty::Array(t, n) => format!("{}[{}]", self.written(t)?, ",".repeat(*n as usize - 1)),
            Ty::Nullable(t) => format!("{}?", self.written(t)?),
            Ty::Sized(..) => {
                let (mut of, mut dims) = (t, String::new());
                while let Ty::Sized(t, n) = of {
                    dims += &format!("[{}]", (*n)?);
                    of = t;
                }
                format!("{}{dims}", self.written(of)?)
            }
            Ty::Fn { dlg, ret, params, .. } => {
                let ret = if **ret == Ty::Void { "void".into() } else { self.written(ret)? };
                format!("{} {ret}({})", if *dlg { "delegate" } else { "function" }, list(params)?)
            }
            Ty::Tuple(e) if e.len() > 1 => {
                let parts = e.iter().map(|(n, t)| {
                    let t = self.written(t)?;
                    Some(n.as_ref().map_or(t.clone(), |n| format!("{t} {n}")))
                });
                format!("({})", parts.collect::<Option<Vec<_>>>()?.join(", "))
            }
            _ => return None,
        })
    }

    pub fn refuse(&mut self, at: Span, message: String) {
        self.say(at, message, false);
    }

    /// `x.name`, which no type or extension known here has.
    fn no_such(&mut self, at: Span, t: &Ty, what: &str) {
        if matches!(t, Ty::Named(..)) && self.known_bases(t) && self.method.ret.as_ref() != Some(&Ty::Unknown) {
            let hint = self.ix.like_member(t, self.text(at)).map_or(String::new(), |h| format!(": is it `{h}`?"));
            let message = format!("`{}` has no {what} `{}`{hint}", self.ix.show(t), self.text(at));
            self.say(at, message, true);
        }
    }

    fn say(&mut self, at: Span, message: String, unsure: bool) {
        if self.quiet > 0 {
            return;
        }
        let line = crate::lower::line_of(self.src, at);
        if self.seen.insert((self.place.file, line, message.clone())) {
            let file = self.ix.files[self.place.file].name.to_string();
            self.out.push(Refusal { file, line, message, unsure, after: Vec::new(), near: crate::places::near(self.src, at.lo) });
            self.fault = Some(self.out.len() - 1);
        }
    }

    pub fn quietly<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.quiet += 1;
        let r = f(self);
        self.quiet -= 1;
        r
    }

    pub fn text(&self, s: Span) -> &'a str {
        s.text(self.src)
    }

    /// The text before `s`, without the blanks at its end.
    fn before(&self, s: Span) -> &'a str {
        self.src.get(..s.lo as usize).unwrap_or("").trim_end()
    }

    /// Whether `at` is in `append T x = …`.
    fn appends(&self, at: Span) -> bool {
        let b = &self.src[..at.lo as usize];
        b[b.rfind([';', '{', '}']).map_or(0, |i| i + 1)..].split_whitespace().any(|w| w == "append")
    }

    pub fn after_word(&self, s: Span, word: &str) -> bool {
        let mut b = self.before(s);
        // `let ref x`, `var mut x`
        if matches!(word, "let" | "var") {
            for w in [" ref", " mut"] {
                b = b.strip_suffix(w).map_or(b, str::trim_end);
            }
        }
        b
            .strip_suffix(word)
            .is_some_and(|b| !b.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
    }

    /// `x.[Friend]mField`, `[Friend]Method()`.
    pub fn is_friend(&self, name: Span) -> bool {
        if self.friend > 0 {
            return true;
        }
        let b = self.before(name);
        b.ends_with(']') && b.rfind('[').is_some_and(|i| b[i..].contains("Friend"))
    }

    // ── declarations ────────────────────────────────────────────────

    pub fn file(&mut self, file: usize, items: &'a [Item]) {
        self.src = self.ix.src(file);
        self.ix.from.set(self.ix.files[file].project);
        self.items(items, file, "");
    }

    fn items(&mut self, items: &'a [Item], file: usize, ns: &str) {
        let mut ns: String = ns.to_string();
        let join = |ns: &str, p: &str| {
            let p: String = p.chars().filter(|c| !c.is_whitespace()).collect();
            if ns.is_empty() { p } else { format!("{ns}.{p}") }
        };
        for it in items {
            match it {
                Item::Namespace { path, body, .. } => {
                    let full = join(&ns, self.text(path.span()));
                    match body {
                        Some(b) => self.items(b, file, &full),
                        None => ns = full,
                    }
                }
                Item::Type(td) => self.type_decl(td, file),
                _ => {}
            }
        }
    }

    /// The declaration `td` is, or extends.
    fn decl_of(&self, td: &'a TypeDecl, file: usize) -> Option<(usize, Part<'a>)> {
        self.ix.decls.iter().enumerate().find_map(|(i, d)| {
            d.parts.iter().find(|p| p.file == file && std::ptr::eq(p.td, td)).map(|p| (i, *p))
        })
    }

    fn type_decl(&mut self, td: &'a TypeDecl, file: usize) {
        let found = self.decl_of(td, file);
        if let Some((id, part)) = found {
            let was = std::mem::replace(&mut self.place, self.ix.place_in(id, part));
            if !self.one_place() {
                self.type_rules(id, part);
                self.mark_no_ctor(id, part);
            }
            for m in &td.members {
                if self.passed_over(m.span()) {
                    continue;
                }
                self.member(m, id);
                if let Member::Constructor { modifiers, span, .. } = m
                    && self.ix.decls[id].is(TypeKind::Enum)
                    && !has(modifiers, Modifier::Static)
                    && !crate::lower::is_init_block(*span, self.src)
                {
                    self.enum_ctor(m, td.span.hi - 1);
                }
            }
            self.place = was;
        }
        for m in &td.members {
            if let Member::Nested(n) = m {
                self.type_decl(n, file);
            }
            if let Member::Field { ty: Type::Anonymous(n), .. } | Member::Property { ty: Type::Anonymous(n), .. } = m {
                self.type_decl(n, file);
            }
        }
    }

    fn member(&mut self, m: &'a Member, id: usize) {
        self.locals.clear();
        self.asked.clear();
        self.outs.clear();
        self.fault = None;
        self.of = Some(m);
        self.mark_declared(m, id);
        self.mark_base_ctor(m, id);
        let mods = modifiers(m);
        let is_static = has(mods, Modifier::Static);
        let is_mut = has(mods, Modifier::Mut);
        let gps = self.place.gps.len();
        let copied = matches!(m, Member::Method { span, .. } if self.src[..span.lo as usize].trim_end().strip_suffix("*/")
            .and_then(|b| b.rsplit_once(crate::iface_ext::COPIED))
            .is_some_and(|(_, f)| !f.contains("*/")));
        self.method = Method { is_static, is_mut, copied, ..Method::default() };
        if let Member::Field { span, .. } | Member::Constructor { span, .. } | Member::Property { span, .. } = m
            && self.apart(m, id)
        {
            self.edit(span.lo, format!("public static class {}{} {{ ", APART, span.lo));
            // (`{ get; } = 4;`)
            let rest = &self.src[span.hi as usize..];
            let more = if matches!(m, Member::Property { .. }) && rest.trim_start().starts_with('=') { rest.find(';').map_or(0, |i| i + 1) } else { 0 };
            self.edit(span.hi + more as u32, " }".into());
        }
        match m {
            Member::Field { ty, init, dtor, .. } => {
                self.known_type(ty);
                let want = self.ix.ty(ty, &self.place);
                self.method.is_ctor = true;
                if let Some(e) = init {
                    // (Lowering takes a lambda's type from the field where it
                    // stands alone, and not in a generic type inside another.)
                    let d = &self.ix.decls[id];
                    if matches!(e, Expr::Paren { .. }) || is_static && d.outer.is_some() && !d.gps.is_empty() {
                        self.note_lambda(e, &want);
                    }
                    let v = self.want(e, &want);
                    self.boxed_away(&v, &want, e);
                }
                self.field_dtor(dtor, &want, is_static);
            }
            Member::Method { return_ty, name, generic_params, params, body, attributes, constraints, .. } => {
                self.place.gps.extend(generic_params.iter().map(|g| g.name.text(self.src)));
                for w in constraints {
                    w.constraints.iter().for_each(|k| self.asked_type(k, true));
                }
                self.known_type(return_ty);
                self.params(params, true);
                let mut ret = self.ix.ty(return_ty, &self.place);
                // `ref T F()`: what it returns is checked as a `T` is.
                if has(mods, Modifier::Ref) {
                    ret = Ty::Unknown;
                }
                // An operator of an enum of numbers is called by a name.
                let named = self.ix.is_typed_prim(id) && super::ops::enum_operator_symbol(self.text(*name)).is_some();
                if named {
                    self.put(*name, format!(" {}", super::ops::enum_operator_name(*name)));
                }
                // And so is one that makes it of something else.
                let made = !named && super::ops::makes_enum(m, self.src) && self.ix.own_enum(&Ty::Named(id, Rc::new([]))) && ret == Ty::Named(id, Rc::new([]));
                if made {
                    let of = if name.lo <= return_ty.span().lo && return_ty.span().hi <= name.hi { self.text(return_ty.span()) } else { "" };
                    self.put(*name, format!("{of} {}", super::ops::enum_operator_name(*name)));
                }
                let named = named || made;
                let same = !named && self.ix.same_names.contains(self.text(*name));
                if same {
                    self.same_read.insert((self.place.file, name.lo));
                }
                if !named
                    && (same || !generic_params.is_empty())
                    && let Some((k, of)) = self.ix.mem_of(m, id).and_then(|x| self.twin(&x))
                {
                    self.twin_edits.push((self.edits.len()..self.edits.len() + 1, (of, self.text(*name))));
                    self.edit(name.hi, format!("{}{k}", newbf_ir::TWIN_MARK));
                }
                let ret_known = !matches!(return_ty, Type::Var(_) | Type::Computed { .. } | Type::Error(_));
                self.method.ret = Some(ret);
                let comptime = super::ty::attr_named(attributes, self.src, "Comptime");
                self.body(body, ret_known && !comptime);
            }
            Member::Constructor { generic_params, params, chain, body, .. } => {
                self.place.gps.extend(generic_params.iter().map(|g| g.name.text(self.src)));
                self.method.is_ctor = true;
                self.method.is_mut = true;
                self.method.ret = Some(Ty::Void);
                if let Some(last) = params.last()
                    && let Some(mark) = self.ix.mem_of(m, id).and_then(|x| self.ctor_twin(&x))
                {
                    let end = last.default.as_ref().map_or(last.name.map_or(last.ty.span().hi, |n| n.hi), |d| d.span().hi);
                    self.before_paren(end, format!(", char32{mark} __nbtwin"));
                }
                self.params(params, true);
                if let Some(c) = chain {
                    self.ctor_chain(c, id);
                } else if !is_static && self.ix.decls[id].is(TypeKind::Class) && !self.ix.files[self.ix.decls[id].file].user {
                    // N43: what the corlib's `String` or `List` is before its
                    // constructor, the one without arguments makes.
                    let at = match body {
                        MethodBody::Block(s) => Some(s.span().lo as usize),
                        MethodBody::Expr(e) => self.src[..e.span().lo as usize].rfind("=>"),
                        MethodBody::None => None,
                    };
                    if let Some(at) = at {
                        self.edit(at as u32, " : this() ".into());
                    }
                }
                if !is_static && chain.as_ref().is_none_or(|c| self.text(c.span()).trim_start().starts_with("base")) {
                    self.fields = (self.to_fill(id), params.iter().filter_map(|p| p.name).map(|n| self.text(n)).collect());
                }
                self.body(body, false);
                self.fields = Default::default();
            }
            Member::Destructor { body, .. } => {
                self.method.is_mut = true;
                self.method.ret = Some(Ty::Void);
                self.body(body, false);
            }
            Member::Property { ty, accessors, index_params, dtor, .. } => {
                self.known_type(ty);
                let mut want = self.ix.ty(ty, &self.place);
                if has(mods, Modifier::Ref) {
                    want = Ty::Unknown;
                }
                for a in accessors {
                    self.locals.clear();
                    self.params(index_params, true);
                    self.method.is_mut = is_mut || has(&a.modifiers, Modifier::Mut);
                    let get = a.kind == AccessorKind::Get;
                    self.method.ret = Some(if get { want.clone() } else { Ty::Void });
                    if !get {
                        self.bind("value", Val::of(want.clone()), LocalKind::Var);
                    }
                    self.body(&a.body, get);
                }
                self.field_dtor(dtor, &want, is_static);
            }
            Member::Mixin { generic_params, params, body, .. } => {
                self.place.gps.extend(generic_params.iter().map(|g| g.name.text(self.src)));
                // What it is given, and what `return` gives, is the caller's.
                self.params(params, false);
                self.method.is_mut = true;
                self.method.nested = true;
                self.body(body, false);
            }
            Member::EnumCase { payload, value, name, .. } => {
                for p in payload {
                    self.known_type(&p.ty);
                }
                // Lowering works out a number, and the cases before: of
                // anything else it is given the number.
                if let Some(e) = value.as_ref().filter(|e| !self.plain_case(e)) {
                    match self.ix.case_number(self.place.decl, self.text(*name), 0) {
                        Some(n) => self.put(e.span(), n.to_string()),
                        None => self.refuse(e.span(), format!("NewBF cannot work out the number of the case `{}`", self.text(*name))),
                    }
                }
            }
            Member::TypeAlias { .. } | Member::Nested(_) | Member::Error(_) => {}
        }
        self.place.gps.truncate(gps);
        self.method = Method::default();
        self.locals.clear();
    }

    /// A case's number in literals, the cases before it and operators.
    fn plain_case(&self, e: &Expr) -> bool {
        match e {
            Expr::Int(_) | Expr::Char(_) => true,
            Expr::Paren { inner: e, .. } | Expr::Cast { operand: e, .. } | Expr::Unary { operand: e, .. } => self.plain_case(e),
            Expr::Binary { lhs, rhs, .. } => self.plain_case(lhs) && self.plain_case(rhs),
            Expr::Member { base, name, .. } => self.text(*name) == "Underlying" && self.plain_case(base),
            Expr::Ident(s) => {
                let n = self.text(*s);
                n == "_" || self.place.decl.is_some_and(|d| self.ix.is_case(d, n))
            }
            _ => false,
        }
    }

    /// N43: the fields that a constructor of the struct `id` has to give a
    /// value (upstream's rule; those of an extension are cleared for it).
    fn to_fill(&self, id: usize) -> Vec<(&'a str, Ty)> {
        let d = &self.ix.decls[id];
        let Some(td) = d.td() else { return Vec::new() };
        let Some(root) = d.parts.first() else { return Vec::new() };
        // (Nor is that of `struct S : this(int a)` one.)
        if root.file != self.place.file || self.of.is_none_or(|of| { let t = self.text(of.span()); !t.contains('{') && !t.contains("=>") }) {
            return Vec::new();
        }
        let blocks = td.members.iter().any(|m| matches!(m, Member::Constructor { span, .. } if crate::lower::is_init_block(*span, self.src)));
        if !d.is(TypeKind::Struct) || blocks || self.of.is_none_or(|of| !td.members.iter().any(|m| std::ptr::eq(m, of))) {
            return Vec::new();
        }
        if td.attributes.iter().any(|a| self.text(a.span).contains("Union")) {
            return Vec::new();
        }
        let holds = |ty: &'a Type| match self.ix.ty(ty, &self.place) {
            Ty::Void | Ty::Unknown | Ty::Sized(..) => false,
            Ty::Named(i, _) => {
                let d = &self.ix.decls[i];
                !d.is(TypeKind::Struct) || d.parts.iter().any(|p| !p.td.bases.is_empty() || p.td.members.iter().any(|m| matches!(m, Member::Field { modifiers, .. } if !has(modifiers, Modifier::Static))))
            }
            _ => true,
        };
        td.members
            .iter()
            .filter_map(|m| match m {
                Member::Field { modifiers, attributes, name, ty, init: None, .. }
                    if !has(modifiers, Modifier::Static) && !has(modifiers, Modifier::Const) && attributes.is_empty() && holds(ty) =>
                {
                    Some((self.text(*name), self.ix.ty(ty, &self.place)))
                }
                Member::Property { modifiers, name, ty, accessors, explicit_iface: None, init: None, index_params, .. }
                    if !has(modifiers, Modifier::Static)
                        && !has(modifiers, Modifier::Extern)
                        && index_params.is_empty()
                        && !accessors.is_empty()
                        && accessors.iter().all(|a| matches!(a.body, MethodBody::None))
                        && holds(ty) =>
                {
                    Some((self.text(*name), self.ix.ty(ty, &self.place)))
                }
                _ => None,
            })
            .filter(|(n, _)| n.starts_with(|c: char| c.is_alphabetic() || c == '_'))
            .collect()
    }

    /// Whether `n` is a method, or a property with a body, of the type here.
    pub fn own_method(&self, n: &str) -> bool {
        let this = self.this().ty;
        !self.ix.methods(&this, n).is_empty() || self.ix.members(&this, n).0.iter().any(|m| matches!(m.m, Member::Property { .. }))
    }

    /// Whether a `t` refers to what it holds: an object, a pointer, an array.
    pub fn refers(&self, t: &Ty) -> bool {
        matches!(t, Ty::Ptr(_) | Ty::Array(..)) || self.is_class(t)
    }

    fn params(&mut self, params: &'a [Param], fixed: bool) {
        for p in params {
            self.known_type(&p.ty);
            let Some(n) = p.name else { continue };
            // N41: a `mut` one is the caller's variable.
            if let Some((ParamModifier::Mut, at)) = p.modifier {
                self.put(at, "ref".into());
            }
            let ty = self.param_ty(p);
            if fixed && matches!(p.modifier, Some((ParamModifier::Out, _))) {
                self.outs.push((self.text(n), ty.clone()));
            }
            let by_ref = matches!(
                p.modifier,
                Some((ParamModifier::Ref | ParamModifier::Out | ParamModifier::Mut | ParamModifier::ThisRef, _))
            );
            let kind = if by_ref || !fixed || matches!(p.ty, Type::Var(_)) { LocalKind::Var } else { LocalKind::Param };
            self.bind(self.text(n), Val::of(ty.clone()), kind);
            self.locals.last_mut().expect("just bound").declared = true;
            self.bound_is(What::Param);
            if let Some(d) = &p.default
                && !by_ref
            {
                self.want(d, &ty);
            }
        }
    }

    fn param_ty(&self, p: &'a Param) -> Ty {
        self.ix.ty(&p.ty, &self.place)
    }

    /// N42: a local of a name that another one has is a warning, as upstream
    /// has it (its 4200): the name means the new one from there on.
    fn named_before(&mut self, name: &'a str, at: Span) {
        if self.quiet > 0 || name.starts_with("__newbf") || name == "_" {
            return;
        }
        let Some(l) = self.locals.iter().skip(self.method.base).rev().find(|l| l.name == name) else { return };
        let message = if l.kind == LocalKind::Param {
            format!("the name `{name}` is a parameter's already: `var {name};` makes a copy of it that can be changed")
        } else {
            format!("the name `{name}` is a variable's already; here it means the new one")
        };
        self.warn_at(at.lo, &message);
    }

    fn warn_at(&mut self, at: u32, message: &str) {
        if self.quiet > 0 {
            return;
        }
        let f = &self.ix.files[self.place.file];
        let at = Span::new(newbf_lexer::FileId(0), at, at);
        let text = format!("{}:{}: warning: {message}", f.name, crate::lower::line_of(f.src, at));
        crate::places::note(&text, crate::places::near(f.src, at.lo));
        self.warnings.push(text);
    }

    pub fn bind(&mut self, name: &'a str, val: Val, kind: LocalKind) {
        if self.locals.iter().any(|l| l.name == name) {
            self.hidden.insert(name);
        }
        self.binds += 1;
        self.locals.push(Local { nth: self.binds, name, val, kind, declared: false, made: false, lambda: false, counts: (0, usize::MAX), func: None, generic: None, fault: self.fault, at: 0, mixin: None, stmt: None });
        self.saw_bind(name);
    }

    /// N43: `T mF ~ delete _;`, where `_` is the field.
    fn field_dtor(&mut self, dtor: &'a Option<Box<Stmt>>, of: &Ty, is_static: bool) {
        let Some(s) = dtor else { return };
        self.locals.clear();
        self.method = Method { is_static, is_mut: true, ret: Some(Ty::Void), ..Method::default() };
        self.bind("_", Val::of(of.clone()), LocalKind::Var);
        self.stmt(s);
        self.flow(s, false);
    }

    fn body(&mut self, b: &'a MethodBody, must_return: bool) {
        match b {
            MethodBody::Block(s) => {
                self.stmt(s);
                self.flow(s, must_return);
            }
            MethodBody::Expr(e) => {
                self.whole_body = Some(e.span().lo);
                let ret = self.method.ret.clone().unwrap_or(Ty::Unknown);
                if ret == Ty::Void { self.expr(e, &Ty::Unknown) } else { self.gives(e, &ret) };
            }
            MethodBody::None => {}
        }
    }

    // ── statements ──────────────────────────────────────────────────

    /// Whether `s` is refused, in an `[IgnoreErrors]` block: it is taken out.
    fn is_mistaken(&mut self, s: &'a Stmt) -> bool {
        let (out, edits) = (self.out.len(), self.edits.len());
        let seen = self.seen.clone();
        self.stmt(s);
        let bad = self.out[out..].iter().any(|r| !r.unsure);
        self.out.truncate(out);
        self.fault = None;
        self.locals.iter_mut().for_each(|l| l.fault = l.fault.filter(|&f| f < out));
        self.edits.truncate(edits);
        self.twin_edits.retain(|t| t.0.end <= edits);
        self.seen = seen;
        if bad {
            self.put(s.span(), ";".into());
        }
        bad
    }

    pub fn stmt(&mut self, s: &'a Stmt) {
        self.fault = None;
        if self.quiet == 0 {
            self.asked.clear();
        }
        match s {
            Stmt::Block { span, stmts } => {
                let n = self.locals.len();
                let b = self.before(*span);
                let ignored = b.ends_with(']') && b.rfind('[').is_some_and(|i| b[i..].contains("IgnoreErrors"));
                for s in stmts {
                    // N45: a statement with a mistake does nothing there.
                    if ignored && self.quiet == 0 && matches!(s, Stmt::Expr { .. }) && self.is_mistaken(s) {
                        continue;
                    }
                    self.quiet += ignored as u32;
                    self.stmt(s);
                    self.quiet -= ignored as u32;
                }
                self.locals.truncate(n);
            }
            Stmt::Expr { expr, span } => {
                // N47: `a?.b.mEvent.Dispose();` is `{ if (let q = a) q.b.mEvent.Dispose(); }`
                if let Expr::Call { callee, args, .. } = expr
                    && let Expr::Member { base, .. } = &**callee
                    && let Some(asks) = first_asked(base)
                    && self.quiet == 0
                    && let Ty::Event(of_event) = self.quietly(|c| c.expr(base, &Ty::Unknown)).ty
                {
                    let Expr::Member { base: of, name, .. } = asks else { return };
                    self.quietly(|c| c.expr(expr, &Ty::Unknown));
                    for (k, a) in args.iter().enumerate() {
                        self.want(a, if k == 0 { &of_event } else { &Ty::Unknown });
                    }
                    self.put(Span { hi: span.lo, ..*span }, "{ if (let nb_asked = ".into());
                    self.put(Span { lo: of.span().hi, hi: name.lo, ..*span }, ") nb_asked.".into());
                    self.edit(self.with_semicolon(*span).hi, " }".into());
                    return;
                }
                let said = self.out.len();
                let v = self.expr(expr, &Ty::Unknown);
                // N44: only a block that is a value, or a mixin, ends with a
                // value and no `;`.
                if !self.text(*span).ends_with(';') && self.quiet == 0 && comes(&self.src[span.hi as usize..]) == Some('}') && !self.gives_mixin(*span) {
                    self.refuse(Span { lo: span.hi.max(1) - 1, ..*span }, "a `;` is missing after this statement".into());
                }
                // (`fallthrough;` is a name to the parser, as is what nothing has.)
                if self.out.len() == said && !(matches!(expr, Expr::Ident(_)) && v.ty.is_unknown()) {
                    self.does_nothing(expr);
                }
                // N41: a type may say what is done with a value nobody takes
                // (the error of a `Result` stops the program).
                if let (Expr::Call { .. }, Ty::Named(..)) = (expr, &v.ty)
                    && self.quiet == 0
                    && !self.ix.members(&v.ty, "ReturnValueDiscarded").0.is_empty()
                    && let Some(w) = self.written(&v.ty)
                {
                    self.wrap(expr.span(), format!("({}{w}*/", super::NOTE), ")).ReturnValueDiscarded()");
                }
            }
            Stmt::Local { span, is_let, ty, name, init } => self.local(*span, *is_let, ty.as_ref(), *name, init.as_ref()),
            Stmt::Locals { decls, .. } => {
                for d in decls {
                    self.stmt(d);
                }
            }
            Stmt::If { cond, then, els, .. } => {
                let n = self.locals.len();
                self.cond(cond);
                self.embedded(then);
                // What the condition's pattern names is for the first branch.
                if let Some(e) = els {
                    self.embedded(e);
                }
                // N42: but what `!d.TryGetValue(k, let v)` declares stays, up
                // to the first `&&` or `||`.
                let stay = crate::lower::staying_names(cond, self.src);
                let mut at = 0;
                self.locals.retain(|l| {
                    at += 1;
                    at <= n || stay.contains(l.name)
                });
            }
            Stmt::While { cond, body, .. } => {
                let n = self.locals.len();
                self.cond(cond);
                self.round(body);
                self.locals.truncate(n);
            }
            Stmt::DoWhile { body, cond, .. } => {
                self.round(body);
                // (`do { … }` alone has an empty name for its condition.)
                if !matches!(cond, Expr::Ident(s) if self.text(*s).is_empty()) {
                    self.cond(cond);
                }
            }
            Stmt::For { init, init_extra, cond, update, update_extra, body, .. } => {
                let n = self.locals.len();
                for s in init.iter().map(|b| &**b).chain(init_extra) {
                    self.stmt(s);
                }
                if let Some(c) = cond {
                    self.cond(c);
                }
                for u in update.iter().chain(update_extra) {
                    self.expr(u, &Ty::Unknown);
                }
                self.round(body);
                self.locals.truncate(n);
            }
            Stmt::ForEach { .. } => self.for_each(s),
            Stmt::Return { .. } => self.returns(s),
            Stmt::YieldReturn { .. } => self.yields_one(s),
            Stmt::Defer { body, .. } => self.scoped(body),
            Stmt::Switch { span, scrutinee, arms } => self.switch(*span, scrutinee, arms),
            Stmt::LocalFunction { .. } => self.local_function(s),
            Stmt::MixinDecl { name, generic_params, params, body, .. } => {
                self.bind(self.text(*name), Val::unknown(), LocalKind::Var);
                if generic_params.is_empty()
                    && let Some(l) = self.locals.last_mut()
                {
                    l.mixin = Some((params, body));
                }
                if self.ix.log.is_some() {
                    self.saw_inner_mixin(generic_params, params, body);
                }
            }
            Stmt::Break { label: Some(l), .. } | Stmt::Continue { label: Some(l), .. } => self.saw_label(*l),
            Stmt::Empty(_) | Stmt::YieldBreak { .. } | Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Error(_) => {}
        }
    }

    /// The span of a statement with the `;` that follows it.
    fn with_semicolon(&self, mut b: Span) -> Span {
        let rest = self.src.get(b.hi as usize..).unwrap_or("");
        if rest.trim_start().starts_with(';') {
            b.hi += (rest.len() - rest.trim_start().len()) as u32 + 1;
        }
        b
    }

    /// `for (T x in c)`
    #[inline(never)]
    fn for_each(&mut self, s: &'a Stmt) {
        let Stmt::ForEach { ty, name, iter, body, .. } = s else { return };
            let n = self.locals.len();
            // `for (var x in ref list)`: what the list holds, not the list.
            let (iter, by_ref) = match iter {
                Expr::Prefix { kw: PrefixKw::Ref, operand, .. } => (&**operand, true),
                e => (e, false),
            };
            let mut it = self.expr(iter, &Ty::Unknown);
            // (Lowering counts through a range that is written here.)
            let mut written = iter;
            while let Expr::Paren { inner, .. } = written {
                written = inner;
            }
            if matches!(written, Expr::Binary { op: BinOp::Range | BinOp::ClosedRange, .. }) {
                it = Val::unknown();
            }
            // `for (let x in int[?](1, 2))`: an array on the stack.
            if let Expr::Call { callee, .. } = iter
                && let Expr::Index { base, span, args } = &**callee
                && args.len() == 1
                && matches!(base.span(), b if self.find_local(self.text(b)).is_none())
                && self.type_expr(base).is_some_and(|t| !t.is_unknown())
            {
                it = Val::of(Ty::Array(Rc::new(self.elem_type(base)), 1));
                if let Some(t) = self.written(&it.ty) {
                    self.wrap(iter.span(), format!("{}{t}*/scope ", super::NOTE), ")");
                    self.put(Span { lo: base.span().hi, ..*span }, "[]".into());
                }
            } else {
                self.note(iter, &it.ty);
            }
            if self.ix.is_corlib(&it.ty, "String") || self.ix.is_corlib(&it.ty, "StringView") {
                self.wrap(iter.span(), "(".into(), ").RawChars");
                it = Val::of(Ty::Array(Rc::new(Ty::Prim(Prim::C8)), 1));
            }
            let kind = if self.after_word(*name, "let") { LocalKind::Let } else { LocalKind::Var };
            let want = match ty {
                Some(t) => {
                    self.known_type(t);
                    self.ix.ty(t, &self.place)
                }
                None => Ty::Unknown,
            };
            let elem = match &it.ty {
                Ty::Array(t, _) | Ty::Sized(t, _) => (**t).clone(),
                Ty::Prim(Prim::Int) => Ty::Prim(Prim::Int),
                Ty::Named(..) if ["List", "Span", "HashSet"].iter().any(|n| self.ix.is_corlib(&it.ty, n)) => match &it.ty {
                    Ty::Named(_, a) => a.first().cloned().unwrap_or(Ty::Unknown),
                    _ => Ty::Unknown,
                },
                // (`for (let (k, v) in ref d)`: the key and the value's place.)
                Ty::Named(_, a) if by_ref && a.len() == 2 && self.ix.is_corlib(&it.ty, "Dictionary") => {
                    Ty::Tuple([(Some("key".into()), a[0].clone()), (Some("valueRef".into()), Ty::Ptr(Rc::new(a[1].clone())))].into())
                }
                Ty::Named(..) if by_ref => Ty::Unknown,
                t @ Ty::Named(..) => self.gone_over(t),
                _ => Ty::Unknown,
            };
            // N47: `for (var f in mEvent)`
            let elem = match &it.ty {
                Ty::Event(d) if let Some(w) = self.written(d) => {
                    self.wrap(iter.span(), format!("EventItems<{w}>(&"), ")");
                    if ty.is_none()
                        && let Some(at) = self.before(*name).strip_suffix("let").or_else(|| self.before(*name).strip_suffix("var"))
                    {
                        self.put(Span { lo: at.len() as u32, hi: at.len() as u32 + 3, ..*name }, w);
                    }
                    (**d).clone()
                }
                _ => elem,
            };
            // (Lowering has no other way to know a character from a number.)
            let by_hand = matches!(it.ty, Ty::Named(..));
            if ty.is_none()
                && by_hand
                && (matches!(elem, Ty::Prim(Prim::C16 | Prim::C32)) || matches!(&elem, Ty::Named(id, _) if self.ix.decls[*id].is(TypeKind::Enum)))
                && let Some(t) = self.written(&elem)
                && let Some(at) = self.before(*name).strip_suffix("let").or_else(|| self.before(*name).strip_suffix("var"))
            {
                self.put(Span { lo: at.len() as u32, hi: at.len() as u32 + 3, ..*name }, t);
            }
            let text = self.text(*name);
            // (What is written around the body comes after what is in it.)
            let mut late: Option<(Span, String)> = None;
            if text.starts_with('(') {
                self.bind_tuple(*name, &elem, kind);
                // N46: `(a, (b, c))` is `(a, t)`, with a `let (b, c) = t;` in
                // the loop.
                let inner = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or("");
                if self.quiet == 0 && inner.contains('(') && matches!(elem, Ty::Tuple(_) | Ty::Unknown) {
                    let word = if matches!(kind, LocalKind::Let) { "let" } else { "var" };
                    let mut more = String::new();
                    for (lo, part) in tuple_parts(inner) {
                        let n = part.trim();
                        if n.starts_with('(') {
                            let at = name.lo + 1 + (lo + part.len() - part.trim_start().len()) as u32;
                            self.put(Span { lo: at, hi: at + n.len() as u32, ..*name }, format!("__nbt{at}"));
                            more.push_str(&format!("{word} {n} = __nbt{at}; "));
                        }
                    }
                    let b = self.with_semicolon(body.span());
                    late = Some((b, format!("{{ {more}")));
                }
            } else {
                if ty.is_some() && !by_ref && it.ty != Ty::Prim(Prim::Int) && self.quiet == 0 && !self.before(*name).ends_with('*') {
                    // (N43: a cast, as upstream: `for (Dog d in animals)`.)
                    let from = Val::of(elem.clone());
                    let to_class = |c: &Self| c.is_class(&want) && !matches!(want, Ty::Named(i, _) if c.ix.is_corlib(&want, "Object") || c.ix.decls[i].is(TypeKind::Interface));
                    if self.ix.casts(&from, &want) == Tri::No || matches!(elem, Ty::Prim(_)) && to_class(self) {
                        self.check(&from, &want, *name);
                    } else if elem != want
                        && match self.ix.converts(&from, &want, None) {
                            Tri::Yes => false,
                            Tri::Maybe => self.is_class(&elem) && self.is_class(&want),
                            Tri::No => true,
                        }
                        && let (Some(t), Some(ty)) = (self.written(&want), ty)
                    {
                        // `for (var d in animals) { Dog d = (Dog)d; … }`
                        self.put(ty.span(), "var".into());
                        let b = self.with_semicolon(body.span());
                        late = Some((b, format!("{{ {t} {0} = ({t}){0}; ", self.text(*name))));
                    }
                }
                // (A `ref` variable, or one that is a copy.)
                let ty = if ty.is_some() { want } else { elem };
                self.bind(text, Val::of(ty), kind);
            }
            self.round(body);
            if let Some((b, open)) = late {
                self.wrap(b, open, " }");
            }
            self.locals.truncate(n);
    }

    /// `return v;`
    #[inline(never)]
    fn returns(&mut self, s: &'a Stmt) {
        let Stmt::Return { span, value } = s else { return };
            let ret = self.method.ret.clone().unwrap_or(Ty::Unknown);
            match value {
                Some(e) if ret == Ty::Void => {
                    let v = self.expr(e, &Ty::Unknown);
                    if !matches!(v.ty, Ty::Unknown | Ty::Void | Ty::Param(_)) {
                        self.refuse(e.span(), "there is nothing to return here: what this is in gives `void`".into());
                    }
                }
                Some(e) => {
                    if self.method.nested
                        && self.quiet == 0
                        && matches!(ret, Ty::Fn { .. })
                        && matches!(crate::lower::lambda_core(e), Expr::Lambda { .. })
                        && let Some(t) = self.written(&ret)
                    {
                        self.wrap(e.span(), format!("(({t})("), "))");
                    }
                    let v = self.gives(e, &ret);
                    if ret.is_unknown() {
                        self.method.rets.push(if v.ty == Ty::Null { Ty::Unknown } else { v.ty });
                    }
                }
                None => {
                    if !ret.is_unknown() && ret != Ty::Void && !self.method.nested {
                        let t = self.ix.show(&ret);
                        self.refuse(*span, format!("`return` needs a value of type `{t}`"));
                    }
                }
            }
    }

    /// `yield return v;`
    #[inline(never)]
    fn yields_one(&mut self, s: &'a Stmt) {
        let Stmt::YieldReturn { span, value } = s else { return };
            // (N43: what returned an `IEnumerator<int>` stopped the program.)
            let mut of = Ty::Unknown;
            match self.method.ret.clone() {
                None | Some(Ty::Unknown) => {}
                Some(t) if self.ix.is_corlib(&t, "List") => {
                    if let Ty::Named(_, a) = &t
                        && let [t] = &a[..]
                    {
                        of = t.clone();
                    }
                }
                Some(t) => {
                    let m = if t == Ty::Void { "nothing".to_string() } else { format!("a `{}`", self.ix.show(&t)) };
                    self.refuse(*span, format!("`yield` gives the elements of a `List<T>`, and this method returns {m}"));
                }
            }
            if of.is_unknown() {
                self.expr(value, &of);
            } else {
                self.want(value, &of);
            }
    }

    /// A function inside a method.
    #[inline(never)]
    fn local_function(&mut self, s: &'a Stmt) {
        let Stmt::LocalFunction { return_ty, name, generic_params, params, body, .. } = s else { return };
            self.bind(self.text(*name), Val::unknown(), LocalKind::Var);
            if let Some(l) = self.locals.last_mut() {
                l.stmt = Some(s);
            }
            self.bound_is(What::Inner);
            let gps = self.place.gps.len();
            self.place.gps.extend(generic_params.iter().map(|g| g.name.text(self.src)));
            if self.ix.log.is_some() {
                generic_params.iter().for_each(|g| self.saw_own(g.name, What::TypeParam));
            }
            self.known_type(return_ty);
            let n = self.locals.len();
            let outs = self.outs.len();
            self.params(params, true);
            let own_outs = self.outs.split_off(outs);
            let ret = self.ix.ty(return_ty, &self.place);
            if generic_params.is_empty() {
                let plain = |p: &&Param| !matches!(p.modifier, Some((ParamModifier::Params, _)));
                let takes = params.iter().take_while(plain).map(|p| self.ix.ty(&p.ty, &self.place)).collect();
                let need = params.iter().filter(|p| p.default.is_none() && plain(p)).count();
                let most = if params.iter().all(|p| plain(&p)) { params.len() } else { usize::MAX };
                if let Some(l) = self.locals.get_mut(n - 1) {
                    l.counts = (need, most);
                    l.func = Some((takes, ret.clone()));
                }
            } else if params.iter().all(|p| p.modifier.is_none())
                && let takes = params.iter().map(|p| self.ix.ty(&p.ty, &self.place)).collect()
                && let Some(l) = self.locals.get_mut(n - 1)
            {
                let gps = generic_params.iter().map(|g| g.name.text(self.src)).collect();
                l.generic = Some(Rc::new(Generic { gps, takes, gives: ret.clone() }));
            }
            let was = self.method.clone();
            self.method.ret = Some(ret.clone());
            self.method.nested = true;
            self.method.base = n;
            if let Stmt::Expr { expr, .. } = &**body {
                if ret == Ty::Void { self.expr(expr, &Ty::Unknown) } else { self.gives(expr, &ret) };
            } else {
                self.stmt(body);
                if self.quiet == 0 {
                    self.flow_inner(body, ret != Ty::Void && !ret.is_unknown(), own_outs);
                }
            }
            self.method = was;
            self.locals.truncate(n);
            self.place.gps.truncate(gps);
    }

    /// The statement of an `if` or a loop. N42: without braces it is a scope
    /// all the same, and what waits for its end does not wait.
    fn round(&mut self, s: &'a Stmt) {
        self.rounds += 1;
        self.embedded(s);
        self.rounds -= 1;
    }

    fn embedded(&mut self, s: &'a Stmt) {
        let plain = |sp: Span, word: &str| {
            let after = self.text(sp).trim_start().strip_prefix(word).map(str::trim_start);
            after.is_some_and(|t| !t.starts_with(':')).then_some(sp.lo)
        };
        let said = match s {
            Stmt::Defer { span, .. } => plain(*span, "defer")
                .map(|at| (at, "this `defer` runs at once, at the end of the `if` or the loop's round: `defer::` waits for the end of the method")),
            Stmt::Expr { expr: Expr::Assign { value, target, .. }, .. }
                if matches!(&**value, Expr::Prefix { kw: PrefixKw::Scope, .. })
                    && matches!(&**target, Expr::Ident(s) if self.find_local(self.text(*s)).is_some()) =>
            {
                plain(value.span(), "scope").map(|at| (at, "this is gone at once, at the end of the `if` or the loop's round: `scope::` lives to the end of the method"))
            }
            _ => None,
        };
        if let Some((at, what)) = said {
            self.warn_at(at, what);
        }
        if let Stmt::Local { span, .. } | Stmt::Locals { span, .. } = s
            && self.quiet == 0
        {
            let rest = self.src.get(span.hi as usize..).unwrap_or("");
            let semi = rest.trim_start().starts_with(';');
            let hi = span.hi + if semi { (rest.len() - rest.trim_start().len()) as u32 + 1 } else { 0 };
            self.wrap(Span { hi, ..*span }, "{ ".into(), " }");
        }
        self.scoped(s);
    }

    fn scoped(&mut self, s: &'a Stmt) {
        let n = self.locals.len();
        self.stmt(s);
        self.locals.truncate(n);
    }

    fn local(&mut self, span: Span, is_let: bool, ty: Option<&'a Type>, name: Span, init: Option<&'a Expr>) {
        let text = self.text(name);
        let stmt = self.text(span).trim_start();
        let konst = stmt.starts_with("const") || stmt.starts_with("readonly");
        let kind = if is_let || konst { LocalKind::Let } else { LocalKind::Var };
        if konst && init.is_none() {
            let word = stmt.split_whitespace().next().unwrap_or("const");
            self.refuse(name, format!("`{word} {text}` needs its value here"));
        }
        let mut val = match (ty, init) {
            // `(let a, int b) = t;`: the parser keeps the parentheses as a type.
            (Some(_), Some(e)) if text.starts_with('(') => {
                let v = self.expr(e, &Ty::Unknown);
                self.bind_tuple(name, &v.ty, kind);
                return;
            }
            (Some(t), _) => {
                let want = self.decltype(t).unwrap_or_else(|| {
                    self.known_type(t);
                    self.ix.ty(t, &self.place)
                });
                let v = init.map(|e| self.want(e, &want));
                let mut val = Val::of(want);
                if kind == LocalKind::Let {
                    val.constant = matches!(val.ty, Ty::Prim(_)) && v.is_none_or(|v| v.constant || v.k.is_some());
                }
                val
            }
            (None, Some(e)) if matches!(crate::lower::lambda_core(e), Expr::Lambda { .. }) => {
                self.refuse(e.span(), format!("cannot tell the type of this lambda: write it, as in `delegate int(int) {text} = …`"));
                Val::unknown()
            }
            (None, Some(e)) if self.before(e.span()).ends_with("=>") && self.quiet == 0 => {
                self.refuse(e.span(), format!("a method alone does not tell what `{text}` is: write it, as in `delegate void() {text} = => {}`", self.text(e.span())));
                Val::unknown()
            }
            (None, Some(e)) => {
                self.plain_tuple = matches!(e, Expr::Tuple { .. });
                self.alone = matches!(crate::lower::lambda_core(e), Expr::Binary { .. });
                let v = self.expr(e, &Ty::Unknown);
                // `let t = (n, s);`: the tuple's type, which is written nowhere.
                if matches!(e, Expr::Tuple { .. }) && self.quiet == 0 && !v.ty.is_unknown()
                    && let Ty::Tuple(parts) = &v.ty
                    && parts.iter().all(|(_, t)| !t.is_unknown())
                    && let Some(t) = self.written(&v.ty)
                {
                    self.wrap(e.span(), format!("({t})"), "");
                }
                if text.starts_with('(') {
                    self.bind_tuple(name, &v.ty, kind);
                    // N45: `let (a, (b, c)) = t;`: `let (a, n) = t; let (b, c) = n;`
                    if self.quiet == 0 {
                        self.tuple_in_tuple(name, e.span().hi);
                    }
                    return;
                }
                if v.ty == Ty::Null {
                    self.refuse(e.span(), format!("`null` does not tell what `{text}` is: write its type"));
                }
                if matches!(e, Expr::Ident(s) if self.text(*s) == "default") {
                    self.refuse(e.span(), format!("`default` does not tell what `{text}` is: write its type"));
                }
                if let Expr::DotIdent { name, .. } = e
                    && self.text(*name) != "."
                {
                    self.refuse(e.span(), format!("`.{}` does not tell what `{text}` is: write its type", self.text(*name)));
                }
                self.narrow(e, &v.ty);
                // (Lowering has a literal's characters where nothing asks for
                // a `String`.)
                if gives_literal(e) && self.ix.is_corlib(&v.ty, "String") {
                    self.wrap(e.span(), "((String)(".into(), "))");
                }
                if matches!(v.ty, Ty::Array(..)) && !matches!(e, Expr::Prefix { .. }) {
                    self.note(e, &v.ty);
                }
                // `let n = a?.b.mN;`
                if asks_null(e)
                    && matches!(v.ty, Ty::Nullable(_))
                    && let Some(t) = self.written(&v.ty)
                {
                    self.wrap(e.span(), format!("({t})("), ")");
                }
                let mut val = Val::of(match v.ty {
                    Ty::Null | Ty::Void | Ty::Meta(_) => Ty::Unknown,
                    t => t,
                });
                if kind == LocalKind::Let {
                    val.constant = matches!(val.ty, Ty::Prim(_)) && (v.constant || v.k.is_some());
                }
                val
            }
            // `var n;` of a parameter: a copy that can be changed.
            (None, None) if !self.locals.iter().any(|l| l.name == text) && !text.starts_with('(') => {
                self.refuse(name, format!("`{text}` needs a value here, or its type: nothing tells what it is"));
                Val::unknown()
            }
            (None, None) => self
                .locals
                .iter()
                .rev()
                .find(|l| l.name == text)
                .map_or(Val::unknown(), |l| if l.kind == LocalKind::Param { l.val.clone() } else { Val::of(l.val.ty.clone()) }),
        };
        if let (true, Some(e)) = (stmt.starts_with("const"), init) {
            self.only_constant(e, &format!("`const {text}`"));
        }
        // (A constant `char8*` is its literal still.)
        val.lit = stmt.starts_with("const") && matches!(init, Some(Expr::Str(_))) && matches!(val.ty, Ty::Ptr(_));
        if stmt.starts_with("const") {
            val.k = init.and_then(|e| self.const_int(e)).filter(|_| matches!(val.ty, Ty::Prim(p) if p.is_int()));
            val.constant = val.k.is_none();
        }
        if !matches!((ty, init), (None, None)) {
            self.named_before(text, name);
        }
        let text = if matches!((ty, init), (None, None)) { self.saw_again(text) } else { text };
        self.bind(text, val, kind);
        let l = self.locals.last_mut().expect("just bound");
        l.declared = ty.is_some();
        l.made = matches!(init, Some(Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, .. }));
    }

    /// No variable is in `e`, whose value the compiler has to know.
    pub fn only_constant(&mut self, e: &'a Expr, what: &str) {
        let mut var = None;
        crate::lower::walk_exprs(e, &mut |x| {
            if let Expr::Ident(s) = x
                && let Some(l) = self.find_local(self.text(*s))
                && l.val.k.is_none()
                && !l.val.constant
                && !l.val.lit
                // (A `T` of `where T : const String`.)
                && !l.val.ty.is_open()
                && !l.val.ty.is_unknown()
            {
                var = Some(self.text(*s));
            }
            // (`cOff && …`: the constant on the left tells, as upstream.)
            if let Expr::Binary { op: BinOp::And | BinOp::Or, lhs, .. } = x
                && matches!(&**lhs, Expr::Ident(s) if self.find_local(self.text(*s)).is_none_or(|l| l.val.constant || l.val.k.is_some()))
            {
                return false;
            }
            !matches!(x, Expr::Lambda { .. } | Expr::TypeOf { .. } | Expr::SizeOf { .. })
        });
        if let Some(v) = var {
            self.refuse(e.span(), format!("{what} wants a constant, and `{v}` is none"));
        }
    }

    /// What is written to in `(a, (b, let c)) = …`.
    fn tuple_places(&mut self, elems: &'a [Expr]) {
        for e in elems {
            if let Expr::Tuple { elems, .. } = e {
                self.tuple_places(elems);
            } else if matches!(e, Expr::Ident(s) if self.text(*s) == "_") {
            } else if !self.declares(e) && !matches!(e, Expr::CondDecl { .. }) {
                self.expr(e, &Ty::Unknown);
                self.modify(e);
            }
        }
    }

    /// What `(a, (b, let c)) = …` declares, of a value of type `of`.
    fn tuple_names(&mut self, elems: &'a [Expr], of: &Ty) {
        for (i, e) in elems.iter().enumerate() {
            let given = match of {
                Ty::Tuple(t) if t.len() == elems.len() => t[i].1.clone(),
                _ => Ty::Unknown,
            };
                if let Expr::Tuple { elems, .. } = e {
                self.tuple_names(elems, &given);
                continue;
            }
            // `(let a, int b) = t;`
            if let Expr::CondDecl { ty, name, .. } = e {
                let written = ty.as_ref().filter(|t| !matches!(self.text(t.span()), "let" | "var"));
                let ty = match written {
                    Some(t) => {
                        self.known_type(t);
                        let t = self.ix.ty(t, &self.place);
                        self.check(&Val::of(given), &t, *name);
                        t
                    }
                    None => given,
                };
                let kind = if self.after_word(*name, "let") { LocalKind::Let } else { LocalKind::Var };
                self.bind(self.text(*name), Val::of(ty), kind);
            } else if let Expr::Ident(s) = e
                && self.declares(e)
            {
                let ty = given;
                let kind = if self.after_word(*s, "let") { LocalKind::Let } else { LocalKind::Var };
                self.bind(self.text(*s), Val::of(ty), kind);
            }
        }
    }

    /// N45: each tuple in the pattern at `name` gets a name, and is taken
    /// apart behind `end`, the end of the statement's value.
    fn tuple_in_tuple(&mut self, name: Span, end: u32) {
        fn apart(inner: &str, at: usize, out: &mut Vec<(usize, usize, String)>) {
            for (lo, part) in tuple_parts(inner) {
                let n = part.trim();
                if n.starts_with('(') {
                    let lo = at + lo + part.len() - part.trim_start().len();
                    out.push((lo, lo + n.len(), n.to_string()));
                }
            }
        }
        let rest = self.src.get(name.lo as usize..end as usize).unwrap_or("");
        let mut depth = 0;
        let Some(len) = rest.find(|c: char| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        }) else {
            return;
        };
        let word = if self.before(name).ends_with("var") { "var" } else { "let" };
        let mut todo = vec![(rest[1..len].to_string(), name.lo as usize + 1, true)];
        let mut more = String::new();
        while let Some((inner, at, first)) = todo.pop() {
            let mut found = Vec::new();
            apart(&inner, at, &mut found);
            for (lo, hi, n) in found {
                let t = format!("__nbin{lo}");
                if first {
                    self.put(Span { lo: lo as u32, hi: hi as u32, ..name }, t.clone());
                }
                let of = &n[1..n.len() - 1];
                let mut deeper = Vec::new();
                apart(of, lo + 1, &mut deeper);
                let mut shown = of.to_string();
                for (a, b, _) in deeper.iter().rev() {
                    shown.replace_range(a - lo - 1..b - lo - 1, &format!("__nbin{a}"));
                }
                more.push_str(&format!("; {word} ({shown}) = {t}"));
                todo.push((of.to_string(), lo + 1, false));
            }
        }
        if !more.is_empty() {
            self.edit(end, more);
        }
    }

    /// `let (a, b) = …`: the names, each with its element's type.
    fn bind_tuple(&mut self, name: Span, ty: &Ty, kind: LocalKind) {
        // (The name's span may be the first parenthesis alone.)
        let rest = &self.src[name.lo as usize..];
        let mut depth = 0;
        let end = rest.find(|c: char| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        });
        let text = &rest[..end.map_or(rest.len(), |n| n + 1)];
        let inner = text.strip_prefix('(').unwrap_or(text);
        let inner = inner.strip_suffix(')').unwrap_or(inner);
        if matches!(ty, Ty::Named(..) | Ty::Prim(_) | Ty::Array(..) | Ty::Ptr(_)) && self.quiet == 0 {
            self.refuse(name, format!("the names in `{text}` want a tuple, and `{}` is none", self.ix.show(ty)));
        }
        if inner.contains('(') {
            // A tuple in it.
            for (i, (lo, part)) in tuple_parts(inner).into_iter().enumerate() {
                let t = match ty {
                    Ty::Tuple(e) => e.get(i).map_or(Ty::Unknown, |(_, t)| t.clone()),
                    _ => Ty::Unknown,
                };
                let n = part.trim();
                if n.starts_with('(') {
                    let at = name.lo + 1 + (lo + part.len() - part.trim_start().len()) as u32;
                    self.bind_tuple(Span { lo: at, hi: at + n.len() as u32, ..name }, &t, kind);
                } else if n != "_" {
                    self.bind(n.split_whitespace().last().unwrap_or(n), Val::of(t), kind);
                }
            }
            return;
        }
        let elems = match ty {
            Ty::Tuple(e) => Some(e.clone()),
            _ => None,
        };
        if let Some(e) = &elems
            && let n = inner.split(',').count()
            && n != e.len()
        {
            self.refuse(name, format!("`{text}` names {n} values, and the tuple has {}", e.len()));
        }
        for (i, part) in inner.split(',').enumerate() {
            let words: Vec<&str> = part.split_whitespace().collect();
            let Some(n) = words.last() else { continue };
            let kind = match words[..] {
                ["let", _] => LocalKind::Let,
                ["var", _] => LocalKind::Var,
                _ => kind,
            };
            let typed = words.len() > 1 && !matches!(words[0], "let" | "var");
            let ty = elems.as_ref().and_then(|e| e.get(i)).map_or(Ty::Unknown, |(_, t)| t.clone());
            self.bind(n, Val::of(if typed { Ty::Unknown } else { ty }), kind);
        }
    }

    fn switch(&mut self, span: Span, on: &'a Expr, arms: &'a [newbf_parser::SwitchArm]) {
        let v = self.expr(on, &Ty::Unknown);
        let plain = matches!(v.ty, Ty::Prim(_)) || matches!(v.ty, Ty::Named(i, _) if self.ix.is_typed_prim(i));
        let mut said: Vec<(Option<i128>, &str)> = Vec::new();
        for a in arms {
            let n = self.locals.len();
            let mut bound = Default::default();
            for (k, p) in a.pattern.iter().chain(&a.extra).enumerate().filter(|_| !a.extra.is_empty()) {
                let mut own = Default::default();
                crate::lower::declared_names(p, self.src, &mut own);
                let mut twice: Vec<&String> = own.intersection(&bound).collect();
                twice.sort();
                if k > 0
                    && let [n, ..] = twice[..]
                {
                    let m = format!("`{n}` is bound by more than one of the patterns of this `case`: each has a variable of its own, and only the last one's is seen: write a `case` for each");
                    self.refuse(p.span(), m);
                }
                bound.extend(own);
            }
            for p in a.pattern.iter().chain(&a.extra) {
                if crate::lower::when_pattern(p, self.src) {
                    self.cond(p);
                    continue;
                }
                let from = self.locals.len();
                self.pattern(p, &v.ty);
                self.bound_twice(p, from);
                // (The value of one `case` is that of no other.)
                let name = match p {
                    Expr::DotIdent { name, .. } => self.text(*name),
                    _ => "",
                };
                let k = if name.is_empty() { self.const_int(p) } else { None };
                if plain && a.guard.is_none() && (k.is_some() || !name.is_empty()) && self.quiet == 0 {
                    if said.contains(&(k, name)) {
                        self.refuse(p.span(), format!("the `switch` has a `case {}` already", self.text(p.span())));
                    }
                    said.push((k, name));
                }
            }
            if let Some(g) = &a.guard {
                self.cond(g);
            }
            for s in &a.body {
                self.stmt(s);
            }
            self.locals.truncate(n);
        }
        // (Of a constant, only its own case is compiled.)
        let konst = v.constant && matches!(on, Expr::Ident(_));
        if !konst {
            self.exhaustive(span, &v.ty, arms);
        }
    }

    /// Bind what a pattern names.
    /// N43: `.A(let x, let x)`: only the last of them was seen.
    fn bound_twice(&mut self, p: &'a Expr, from: usize) {
        let names: Vec<&str> = self.locals.iter().skip(from).map(|l| l.name).filter(|n| *n != "_").collect();
        if let Some(n) = names.iter().enumerate().find_map(|(i, n)| names[..i].contains(n).then_some(*n)) {
            self.refuse(p.span(), format!("this pattern binds `{n}` twice"));
        }
    }

    /// N47: the `let` or `var` before a whole case, `case let .Enter(a, b)`,
    /// which the parser takes for what the case is of.
    pub(super) fn word_before_case(&self, callee: &Expr) -> Option<Span> {
        match callee {
            Expr::Member { base, .. } => match &**base {
                Expr::Ident(w) if matches!(self.text(*w), "let" | "var") => Some(*w),
                _ => None,
            },
            _ => None,
        }
    }

    /// The names in `e` that a `let` before the whole case declares.
    fn word_each(&mut self, e: &'a Expr, word: &str, to: &mut Vec<Span>) {
        match e {
            Expr::Ident(s) if !matches!(self.text(*s), "_" | "?" | "null" | "default" | "true" | "false") && !self.after_word(*s, "let") && !self.after_word(*s, "var") => {
                self.put(Span { hi: s.lo, ..*s }, format!("{word} "));
                to.push(*s);
            }
            Expr::Call { args, .. } => args.iter().for_each(|a| self.word_each(a, word, to)),
            Expr::Tuple { elems, .. } => elems.iter().for_each(|a| self.word_each(a, word, to)),
            _ => {}
        }
    }

    fn pattern(&mut self, p: &'a Expr, on: &Ty) {
        if let Expr::Call { callee, args, .. } = p
            && let Some(w) = self.word_before_case(callee)
        {
            let word = self.text(w).to_string();
            let mut names = Vec::new();
            args.iter().for_each(|a| self.word_each(a, &word, &mut names));
            self.put(w, String::new());
            let was = std::mem::replace(&mut self.worded, names);
            self.pattern_of(p, on);
            self.worded = was;
        } else {
            self.pattern_of(p, on);
        }
    }

    fn pattern_of(&mut self, p: &'a Expr, on: &Ty) {
        match p {
            Expr::Call { callee, args, .. } => {
                let name = match &**callee {
                    Expr::DotIdent { name, .. } | Expr::Member { name, .. } | Expr::Ident(name) => self.text(*name),
                    _ => "",
                };
                if matches!(name, "let" | "var") {
                    let parts: Vec<String> = args.iter().map(|a| format!("{name} {}", self.text(a.span()).trim())).collect();
                    self.refuse(callee.span(), format!("in a pattern each part has its own `{name}`: write `({})`", parts.join(", ")));
                    return;
                }
                let payload = self.payload(on, name);
                if self.ix.log.is_some() {
                    self.saw_pattern(callee, on, args);
                }
                if let Some(p) = &payload
                    && args.len() != p.len()
                    // (`.Err(let e)` of a `Result<T>`: the error is a `void`.)
                    && !(name == "Err" && args.len() == 1 && self.ix.is_corlib(on, "Result"))
                {
                    let (n, s) = (p.len(), if p.len() == 1 { "" } else { "s" });
                    let m = format!("the case `{name}` of `{}` has {n} value{s}, not {}", self.ix.show(on), args.len());
                    self.refuse(callee.span(), m);
                } else if let (None, Ty::Named(id, _), Expr::DotIdent { name, .. }) = (&payload, on, &**callee) {
                    self.no_dot(*name, *id, on);
                }
                for (i, a) in args.iter().enumerate() {
                    let a = match a {
                        Expr::Named { value, .. } => value,
                        a => a,
                    };
                    let ty = payload.as_ref().and_then(|p| p.get(i)).cloned().unwrap_or(Ty::Unknown);
                    self.pattern(a, &ty);
                }
            }
            Expr::Tuple { elems, .. } => {
                let types = match on {
                    Ty::Tuple(t) if t.len() == elems.len() => Some(t.clone()),
                    _ => None,
                };
                for (i, e) in elems.iter().enumerate() {
                    let ty = types.as_ref().map_or(Ty::Unknown, |t| t[i].1.clone());
                    self.pattern(e, &ty);
                }
            }
            Expr::Ident(s) => {
                if self.after_word(*s, "let") {
                    self.bind(self.text(*s), Val::of(on.clone()), LocalKind::Let);
                } else if self.after_word(*s, "var") || self.worded.contains(s) {
                    self.bind(self.text(*s), Val::of(on.clone()), LocalKind::Var);
                } else if let Some(n) = self.name_after(*s) {
                    // (N47: `case .Ok(int len)` of an `int`: lowering reads `var len`.)
                    let same = matches!(on, Ty::Prim(p) if p.name() == self.text(*s)) || self.written(on).as_deref() == Some(self.text(*s));
                    if same {
                        self.put(*s, "var".into());
                    }
                    self.bind(n, if same { Val::of(on.clone()) } else { Val::unknown() }, LocalKind::Var);
                } else if self.quiet == 0 && matches!(on, Ty::Prim(_)) && self.text(*s) != "?" && self.text(*s) != "_" {
                    // N45: `case someName:` of another type was never met.
                    if self.binds_method(p) && self.names_no_value(p) {
                        self.refuse(p.span(), format!("`=> {}` is a method, and cannot be a `{}`", self.text(*s), self.ix.show(on)));
                    } else {
                        self.want(p, on);
                    }
                }
            }
            Expr::CondDecl { ty, name, .. } => {
                let written = ty.as_ref().filter(|t| !matches!(self.text(t.span()), "let" | "var"));
                let ty = written.map_or_else(|| on.clone(), |t| self.ix.ty(t, &self.place));
                let kind = if self.after_word(*name, "let") { LocalKind::Let } else { LocalKind::Var };
                self.bind(self.text(*name), Val::of(ty), kind);
            }
            Expr::Paren { inner, .. } => self.pattern(inner, on),
            _ => {
                // (`case .B:` takes one with any values.)
                self.tell_casts(p, on);
                let was = std::mem::replace(&mut self.any_values, matches!(p, Expr::DotIdent { .. } | Expr::Member { .. }));
                let v = self.expr(p, on);
                self.any_values = was;
                let range = ["Range", "ClosedRange", "IndexRange"].iter().any(|n| self.ix.is_corlib(&v.ty, n));
                if v.ty == Ty::Null && matches!(on, Ty::Prim(_)) {
                    let m = self.no_conversion(&v, on);
                    self.refuse(p.span(), m);
                } else if self.quiet == 0
                    && !range
                    && self.ix.converts(&v, on, self.place.decl) == Tri::No
                    && self.ix.converts(&Val::of(on.clone()), &v.ty, self.place.decl) == Tri::No
                {
                    let m = self.no_conversion(&v, on);
                    self.refuse(p.span(), m);
                }
            }
        }
    }

    /// `case .B(int c)`, `out int w`: the parser keeps the type; the name
    /// follows it.
    fn name_after(&self, s: Span) -> Option<&'a str> {
        let rest = self.src.get(s.hi as usize..)?;
        let rest = rest.strip_prefix(|c: char| c == ' ' || c == '\t')?.trim_start();
        let n = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
        let word = &rest[..n];
        (n > 0
            && !word.starts_with(|c: char| c.is_ascii_digit())
            && !matches!(word, "when" | "is" | "as" | "case" | "in" | "else"))
        .then_some(word)
    }

    /// The types of what the case `name` of the enum `t` carries.
    pub fn payload(&self, t: &Ty, name: &str) -> Option<Vec<Ty>> {
        let Ty::Named(id, args) = t else { return None };
        let id = *id;
        self.ix.own(id, args, name).iter().find_map(|m| match m.m {
            Member::EnumCase { payload, .. } => {
                let at = self.ix.place_in(id, m.part);
                Some(payload.iter().map(|p| self.ix.ty(&p.ty, &at).subst(&m.map)).collect())
            }
            _ => None,
        })
    }

    // ── expressions ─────────────────────────────────────────────────

    /// A condition must be a `bool`.
    pub fn cond(&mut self, e: &'a Expr) {
        if let Expr::CondDecl { .. } = e {
            self.expr(e, &Ty::Unknown);
            return;
        }
        self.want(e, &Ty::Prim(Prim::Bool));
    }

    /// `e` where a `to` is wanted: an error when it does not convert.
    pub fn want(&mut self, e: &'a Expr, to: &Ty) -> Val {
        let v = self.expr(e, to);
        if self.ref_for_value(e, to) {
            return Val::unknown();
        }
        if let Ty::Meta(t) = &v.ty
            && !matches!(**t, Ty::Param(_) | Ty::Unknown | Ty::Const(_))
            && matches!(e, Expr::Ident(_))
            && !to.is_unknown()
            && self.quiet == 0
        {
            self.refuse(e.span(), format!("`{}` is a type, and a value is wanted here: `typeof({0})` is one", self.text(e.span())));
            return Val::unknown();
        }
        // N45: `int[3] v = (1, 2, 3);`
        if let (Ty::Sized(_, Some(n)), Expr::Tuple { elems, .. }) = (to, e)
            && elems.len() != *n as usize
            && !elems.last().is_some_and(|e| self.text(e.span()) == "?")
            // (`(1, 2, )` leaves the rest.)
            && !(elems.len() < *n as usize && self.text(e.span()).trim_end_matches(')').trim_end().ends_with(','))
        {
            let (n, m) = (*n as usize, elems.len());
            self.refuse(e.span(), if m < n { format!("too few elements, {} more are expected", n - m) } else { format!("too many elements, {} fewer are expected", m - n) });
            return Val::unknown();
        }
        if let (Ty::Sized(of, Some(n)), Expr::Tuple { elems, .. }) = (to, e)
            && elems.len() < *n as usize
            && !elems.last().is_some_and(|e| self.text(e.span()) == "?")
            && let Some(t) = self.written(to)
        {
            for x in elems {
                let v = self.quietly(|c| c.expr(x, of));
                self.check(&v, of, x.span());
            }
            // (`int*[2](p, q)` would be a product. `.(…)` around it says it.)
            let t = if t.contains('*') { String::from(".") } else { t };
            self.edit(e.span().lo, t);
            return Val::of(to.clone());
        }
        if matches!(to, Ty::Sized(..))
            && matches!(e, Expr::Tuple { .. })
            && matches!(v.ty, Ty::Tuple(_))
            && self.ix.converts(&v, to, None) != Tri::No
            && let Some(t) = self.written(to)
        {
            self.edit(e.span().lo, if t.contains('*') { ".".into() } else { t });
        }
        self.check(&v, to, e.span());
        self.as_object(e, &v, to);
        v
    }

    /// What is boxed has the name of its type with it.
    fn as_object(&mut self, e: &'a Expr, v: &Val, to: &Ty) {
        if !self.ix.is_corlib(to, "Object") {
            return;
        }
        self.name_it(e, &v.ty);
        // N45: not each place that takes an object looks what the number is.
        if self.is_erased(&v.ty) && self.quiet == 0 {
            self.wrap(e.span(), "((Object)(".into(), "))");
        }
    }

    /// N45: [`Self::want`] of what a method gives: what is boxed for it is gone
    /// with the method. (`return maybe;` and `return M!();` gave such a box.)
    fn gives(&mut self, e: &'a Expr, to: &Ty) -> Val {
        let v = self.want(e, to);
        let to = match to {
            Ty::Named(_, a) if self.ix.is_corlib(to, "Result") && a.len() == 1 && v.ty != *to => &a[0],
            to => to,
        };
        if self.quiet == 0
            && (self.ix.is_corlib(to, "Object") || matches!(to, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface)))
            && (matches!(v.ty, Ty::Prim(_) | Ty::Nullable(_) | Ty::Tuple(_) | Ty::Sized(..)) || matches!(&v.ty, Ty::Named(i, _) if self.ix.decls[*i].is_value()))
        {
            self.refuse(e.span(), "the value is boxed for this method only, so it cannot be returned as an object or an interface: `new box` gives one that can".into());
        }
        v
    }

    /// N45: `float x = ref n;` read the bits of `n`. A `ref` is for a `ref`
    /// parameter, a `ref` variable and what a `ref` method gives.
    fn ref_for_value(&mut self, e: &'a Expr, to: &Ty) -> bool {
        let Expr::Prefix { kw: PrefixKw::Ref, span, .. } = e else { return false };
        if self.quiet > 0 || to.is_unknown() {
            return false;
        }
        let before = self.before(e.span());
        let said = &before[before.rfind([';', '{', '}', '(', ',']).map_or(0, |i| i + 1)..];
        let said: String = said.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join(" ");
        let words = |t: &str, w: &str| t.split(|c: char| !c.is_alphanumeric() && c != '_').any(|x| x == w);
        let gives = before.ends_with("=>") || before.ends_with("return");
        let ok = words(&said, "ref")
            || gives && (self.method.nested || self.of.is_none_or(|m| has(modifiers(m), Modifier::Ref) || words(self.src.get(m.span().lo as usize..e.span().lo as usize).unwrap_or(""), "ref")));
        if !ok {
            let t = self.ix.show(to);
            self.refuse(*span, format!("a `ref` is wanted only where the variable or the parameter is a `ref {t}` too: leave `ref` out here"));
        }
        !ok
    }

    fn check(&mut self, v: &Val, to: &Ty, at: Span) {
        if self.quiet > 0 {
            return;
        }
        if self.ix.converts(v, to, self.place.decl) != Tri::No && !self.any_to_prim(&v.ty, to) {
            // N43: the operator of an enum that is a number below. (Lowering
            // finds it at a cast, and where such an enum is an argument.)
            if let Some(w) = self.by_enum(v, to) {
                self.wrap(at, format!("({w})("), ")");
            } else if let Some(by) = self.enum_made(v, to, false) {
                self.wrap(at, format!("{by}("), ")");
            }
            self.chars_of(v, to, at);
            // (A text is the `String` it is written as.)
            if self.ix.is_corlib(to, "Span") && self.ix.is_corlib(&v.ty, "String") {
                self.wrap(at, "(String)(".into(), ")");
            }
            // (And the `StringView` that a `Result` or a `T?` of one holds.)
            if self.holds_view(to) && self.ix.is_corlib(&v.ty, "String") {
                self.wrap(at, "(StringView)(".into(), ")");
            }
            return;
        }
        let message = self.no_conversion(v, to);
        self.refuse(at, message);
    }

    /// N45: which parameter the argument `k` is for, and it without its name.
    fn placed(&self, c: &Cand<'a>, args: &'a [Expr], k: usize) -> Option<(usize, &'a Expr)> {
        match &args[k] {
            Expr::Named { name, value, .. } => {
                let src = self.ix.src(c.mem.part.file);
                let i = c.params.iter().position(|p| p.name.is_some_and(|s| s.text(src) == self.text(*name)))?;
                Some((i, value))
            }
            a => Some((k, a)),
        }
    }

    /// N43: an enum's operators to and from what the parameters of `c` are.
    fn enum_args(&mut self, c: &Cand<'a>, args: &'a [Expr], vals: &[Val], first: usize) {
        let fixed = c.tys.len() - usize::from(Self::variadic(c));
        for (k, v) in vals.iter().enumerate().take(fixed.saturating_sub(first)) {
            let Some((i, a)) = self.placed(c, args, k) else { continue };
            let Some(t) = c.tys.get(i + if matches!(args[k], Expr::Named { .. }) { 0 } else { first }).cloned() else { continue };
            if self.by_ref_arg(a) {
                continue;
            }
            let at = a.span();
            // (`F<T>(T value, T usual)`: the enum that another argument is.)
            let told = if matches!(t, Ty::Param(_)) && self.names_cases(a) {
                let same = |j: usize| c.tys.get(j + first) == Some(&t) && matches!(&vals[j].ty, Ty::Named(id, _) if self.ix.decls[*id].is(TypeKind::Enum));
                (0..vals.len()).find(|&j| j != k && same(j)).map(|j| vals[j].ty.clone())
            } else {
                None
            };
            self.name_cases(a, told.as_ref().unwrap_or(&t));
            if let Some(w) = self.by_enum(v, &t) {
                self.wrap(at, format!("({w})("), ")");
            } else if let Some(by) = self.enum_made(v, &t, false) {
                self.wrap(at, format!("{by}("), ")");
            }
            // (A `$"…"` that is named is made before the call is known.)
            let v = if matches!((a, &args[k]), (Expr::Interp { .. }, Expr::Named { .. })) { &Val::of(self.ix.corlib_ty("String")) } else { v };
            self.chars_of(v, &t, at);
        }
        // (And of `params char8*[]`.)
        if fixed < c.tys.len()
            && let Some(Ty::Array(of, 1)) = c.tys.last()
        {
            for (a, v) in args.iter().zip(vals).skip(fixed.saturating_sub(first)) {
                self.chars_of(v, of, a.span());
            }
        }
    }

    /// N44: a `String` as a `char8*` is its text, with a 0 behind it. (One
    /// that is written there is that already.)
    fn chars_of(&mut self, v: &Val, to: &Ty, at: Span) {
        if !v.lit && self.quiet == 0 && *to == Ty::Ptr(Ty::Prim(Prim::C8).into()) && self.ix.is_corlib(&v.ty, "String") {
            self.wrap(at, "String.CharsOf(".into(), ")");
        }
        if self.quiet == 0 && (self.ix.is_corlib(to, "Object") || matches!(to, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface))) {
            self.ptr_object(v, at);
        }
    }

    /// N45: a pointer that is put in an object.
    fn ptr_object(&mut self, v: &Val, at: Span) {
        if let Ty::Ptr(of) = &v.ty
            && let Some(w) = if **of == Ty::Void { Some("void".to_string()) } else { self.written(of) }
        {
            let shown = if **of == Ty::Void { "null".into() } else { format!("\"{}*\"", self.ix.show(of)) };
            self.wrap(at, format!("__NewBFPtr<{w}>.Of("), &format!(", {shown})"));
        }
    }

    /// N44: `to`, where an operator of `v`'s enum makes one (N43: a number).
    fn by_enum(&self, v: &Val, to: &Ty) -> Option<String> {
        let one = matches!(to, Ty::Prim(_)) || matches!(to, Ty::Named(i, _) if !self.ix.decls[*i].is(TypeKind::Interface));
        if !one || *to == v.ty || !self.ix.own_enum(&v.ty) || self.ix.is_corlib(to, "Object") || !self.ix.converted_by(v, to) {
            return None;
        }
        self.written(to)
    }

    /// N43: the method that the operator is which makes the enum `to` of `v`.
    fn enum_made(&self, v: &Val, to: &Ty, cast: bool) -> Option<String> {
        let to = match (to, &v.ty) {
            (_, Ty::Nullable(_)) => return None,
            (Ty::Nullable(t), _) => t,
            (t, _) => t,
        };
        if v.ty != *to
            && let Some((owner, tys)) = self.ix.generic_conversion(v, to, cast)
        {
            let tys: Option<Vec<String>> = tys.iter().map(|t| self.written(t)).collect();
            return Some(format!("{}.{}<{}>", self.written(&owner)?, crate::hook_fold::CONVERT, tys?.join(", ")));
        }
        if !self.ix.own_enum(to) || v.ty == *to || v.k == Some(0) || matches!(v.ty, Ty::Null) || v.ty.is_unknown() {
            return None;
        }
        Some(format!("{}.{}", self.written(to)?, self.ix.enum_made_by(v, to, cast)?))
    }

    /// N41: a `T` that can be anything is no truth and no number.
    fn any_to_prim(&self, from: &Ty, to: &Ty) -> bool {
        let (Ty::Param(p), Ty::Prim(_)) = (from, to) else { return false };
        // (`where bool : operator implicit T` is asked of `bool`.)
        let free = |ws: &[newbf_parser::WhereClause], file: usize| ws.iter().all(|w| !w.span.text(self.ix.src(file)).contains("operator"));
        let around = self.ix.chain(self.place.decl).all(|i| self.ix.decls[i].parts.iter().all(|p| free(&p.td.constraints, p.file)));
        !self.method.nested
            && self.place.gps.iter().any(|g| **g == **p)
            && self.asked_of(p).is_empty()
            && around
            && matches!(self.of, Some(Member::Method { constraints, .. }) if free(constraints, self.place.file))
    }

    pub fn no_conversion(&self, v: &Val, to: &Ty) -> String {
        let (from, t) = (self.ix.show(&v.ty), self.ix.show(to));
        if let (Some(k), Ty::Prim(p)) = (v.k, to)
            && p.is_int()
            && matches!(v.ty, Ty::Prim(f) if f.is_int())
        {
            return format!("the value {k} does not fit in `{t}`");
        }
        let numbers = |t: &Ty| match t {
            Ty::Prim(p) => *p != Prim::Bool,
            Ty::Named(i, _) => self.ix.is_typed_prim(*i),
            _ => false,
        };
        let cast = numbers(&v.ty) && numbers(to)
            || matches!((&v.ty, to), (Ty::Ptr(_), Ty::Ptr(_)))
            || matches!((&v.ty, to), (Ty::Named(a, _), Ty::Named(b, _)) if self.ix.derives(*b, *a) == Tri::Yes);
        if cast {
            format!("cannot convert `{from}` to `{t}` without a cast")
        } else {
            format!("cannot convert `{from}` to `{t}`")
        }
    }

    /// The type of `e`, where a `want` is expected.
    pub fn expr(&mut self, e: &'a Expr, want: &Ty) -> Val {
        if self.ix.log.is_some() {
            self.in_time();
            self.wanting(e, want);
        }
        if matches!(want, Ty::Fn { .. }) && matches!(e, Expr::Ident(_) | Expr::Member { .. }) && self.quiet == 0 {
            match self.before(e.span()).strip_suffix("=>") {
                Some(b) if !b.trim_end().ends_with(')') => self.same_shape(e, want),
                // N45: `D d = M;`, which is taken for `=> M`.
                None if self.names_no_value(e) => self.same_shape(e, want),
                _ => {}
            }
        }
        // N45: `int n = => M;` was the address of `M`.
        else if self.quiet == 0 && self.binds_method(e) && self.no_function(want) && self.bound != Some(e.span().lo) && self.names_no_value(e) {
            self.refuse(e.span(), format!("`=> {}` is a method, and cannot be a `{}`", self.text(e.span()), self.ix.show(want)));
            return Val::unknown();
        }
        let before = self.untyped.as_ref().map_or(0, Vec::len);
        let v = if self.quiet > 0 && matches!(e, Expr::Call { .. } | Expr::Binary { .. } | Expr::Ternary { .. } | Expr::Paren { .. }) { self.call_once(e, want) } else { self.typed(e, want) };
        if v.ty.is_unknown() && self.quiet == 0 && !matches!(want, Ty::Fn { .. }) {
            self.not_called(e);
        }
        if self.untyped.is_none() {
            return v;
        }
        if matches!(v.ty, Ty::Unknown) && self.names_no_value(e) {
            return v;
        }
        // Where nothing in it is unknown, it is where the trail is lost.
        if self.quiet == 0
            && matches!(v.ty, Ty::Unknown)
            && let Some(log) = &mut self.untyped
        {
            let fresh = log.len() == before;
            log.push(Untyped { file: self.place.file, at: e.span(), kind: kind_of(e), first: fresh });
        }
        if self.quiet == 0 {
            self.read += 1;
        }
        v
    }

    fn call_once(&mut self, e: &'a Expr, want: &Ty) -> Val {
        let state = |c: &Self| {
            let last = c.locals.last().map_or(0, |l| l.nth);
            [c.locals.len(), last, c.place.decl.map_or(0, |d| d + 1), c.place.gps.len(), c.friend as usize]
        };
        let key = (std::ptr::from_ref(e) as usize, state(self));
        if let Some((_, v)) = self.asked.get(&key).and_then(|all| all.iter().find(|(w, _)| w == want)) {
            return v.clone();
        }
        let v = self.typed(e, want);
        // (Not where it declares something: `F(let x)`.)
        if state(self) == key.1 {
            self.asked.entry(key).or_default().push((want.clone(), v.clone()));
        }
        v
    }

    /// Whether the statement at `at` is the last of the mixin being read.
    fn gives_mixin(&self, at: Span) -> bool {
        matches!(self.of, Some(Member::Mixin { body: MethodBody::Block(Stmt::Block { stmts, .. }), .. }) if stmts.last().is_some_and(|s| s.span() == at))
    }

    /// N43: `a.b;`, `x == 3;`: a value that nothing takes, and nothing done.
    fn does_nothing(&mut self, e: &'a Expr) {
        let idle = match e {
            Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Char(_) | Expr::Bool(..) | Expr::Ident(_) | Expr::Member { .. } => true,
            Expr::Index { .. } | Expr::This(_) | Expr::Ternary { .. } => true,
            Expr::Binary { op, .. } => !matches!(op, BinOp::Case | BinOp::NullCoalesce),
            Expr::Unary { op, .. } => matches!(op, UnOp::Neg | UnOp::Not | UnOp::Deref | UnOp::BitNot),
            _ => false,
        };
        // (Without a `;` it may be what a mixin or a block gives.)
        if idle && self.quiet == 0 && self.src[e.span().hi as usize..].trim_start().starts_with(';') {
            let t = self.text(e.span());
            let m = format!("`{t}` does nothing here: a statement is an assignment, a call, `++` or `--`, or makes an object");
            self.refuse(e.span(), m);
        }
    }

    /// N42: a method of the program that is named and not called has no value
    /// (`() => x.Size`, `let n = x.Size;`), unless `=> x.Size` binds it.
    fn not_called(&mut self, e: &'a Expr) {
        let (on, name) = match e {
            Expr::Ident(s) if self.find_local(self.text(*s)).is_none() && self.type_name(self.text(*s)).is_none() => (None, *s),
            Expr::Member { base, name, .. } => (Some(&**base), *name),
            _ => return,
        };
        let before = self.before(e.span());
        // (N45: `static int P => M;` gives what `M` is, and binds nothing.)
        let arrow = before.strip_suffix("=>").is_some_and(|b| !b.trim_end().ends_with(')')) && self.whole_body != Some(e.span().lo);
        if arrow || self.bound == Some(e.span().lo) || before.ends_with('&') {
            return;
        }
        let n = self.text(name);
        let (mems, t) = match on {
            None => match self.bare_members(n) {
                Some(m) => m,
                None => return,
            },
            Some(b) => match self.quietly(|c| c.expr(b, &Ty::Unknown)).ty {
                Ty::Meta(t) | Ty::Ptr(t) => (self.ix.members(&t, n).0, (*t).clone()),
                t => (self.ix.members(&t, n).0, t),
            },
        };
        let method = |m: &Mem<'a>| matches!(m.m, Member::Method { .. }) && self.ix.files[m.part.file].user;
        if mems.is_empty() || !mems.iter().all(method) {
            return;
        }
        let text = self.text(e.span());
        self.refuse(name, format!("`{}` has no field or property `{n}`, but a method: `{text}(…)` calls it, and `=> {text}` makes a delegate of it", self.ix.show(&t)));
    }

    /// What `e`, before a `.`, is. (In `a?.b.c` the `.c` is of `b` itself:
    /// where `a` is null, nothing after it is asked.)
    fn base_expr(&mut self, e: &'a Expr) -> Val {
        self.plain_tuple = matches!(e, Expr::Tuple { .. });
        let v = self.expr(e, &Ty::Unknown);
        self.settle(e, &v);
        // N45: `(1, "ab").1.Length`: what is in it lowering is told.
        if matches!(e, Expr::Tuple { .. })
            && let Ty::Tuple(parts) = &v.ty
            && parts.iter().all(|(_, t)| !t.is_unknown())
            && let Some(t) = self.written(&v.ty)
        {
            self.wrap(e.span(), format!("(({t})"), ")");
        }
        match v.ty {
            Ty::Nullable(t) if asks_null(e) => Val::of((*t).clone()),
            _ => v,
        }
    }

    /// The `.c` of `a?.b.c` is asked only where `a` is not null. Lowering
    /// asks each dot by itself.
    fn stays_null(&mut self, base: &Expr, name: Span, conditional: bool) {
        let before = self.before(name);
        if !conditional && self.quiet == 0 && asks_null(base) && before.ends_with('.') && !before.ends_with("..") {
            self.edit(before.len() as u32 - 1, "?".into());
        }
    }

    /// `a?.mN` of a value type is a `T?`.
    fn maybe_null(&self, e: &Expr, v: Val) -> Val {
        if !asks_null(e) {
            return v;
        }
        match &v.ty {
            Ty::Prim(_) | Ty::Tuple(_) => Val::of(Ty::Nullable(Rc::new(v.ty))),
            Ty::Named(i, _) if self.ix.decls[*i].is_value() => Val::of(Ty::Nullable(Rc::new(v.ty))),
            Ty::Named(i, _) if self.ix.decls[*i].is_ref() => v,
            Ty::Ptr(_) | Ty::Array(..) | Ty::Fn { .. } | Ty::Nullable(_) | Ty::Void | Ty::Event(_) => v,
            _ => Val::unknown(),
        }
    }

    /// Whether `e` is a name of methods or a namespace, or a word of the
    /// language: there is no type to find.
    fn names_no_value(&mut self, e: &'a Expr) -> bool {
        let no_data = |m: &[Mem<'a>]| !m.is_empty() && m.iter().all(|m| matches!(m.m, Member::Method { .. }));
        match e {
            Expr::Ident(s) => {
                let n = self.text(*s);
                matches!(n, "default" | "?" | "_" | "fallthrough" | "")
                    || match self.find_local(n) {
                        Some(l) => l.func.is_some(),
                        None => match self.bare_members(n) {
                            Some((m, _)) => no_data(&m),
                            None => !self.declares(e),
                        },
                    }
            }
            Expr::Member { base, name, .. } => {
                let t = match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                    Ty::Meta(t) | Ty::Ptr(t) => (*t).clone(),
                    Ty::Unknown => return self.names_no_value(base),
                    t => t,
                };
                let n = self.text(*name);
                matches!(t, Ty::Named(..)) && no_data(&self.ix.members(&t, n).0)
            }
            _ => false,
        }
    }

    fn typed(&mut self, e: &'a Expr, want: &Ty) -> Val {
        match e {
            Expr::Int(_) | Expr::Float(_) | Expr::Char(_) | Expr::Str(_) => self.literal(e, want),
            Expr::Bool(_) => Val::of(Ty::Prim(Prim::Bool)),
            Expr::Null(_) => Val::of(Ty::Null),
            Expr::Interp { .. } => self.interp(e, want),
            Expr::Ident(s) => self.name(*s),
            Expr::This(_) => self.this(),
            Expr::Base(at) => match self.base_of_extension(*at) {
                Some(t) => Val::of(t),
                None => match self.place.decl.and_then(|d| self.ix.base_class(d)) {
                    Some(t) => Val::of(t),
                    None => Val::unknown(),
                },
            },
            Expr::Paren { inner, .. } => self.expr(inner, want),
            Expr::Unary { op, operand, .. } => self.unary(*op, operand, want),
            Expr::PostInc { .. } | Expr::PostDec { .. } => self.stepped(e, want),
            Expr::Binary { op, lhs, rhs, .. } => {
                let v = self.binary(*op, lhs, rhs, want);
                // N43: `Show(n + 1)` of an `int? n`.
                if matches!(v.ty, Ty::Nullable(_))
                    && let Some(w) = self.written(&v.ty)
                {
                    self.wrap(e.span(), format!("{}{w}*/", super::NOTE), ")");
                }
                // N44: `double d = i32 * 2` is worked out as an `int32`.
                if matches!(want, Ty::Prim(p) if p.is_float()) {
                    self.settle(e, &v);
                }
                v
            }
            Expr::Assign { span, op, target, value } => self.assign(*span, *op, target, value),
            Expr::Ternary { .. } => self.choice(e, want),
            // `int[3](1, 2, 3)`, `int[?](1, 2)`
            Expr::Call { callee, args, .. }
                if let Expr::Index { base, args: size, .. } = &**callee
                    && let [size] = &size[..]
                    && matches!(&**base, Expr::Ident(_) | Expr::Generic { .. } | Expr::Tuple { .. })
                    && !matches!(&**base, Expr::Ident(n) if self.find_local(self.text(*n)).is_some())
                    && let Some(of) = self.type_expr(base) =>
            {
                for a in args {
                    if self.text(a.span()) != "?" {
                        self.want(a, &of);
                    }
                }
                let n = if self.text(size.span()) == "?" {
                    self.put(size.span(), args.len().to_string());
                    Some(args.len() as i128)
                } else {
                    self.const_int(size)
                };
                Val::of(Ty::Sized(Rc::new(of), n.and_then(|n| n.try_into().ok())))
            }
            Expr::Call { callee, args, .. } if matches!(&**callee, Expr::Ident(s) if self.text(*s) == "~") => self.lambda_end(args, want),
            Expr::Call { callee, args, span } => {
                let v = self.call(*span, callee, args, want);
                self.maybe_null(e, v)
            }
            Expr::MixinCall { .. } => self.mixin_call(e, want),
            Expr::Index { base, args, .. } => {
                let v = self.index(base, args);
                self.maybe_null(e, v)
            }
            Expr::Member { base, name, conditional, .. } => {
                let b = self.base_expr(base);
                // N43: `=> sEvent.Invoke` is `=> sEvent`.
                if matches!(b.ty, Ty::Event(_)) && self.text(*name) == "Invoke" {
                    self.put(Span { lo: base.span().hi, ..*name }, String::new());
                    return Val::unknown();
                }
                if let Some(v) = self.split_field(e, base, *name, &b.ty) {
                    return v;
                }
                self.stays_null(base, *name, *conditional);
                self.own_not_type(base, &b.ty, self.text(*name));
                self.note(base, &b.ty);
                let v = self.member_of(&b, *name, base);
                if let (Ty::Meta(t), Ty::Named(i, _)) = (&b.ty, &v.ty)
                    && **t == v.ty
                    && self.ix.is_case(*i, self.text(*name))
                {
                    self.wants_payload(*name, &v.ty);
                }
                self.maybe_null(e, v)
            }
            Expr::DotIdent { name, span } => {
                self.say_enum(*span, *name, want);
                self.dot(*name, want)
            }
            // (N45: of a size no character and no enum is made.)
            Expr::OffsetOf { .. } | Expr::SizeOf { .. } | Expr::Prefix { kw: PrefixKw::Sizeof | PrefixKw::Alignof | PrefixKw::Strideof, .. }
                if matches!(want, Ty::Prim(p) if p.is_char()) || matches!(want, Ty::Named(..)) || matches!(want, Ty::Nullable(t) if !matches!(&**t, Ty::Prim(p) if p.is_int() && !p.is_char())) =>
            {
                Val::of(Ty::Prim(Prim::Int))
            }
            Expr::Prefix { kw, operand, qualifier, .. } => {
                self.saw_qualifier(*qualifier);
                let v = self.prefix(*kw, operand, want);
                self.fill(e.span(), operand, &v.ty);
                if let (PrefixKw::New, Some(q)) = (kw, qualifier) {
                    self.mixin_alloc(*q, operand, &v.ty);
                }
                v
            }
            Expr::Generic { base, .. } => match self.type_expr(e) {
                Some(t) => Val::of(Ty::Meta(Rc::new(t))),
                None => {
                    // (`Util.Twice<int>` may be a method.)
                    if matches!(&**base, Expr::Ident(_)) {
                        self.no_made_type(e);
                    }
                    Val::unknown()
                }
            },
            Expr::Cast { .. } => self.cast(e, want),
            Expr::CondDecl { .. } => self.cond_decl(e, want),
            Expr::OffsetOf { ty, field, .. } => {
                if self.ix.log.is_some() {
                    let v = Val::of(self.ix.ty(ty, &self.place));
                    self.caret_member(&v, e, *field);
                    self.saw_after_dot(&v, e, *field);
                }
                Val { constant: true, ..Val::of(Ty::Prim(Prim::Int)) }
            }
            Expr::SizeOf { ty, .. } => {
                if self.decltype(ty).is_none() {
                    self.known_type(ty);
                }
                Val { constant: true, ..Val::of(Ty::Prim(Prim::Int)) }
            }
            Expr::TypeOf { ty, .. } => {
                if self.decltype(ty).is_none() {
                    self.known_type(ty);
                }
                Val::of(self.ix.corlib_ty("Type"))
            }
            Expr::Block { .. } => self.block_value(e, want),
            Expr::Tuple { .. } => self.tuple_value(e, want),
            Expr::Initializer { base, entries, .. } => self.initializer(base, entries, want),
            Expr::Lambda { params, body, span } => {
                // (`=> M` is no call, but the method itself.)
                if self.text(*span).starts_with("=>")
                    && let Stmt::Expr { expr, .. } = &**body
                {
                    self.bound = Some(expr.span().lo);
                }
                if self.quiet == 0 && !matches!(want, Ty::Fn { .. }) && self.no_lambda(e, want) {
                    self.refuse(*span, format!("a lambda cannot be a `{}`", self.ix.show(want)));
                    return Val::unknown();
                }
                self.lambda(params, body, want)
            }
            Expr::Named { value, .. } => self.expr(value, want),
            Expr::Error(_) => Val::unknown(),
        }
    }

    /// N43: `l[i].mA` and `l.Data.mA` of a `SplitList<S>`, where `mA` is a
    /// field of the `S`: its place in the list, and the span of all of them.
    #[inline(never)]
    fn split_field(&mut self, e: &'a Expr, base: &Expr, name: Span, of: &Ty) -> Option<Val> {
        let Ty::Named(i, args) = of else { return None };
        let (d, [s @ Ty::Named(..)]) = (&self.ix.decls[*i], &args[..]) else { return None };
        if !matches!(d.name, "SplitListEntry" | "SplitListColumns") || self.ix.files[d.file].user {
            return None;
        }
        let n = self.text(name);
        if !self.ix.members(of, n).0.is_empty() {
            return None;
        }
        let m = self.ix.members(s, n).0.into_iter().find(|m| matches!(m.m, Member::Field { modifiers, .. } if !has(modifiers, Modifier::Static) && !has(modifiers, Modifier::Const)))?;
        let t = self.member_ty(&m);
        let (way, s) = (d.name, self.written(s)?);
        let f = self.written(&t)?;
        let end = Span { lo: base.span().hi, ..e.span() };
        if way == "SplitListEntry" {
            self.wrap(Span { hi: end.lo, ..e.span() }, format!("(*({f}*)("), "");
            self.put(end, format!(").__At(offsetof({s}, {n}), strideof({f})))"));
            return Some(Val::of(t));
        }
        self.wrap(Span { hi: end.lo, ..e.span() }, format!("SplitColumns.Of<{f}>("), "");
        self.put(end, format!(".__Column(offsetof({s}, {n})))"));
        Some(Val::of(self.ix.corlib("Span").map_or(Ty::Unknown, |i| self.ix.named(i, vec![t]))))
    }

    /// A number, a character or a text.
    #[inline(never)]
    /// N43: `4U` is a `uint`, `4L` an `int64`, `4UL` a `uint64`, `2f` a
    /// `float` and `2d` a `double`; and any whole one is of the type wanted
    /// that holds it.
    fn suffixed(&mut self, s: Span, t: &str, want: &Ty) -> Val {
        let n = t.trim_end_matches(['u', 'U', 'l', 'L']);
        let end = &t[n.len()..];
        if end.is_empty() {
            return Val::of(Ty::Prim(if t.ends_with(['f', 'F']) { Prim::F32 } else { Prim::F64 }));
        }
        let k = crate::lower::parse_int(n);
        let p = match end.to_ascii_uppercase().as_str() {
            "U" => Prim::UInt,
            "L" if k <= i64::MAX as i128 => Prim::I64,
            "L" | "UL" | "LU" => Prim::U64,
            _ => return Val::unknown(),
        };
        if end.contains('l') {
            self.refuse(s, format!("`{t}` is written with a large `L`: `{}`", t.replace('l', "L")));
        } else if k > if p == Prim::UInt { u32::MAX as i128 } else if end == "L" { i64::MAX as i128 + 1 } else { u64::MAX as i128 } {
            let of = if p == Prim::UInt { "32 bits, which is what `U` takes: write `UL`" } else { "64 bits" };
            self.refuse(s, format!("the value `{t}` does not fit in {of}"));
        }
        let ty = match want {
            Ty::Prim(w) if w.is_int() && w.holds(k) => want.clone(),
            // (Lowering reads no suffix.)
            _ => {
                self.put(s, format!("(({}){n})", self.ix.show(&Ty::Prim(p))));
                Ty::Prim(p)
            }
        };
        Val { ty, k: Some(k), constant: false, untyped: false, lit: false }
    }

    fn literal(&mut self, e: &'a Expr, want: &Ty) -> Val {
        match e {
            Expr::Int(s) => {
                let t = self.text(*s);
                let hex = t.starts_with("0x") || t.starts_with("0X");
                let typed = t.ends_with(['u', 'U', 'l', 'L']) || !hex && t.ends_with(['f', 'F', 'd', 'D']);
                if typed {
                    return self.suffixed(*s, t, want);
                }
                let k = crate::lower::parse_int(t);
                let digits = t.trim_start_matches("0x").trim_start_matches("0X").trim_start_matches("0b").trim_start_matches("0o");
                if !digits.starts_with(|c: char| c.is_ascii_hexdigit() || c == '_' || c == '\'') || hex && !digits.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, '_' | '\'')) {
                    self.refuse(*s, format!("`{t}` is no number"));
                } else if k > u64::MAX as i128 || k == 0 && digits.contains(|c: char| c.is_ascii_hexdigit() && c != '0') {
                    self.refuse(*s, format!("the value {t} does not fit in any whole number"));
                }
                // Sixteen hexadecimal digits are of 64 bits; another number
                // takes the type it is used as.
                let wide = hex && t.chars().filter(char::is_ascii_hexdigit).count() > 16;
                let ty = Ty::Prim(if k > i64::MAX as i128 { Prim::U64 } else { Prim::Int });
                Val { ty, k: Some(k), constant: false, untyped: !wide, lit: false }
            }
            Expr::Float(s) => {
                let t = self.text(*s);
                Val::of(Ty::Prim(if t.ends_with(['f', 'F']) { Prim::F32 } else { Prim::F64 }))
            }
            Expr::Char(s) => {
                if long_char(self.text(*s)) {
                    self.refuse(*s, "too many characters in a character literal".to_string());
                }
                let n = crate::lower::decode_char_literal(self.text(*s));
                if let Some(e) = self.text(*s).strip_prefix("'\\")
                    && newbf_lexer::text::escape_value(e).is_none()
                    // (Half of a UTF-16 pair: a `char16`.)
                    && newbf_lexer::text::surrogate(e).is_none()
                {
                    self.no_escape(*s, e);
                }
                // (N43: `'\x80'` is of 8 bits, as upstream.)
                let byte = self.text(*s).starts_with("'\\x");
                if byte {
                    return Val { constant: true, ..Val::of(Ty::Prim(Prim::C8)) };
                }
                let p = if n < 0x80 {
                    Prim::C8
                } else if crate::lower::is_char16(n) {
                    Prim::C16
                } else {
                    Prim::C32
                };
                if let Ty::Prim(to @ (Prim::C8 | Prim::C16)) = want
                    && (p == Prim::C32 && n >= 0x8000 || *to == Prim::C8 && n >= 0x80)
                {
                    self.refuse(*s, format!("the character {} does not fit in `{}`", self.text(*s), to.name()));
                    return Val::unknown();
                }
                Val { constant: true, ..Val::of(Ty::Prim(p)) }
            }
            Expr::Str(s) => {
                self.escapes(*s);
                Val { lit: true, ..Val::of(self.ix.corlib_ty("String")) }
            }
            _ => Val::unknown(),
        }
    }

    /// `a++` and `a--`.
    #[inline(never)]
    fn stepped(&mut self, e: &'a Expr, _want: &Ty) -> Val {
        let (Expr::PostInc { operand, .. } | Expr::PostDec { operand, .. }) = e else { return Val::unknown() };
            let v = self.expr(operand, &Ty::Unknown);
            if asks_null(operand) {
                // (As `a?.mN += 1`, which lowering does where `a` is not null.)
                let op = if matches!(e, Expr::PostInc { .. }) { " += 1" } else { " -= 1" };
                self.put(Span { lo: operand.span().hi, ..e.span() }, op.into());
            }
            self.modify(operand);
            let op = if matches!(e, Expr::PostInc { .. }) { "++" } else { "--" };
            self.unary_for(op, &v.ty, operand.span());
            if let Some((of, call, ..)) = self.ix.enum_operator(op, &[&v.ty])
                && let Some(of) = self.written(&of)
            {
                // (The place is written twice.)
                if self.text(operand.span()).contains(['(', '=']) || self.text(operand.span()).contains("++") || self.text(operand.span()).contains("--") {
                    self.refuse(e.span(), format!("NewBF takes the enum's own `{op}` only after a plain place: put what it calls or changes in a variable first"));
                    return Val::of(v.ty);
                }
                let before = self.before(e.span());
                if !(before.is_empty() || before.ends_with([';', '{', '}', ')', ':']) || before.ends_with("else")) {
                    // Its value is what the variable was.
                    let (Some(t), text) = (self.written(&v.ty), self.text(operand.span())) else { return v };
                    self.wrap(e.span(), format!("Internal.PutAfter<{t}>(ref "), "");
                    self.put(Span { lo: operand.span().hi, ..e.span() }, format!(", {of}.{call}({text}))"));
                    return Val::of(v.ty);
                }
                let text = self.text(operand.span());
                self.edit(e.span().lo, format!("{text} = {of}.{call}("));
                self.put(Span { lo: operand.span().hi, ..e.span() }, ")".into());
            }
            Val::of(v.ty)
    }

    /// `c ? a : b`
    #[inline(never)]
    fn choice(&mut self, e: &'a Expr, want: &Ty) -> Val {
        let Expr::Ternary { cond, then, els, .. } = e else { return Val::unknown() };
            let n = self.locals.len();
            self.cond(cond);
            self.note_lambda(then, want);
            self.note_lambda(els, want);
            let tuple = |e: &Expr| want.is_unknown() && matches!(crate::lower::strip_parens(e), Expr::Tuple { .. });
            self.plain_tuple = tuple(then);
            let mut a = self.expr(then, want);
            self.plain_tuple = tuple(els);
            // (N42: `b ? a : .Case`, where nothing says what is wanted.)
            let dotted = |e: &Expr| match e {
                Expr::DotIdent { name, .. } => Some(*name),
                Expr::Call { callee, .. } => match &**callee {
                    Expr::DotIdent { name, .. } => Some(*name),
                    _ => None,
                },
                _ => None,
            };
            let dot = |e: &Expr, v: &Val| want.is_unknown() && dotted(e).is_some() && !v.ty.is_unknown();
            let b = if dot(els, &a) { self.expr(els, &a.ty.clone()) } else { self.expr(els, want) };
            if dot(then, &b) {
                a = self.expr(then, &b.ty.clone());
            }
            // (N43: lowering takes `.Err` for a case of what is wanted.)
            for (e, o) in [(then, &b), (els, &a)] {
                if dot(e, o)
                    && matches!(o.ty, Ty::Named(..))
                    && let Some(name) = dotted(e)
                    && let Some(t) = self.written(&o.ty)
                {
                    self.edit(name.lo - 1, t);
                }
            }
            self.locals.truncate(n);
            if !matches!(want, Ty::Ptr(_)) {
                self.text_choice(then, &a);
                self.text_choice(els, &b);
            }
            let is_default = |c: &Self, e: &Expr| matches!(e, Expr::Ident(s) if c.text(*s) == "default");
            // N45: each is to be what is wanted, as far as it can; one that can
            // not, nor is as the other, is what the whole is taken for.
            let wanted = !want.is_unknown() && !want.is_open() && !matches!(want, Ty::Void | Ty::Param(_));
            if wanted {
                for (e, v, o) in [(then, &a, &b), (els, &b, &a)] {
                    if !is_default(self, e)
                        && (!v.ty.is_unknown() || v.ty == Ty::Null)
                        && self.ix.converts(v, want, None) == Tri::No
                        && (o.ty.is_unknown() || o.ty == Ty::Null || is_default(self, if std::ptr::eq(e, then) { els } else { then }) || self.ix.converts(v, &o.ty, None) == Tri::No || self.ix.converts(o, want, None) == Tri::No)
                    {
                        return Val { k: None, lit: false, ..v.clone() };
                    }
                }
                let object = matches!(want, Ty::Named(i, _) if !self.ix.is_typed_prim(*i) && !self.ix.is_corlib(want, "String") && !self.ix.decls[*i].is(TypeKind::Enum));
                let mut made = false;
                let same = a.ty == b.ty && !is_default(self, then) && !is_default(self, els);
                for (e, v) in [(then, &a), (els, &b)] {
                    self.chars_of(v, want, e.span());
                    if object && !same && v.ty != *want && v.ty != Ty::Null && (!v.ty.is_unknown() || matches!(v.ty, Ty::Tuple(_))) && !is_default(self, e)
                        && match self.ix.converts(v, want, None) {
                            Tri::Yes => true,
                            Tri::Maybe => ["Object", "Span", "StringView"].iter().any(|n| self.ix.is_corlib(want, n)) && !matches!(v.ty, Ty::Ptr(_) | Ty::Fn { .. }),
                            Tri::No => false,
                        }
                        && let Some(t) = self.written(want)
                    {
                        if self.ix.is_corlib(want, "Object") {
                            self.name_it(e, &v.ty);
                        }
                        self.wrap(e.span(), format!("(({t})("), "))");
                        made = true;
                    }
                }
                // `b ? null : span`
                for (e, v) in [(then, &a), (els, &b)] {
                    if v.ty == Ty::Null && ["Span", "StringView"].iter().any(|n| self.ix.is_corlib(want, n)) && let Some(t) = self.written(want) {
                        self.put(e.span(), format!("default({t})"));
                        made = true;
                    }
                }
                if made {
                    for e in [then, els] {
                        if is_default(self, e) && let Some(t) = self.written(want) {
                            self.edit(e.span().hi, format!("({t})"));
                        }
                    }
                    return Val::of(want.clone());
                }
            }
            // `b ? default : x`
            for (e, v) in [(then, &b), (els, &a)] {
                if let Expr::Ident(s) = &**e
                    && self.text(*s) == "default"
                    && (wanted || !v.untyped && !matches!(v.ty, Ty::Nullable(_)))
                    && let Some(t) = self.written(if wanted { want } else { &v.ty })
                {
                    self.edit(s.hi, format!("({t})"));
                    return if wanted { Val::of(want.clone()) } else { v.clone() };
                }
            }
            if wanted && a.ty != b.ty && [&a, &b].iter().all(|v| v.ty != Ty::Null && !v.ty.is_unknown() && !matches!(v.ty, Ty::Named(..)) && self.ix.converts(v, want, None) == Tri::Yes) && matches!(want, Ty::Prim(_)) {
                return Val::of(want.clone());
            }
            // N42: `b ? vec : 0`, where the struct is made of a number by
            // an operator of its own (as upstream, the second to the first
            // before the first to the second).
            let own = |c: &Self, t: &Ty| matches!(t, Ty::Named(i, _) if !c.ix.decls[*i].is_ref() && !c.ix.is_typed_prim(*i));
            if a.ty != b.ty && !a.ty.is_unknown() && !b.ty.is_unknown() {
                for (e, v, to) in [(els, &b, &a), (then, &a, &b)] {
                    if (want.is_unknown() || *want == to.ty) && own(self, &to.ty) && self.ix.converts(v, &to.ty, None) == Tri::Yes && let Some(t) = self.written(&to.ty) {
                        self.wrap(e.span(), format!("(({t})("), "))");
                        return Val::of(to.ty.clone());
                    }
                }
            }
            // (N43: and an enum.)
            let mut made = None;
            for (e, v, o) in [(els, &b, &a), (then, &a, &b)] {
                let to = if self.ix.own_enum(want) { want } else { &o.ty };
                if let Some(by) = self.enum_made(v, to, false) {
                    self.wrap(e.span(), format!("{by}("), ")");
                    made = Some(to.clone());
                }
            }
            if let Some(t) = made {
                return Val::of(t);
            }
            self.no_common("?:", cond.span(), &a, &b, want);
            let (x, y) = (a.ty.clone(), b.ty.clone());
            // N44: the second as the first, or the first as the second.
            let takes = |t: &Ty| matches!(t, Ty::Prim(_) | Ty::Nullable(_) | Ty::Tuple(_)) || self.is_class(t);
            let met = (takes(&x) && takes(&y)).then(|| match () {
                _ if self.ix.converts(&b, &x, None) == Tri::Yes => Some(x),
                _ if self.ix.converts(&a, &y, None) == Tri::Yes => Some(y),
                _ => None,
            });
            let v = self.join(a, b);
            match met.flatten() {
                Some(t) if v.ty.is_unknown() => Val::of(t),
                _ => v,
            }
    }

    /// N43: `b ? "a" : "b"` inside another choice, or added to: lowering has
    /// its characters where nothing asks for a `String`.
    fn text_choice(&mut self, e: &'a Expr, v: &Val) {
        if matches!(crate::lower::strip_parens(e), Expr::Ternary { .. }) && gives_literal(e) && self.ix.is_corlib(&v.ty, "String") {
            self.wrap(e.span(), "((String)(".into(), "))");
        }
    }

    /// `M!(…)`
    #[inline(never)]
    fn mixin_call(&mut self, e: &'a Expr, _want: &Ty) -> Val {
        let Expr::MixinCall { callee, args, span, type_args, .. } = e else { return Val::unknown() };
            self.callee_parts(callee);
            // (`M!(int n)` declares `n`: what it is comes after.)
            let given = |c: &mut Self, a| {
                if c.mixin_declares(a).is_some() {
                    return Val::unknown();
                }
                c.plain_tuple = matches!(a, Expr::Tuple { .. });
                c.expr(a, &Ty::Unknown)
            };
            let vals: Vec<Val> = args.iter().map(|a| given(self, a)).collect();
            // (N43: an array that is an element or a loop's variable: lowering
            // does not see there what it is of.)
            for (a, v) in args.iter().zip(&vals) {
                if self.quiet == 0
                    && matches!(v.ty, Ty::Array(..))
                    && (matches!(a, Expr::Index { .. } | Expr::Member { .. } | Expr::Call { .. }) || matches!(a, Expr::Ident(s) if self.find_local(self.text(*s)).is_some_and(|l| !l.declared && l.kind != LocalKind::Param)))
                    && let Some(t) = self.written(&v.ty)
                {
                    self.wrap(a.span(), format!("{}{t}*/", super::NOTE), ")");
                }
            }
            if let (Expr::Ident(n), [v]) = (&**callee, &vals[..])
                && self.text(*n) == "Try"
                && self.bare_members("Try").is_none_or(|(m, _)| m.iter().all(|m| !self.ix.files[m.part.file].user))
            {
                let t = self.ix.show(&v.ty);
                let result = |c: &Self, t: &Ty| c.ix.is_corlib(t, "Result");
                if matches!(v.ty, Ty::Prim(_) | Ty::Ptr(_) | Ty::Array(..) | Ty::Tuple(_) | Ty::Void) {
                    self.say(args[0].span(), format!("`Try!` wants a `Result`, and `{t}` is none"), true);
                } else if let Some(ret) = self.method.ret.clone().filter(|r| !r.is_unknown() && !r.is_open() && !result(self, r) && result(self, &v.ty)) {
                    let ret = self.ix.show(&ret);
                    self.say(args[0].span(), format!("`Try!` returns the error from this method, and it returns `{ret}`: it must return a `Result`"), true);
                }
            }
            let v = self.mixin_gives(callee, type_args, args, &vals, span.hi);
            self.saw_else(callee, args);
            v
    }

    /// `(T)a`
    #[inline(never)]
    fn cast(&mut self, e: &'a Expr, want: &Ty) -> Val {
        let Expr::Cast { ty, operand, span } = e else { return Val::unknown() };
            // (`(.)=> M`, `(function int(int))=> M`.)
            let inner = crate::lower::strip_parens(operand);
            if self.before(inner.span()).ends_with("=>") && matches!(self.ix.ty(ty, &self.place), Ty::Fn { .. } | Ty::Unknown) {
                self.bound = Some(inner.span().lo);
                let t = match self.ix.ty(ty, &self.place) {
                    Ty::Unknown => want.clone(),
                    t => t,
                };
                self.same_shape(inner, &t);
            }
            // (N44: what is worked out there is worked out as what it becomes.)
            let to = match inner {
                Expr::Binary { .. } | Expr::Unary { .. } | Expr::Ternary { .. } => match self.ix.ty(ty, &self.place) {
                    t @ Ty::Prim(p) if p.is_int() || p.is_float() => t,
                    _ => Ty::Unknown,
                },
                _ => Ty::Unknown,
            };
            let v = self.expr(operand, &to);
            self.known_type(ty);
            // `(.)x`: as what is wanted.
            let t = match self.ix.resolve(ty, &self.place) {
                Found::Ty(t) => t,
                // N45: as what is wanted, where that is known.
                _ if self.text(ty.span()) == "." && !want.is_unknown() && !v.ty.is_unknown() => want.clone(),
                _ => return Val { constant: true, ..Val::unknown() },
            };
            if self.quiet == 0 && self.ix.casts(&v, &t) == Tri::No {
                let (from, to) = (self.ix.show(&v.ty), self.ix.show(&t));
                self.refuse(*span, format!("cannot cast `{from}` to `{to}`"));
            }
            if !matches!(v.ty, Ty::Prim(p) if p != Prim::Bool && !p.is_float())
                && let Some(by) = self.enum_made(&v, &t, true)
            {
                self.wrap(operand.span(), format!("({by}("), "))");
            }
            self.chars_of(&v, &t, operand.span());
            // (It would be read as an object.)
            if let Ty::Ptr(of) = &t
                && **of != Ty::Void
                && self.ix.is_corlib(&v.ty, "Object")
                && self.quiet == 0
                && let Some(w) = self.written(of)
            {
                self.wrap(operand.span(), format!("__NewBFPtr<{w}>.In("), ")");
            }
            if matches!(v.ty, Ty::Array(..)) && self.ix.is_corlib(&t, "Object") {
                self.refuse(*span, "NewBF cannot box a pointer or an array into an `Object`".into());
            }
            let number = matches!(&t, Ty::Prim(_));
            let k = match &t {
                Ty::Prim(p) if p.is_int() => v.k.filter(|n| p.holds(*n)),
                _ => None,
            };
            Val { constant: number && k.is_none() && (v.constant || v.k.is_some()), k, ..Val::of(t) }
    }

    /// `let v = maybe` in a condition
    #[inline(never)]
    fn cond_decl(&mut self, e: &'a Expr, _want: &Ty) -> Val {
        let Expr::CondDecl { ty, name, init, .. } = e else { return Val::unknown() };
            let want = ty.as_ref().map_or(Ty::Unknown, |t| {
                self.known_type(t);
                self.ix.ty(t, &self.place)
            });
            let v = self.expr(init, &Ty::Unknown);
            let inner = match v.ty {
                Ty::Nullable(t) => (*t).clone(),
                t @ Ty::Named(..) if self.is_class(&t) => t,
                _ => Ty::Unknown,
            };
            let kind = if self.after_word(*name, "let") { LocalKind::Let } else { LocalKind::Var };
            self.bind(self.text(*name), Val::of(if ty.is_some() { want } else { inner }), kind);
            Val::of(Ty::Prim(Prim::Bool))
    }

    /// N47: writes out the `(.)` of `(.)x`, or of the parts of `(.)x + 2`,
    /// where lowering does not know what is wanted.
    fn tell_casts(&mut self, e: &Expr, want: &Ty) {
        match crate::lower::strip_parens(e) {
            // (`case (.)default` says itself what it is.)
            Expr::Cast { ty, operand, .. } if self.text(ty.span()) == "." && !want.is_open() && self.text(operand.span()) != "default" => {
                if let Some(t) = self.written(want) {
                    self.put(ty.span(), t);
                }
            }
            Expr::Binary { op, lhs, rhs, .. } if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor) => {
                self.tell_casts(lhs, want);
                self.tell_casts(rhs, want);
            }
            Expr::Ternary { then, els, .. } => {
                self.tell_casts(then, want);
                self.tell_casts(els, want);
            }
            _ => {}
        }
    }

    /// `{ …; v }`
    #[inline(never)]
    fn block_value(&mut self, e: &'a Expr, want: &Ty) -> Val {
        let Expr::Block { stmts, value, span } = e else { return Val::unknown() };
            let n = self.locals.len();
            // `[IgnoreErrors(true)] { …; true }` is `false` where the block
            // has a mistake.
            let head = self.text(*span);
            let head = if head.starts_with('[') { &head[..head.find(']').unwrap_or(0)] } else { "" };
            let ignored = head.contains("IgnoreErrors");
            if ignored && head.contains("true") && self.quiet == 0 {
                let (out, edits) = (self.out.len(), self.edits.len());
                let seen = self.seen.clone();
                for s in stmts {
                    self.stmt(s);
                }
                let v = value.as_ref().map_or_else(Val::unknown, |v| self.expr(v, want));
                if self.out[out..].iter().any(|r| !r.unsure) {
                    self.out.truncate(out);
                    self.fault = None;
                    self.locals.iter_mut().for_each(|l| l.fault = l.fault.filter(|&f| f < out));
                    self.edits.truncate(edits);
                    self.twin_edits.retain(|t| t.0.end <= edits);
                    self.seen = seen;
                    self.put(*span, "false".into());
                }
                self.locals.truncate(n);
                return Val::of(v.ty);
            }
            self.quiet += ignored as u32;
            for s in stmts {
                self.stmt(s);
            }
            let mut v = value.as_ref().map_or_else(Val::unknown, |v| if want.is_unknown() || matches!(**v, Expr::Prefix { kw: PrefixKw::Ref, .. }) { self.expr(v, want) } else { self.want(v, want) });
            if v.ty == Ty::Null && matches!(want, Ty::Nullable(_)) && let (Some(e), Some(t)) = (value, self.written(want)) {
                self.put(e.span(), format!("default({t})"));
                v = Val::of(want.clone());
            }
            self.quiet -= ignored as u32;
            self.locals.truncate(n);
            Val::of(v.ty)
    }

    /// `(a, b)`
    #[inline(never)]
    fn tuple_value(&mut self, e: &'a Expr, want: &Ty) -> Val {
        let Expr::Tuple { elems, .. } = e else { return Val::unknown() };
            // (N45: `return (1, 2);` of a `Result<(int, int)>` or a `(int, int)?`.)
            let inner = match want {
                Ty::Nullable(t) => t,
                Ty::Named(_, a) if a.len() >= 1 && self.ix.is_corlib(want, "Result") => &a[0],
                t => t,
            };
            let wants = match inner {
                Ty::Tuple(t) if t.len() == elems.len() => Some(t.clone()),
                _ => None,
            };
            let plain = std::mem::take(&mut self.plain_tuple);
            let mut tys = Vec::new();
            for (i, e) in elems.iter().enumerate() {
                self.plain_tuple = plain && matches!(e, Expr::Tuple { .. });
                let (name, e) = match e {
                    Expr::Named { name, value, .. } => {
                        self.saw_part(*name);
                        (Some(Rc::from(self.text(*name))), &**value)
                    }
                    e => (None, e),
                };
                let w = wants.as_ref().map_or(Ty::Unknown, |w| w[i].1.clone());
                self.note_lambda(e, &w);
                let v = self.expr(e, &w);
                if !w.is_unknown() {
                    self.check(&v, &w, e.span());
                    self.as_object(e, &v, &w);
                }
                // (A constant takes the type it is used as.)
                tys.push((name, if (v.untyped || v.lit) && !plain { Ty::Unknown } else { v.ty }));
            }
            Val::of(Ty::Tuple(tys.into()))
    }

    /// `$"…{a}…"`
    #[inline(never)]
    fn interp(&mut self, e: &'a Expr, _want: &Ty) -> Val {
        let Expr::Interp { parts, .. } = e else { return Val::unknown() };
        let plain = !self.text(e.span()).get(..3).is_some_and(|t| t.contains('@'));
        let mut from = e.span().lo;
        for p in parts {
            if let InterpPart::Hole(h) = p
                && plain
            {
                self.escapes(Span { lo: from, hi: h.span().lo, ..e.span() });
                from = h.span().hi;
            }
        }
        if plain {
            self.escapes(Span { lo: from, ..e.span() });
        }
            for p in parts {
                if let InterpPart::Hole(h) = p {
                    let v = self.expr(h, &Ty::Unknown);
                    match &v.ty {
                        Ty::Ptr(of) => self.show_ptr(h, &of.clone()),
                        t => self.name_it(h, t),
                    }
                }
            }
            Val::of(self.ix.corlib_ty("String"))
    }

    pub fn is_class(&self, t: &Ty) -> bool {
        matches!(t, Ty::Named(i, _) if self.ix.decls[*i].is_ref())
    }

    fn join(&self, a: Val, b: Val) -> Val {
        if a.ty == b.ty {
            return Val { constant: a.constant || b.constant || a.k.is_some() && b.k.is_some(), untyped: a.untyped && b.untyped, lit: a.lit && b.lit, ..Val::of(a.ty) };
        }
        match (&a.ty, &b.ty) {
            (Ty::Null, t) if self.is_class(t) || matches!(t, Ty::Array(..) | Ty::Ptr(_)) => Val::of(t.clone()),
            (t, Ty::Null) if self.is_class(t) || matches!(t, Ty::Array(..) | Ty::Ptr(_)) => Val::of(t.clone()),
            (Ty::Prim(x), Ty::Prim(y)) if x.is_int() && y.is_int() => {
                if a.untyped && a.k.is_some_and(|k| y.holds(k)) {
                    Val::of(b.ty)
                } else if b.untyped && b.k.is_some_and(|k| x.holds(k)) {
                    Val::of(a.ty)
                } else {
                    Val::unknown()
                }
            }
            _ => Val::unknown(),
        }
    }

    pub fn this(&self) -> Val {
        let Some(id) = self.place.decl else { return Val::unknown() };
        let args: Vec<Ty> = self.ix.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
        // `this` in an extension of `int` is the number.
        if self.ix.decls[id].name.starts_with(|c: char| c.is_uppercase())
            && !self.ix.files[self.ix.decls[id].file].user
            && self.ix.decls[id].is(TypeKind::Struct)
        {
            return Val::unknown();
        }
        Val::of(self.ix.named(id, args))
    }

    /// Say so where no `sym` takes a `t`.
    fn unary_for(&mut self, sym: &str, t: &Ty, at: Span) {
        if self.quiet == 0 && self.ix.no_unary(sym, t) {
            let t = self.ix.show(t);
            self.refuse(at, format!("no `{sym}` takes `{t}`"));
        }
    }

    fn unary(&mut self, op: UnOp, operand: &'a Expr, want: &Ty) -> Val {
        match op {
            UnOp::Not => {
                let v = self.expr(operand, &Ty::Prim(Prim::Bool));
                if let Some(v) = self.enum_unary("!", operand, &v.ty) {
                    return v;
                }
                let own = matches!(&v.ty, Ty::Named(..)) && !self.ix.methods(&v.ty, "operator!").is_empty();
                if own {
                    return Val::unknown();
                }
                self.check(&v, &Ty::Prim(Prim::Bool), operand.span());
                Val::of(Ty::Prim(Prim::Bool))
            }
            UnOp::Deref => {
                let v = self.expr(operand, &Ty::Unknown);
                self.note(operand, &v.ty);
                match v.ty {
                    Ty::Ptr(t) => Val::of((*t).clone()),
                    t @ (Ty::Prim(_) | Ty::Array(..) | Ty::Tuple(_)) => {
                        let t = self.ix.show(&t);
                        self.refuse(operand.span(), format!("`{}` is `{t}`, and no pointer", self.text(operand.span())));
                        Val::unknown()
                    }
                    _ => Val::unknown(),
                }
            }
            UnOp::AddrOf => {
                let v = self.expr(operand, &Ty::Unknown);
                if v.ty.is_unknown() && !matches!(v.ty, Ty::Param(_)) || matches!(v.ty, Ty::Fn { .. }) { Val::unknown() } else { Val::of(Ty::Ptr(Rc::new(v.ty))) }
            }
            UnOp::FromEnd => {
                self.expr(operand, &Ty::Unknown);
                Val::of(self.ix.corlib_ty("Index"))
            }
            UnOp::PreInc | UnOp::PreDec => {
                let v = self.expr(operand, &Ty::Unknown);
                if asks_null(operand) {
                    let at = self.before(operand.span()).len() as u32;
                    self.put(Span { lo: at - 2, hi: at, ..operand.span() }, String::new());
                    self.edit(operand.span().hi, if op == UnOp::PreInc { " += 1" } else { " -= 1" }.into());
                }
                self.modify(operand);
                if let Some((of, op, gives, _)) = self.ix.enum_operator(if op == UnOp::PreInc { "++" } else { "--" }, &[&v.ty])
                    && let Some(of) = self.written(&of)
                {
                    let at = self.before(operand.span()).len() as u32;
                    let text = self.text(operand.span());
                    self.put(Span { lo: at - 2, hi: at, ..operand.span() }, format!("({text} = {of}.{op}("));
                    self.edit(operand.span().hi, "))".into());
                    return Val::of(gives);
                }
                self.unary_for(if op == UnOp::PreInc { "++" } else { "--" }, &v.ty, operand.span());
                Val::of(v.ty)
            }
            UnOp::Neg | UnOp::Pos | UnOp::BitNot => {
                let v = self.expr(operand, want);
                if !matches!(want, Ty::Prim(_)) {
                    self.settle(operand, &v);
                }
                let Ty::Prim(p) = v.ty else {
                    let plain = op != UnOp::Neg && matches!(&v.ty, Ty::Named(i, _) if self.ix.is_typed_prim(*i));
                    let sym = match op {
                        UnOp::Neg => "-",
                        UnOp::Pos => "+",
                        _ => "~",
                    };
                    if let Ty::Nullable(_) = &v.ty {
                        let m = format!("no `{sym}` takes `{}`: ask for its `.Value`, or give another with `??`", self.ix.show(&v.ty));
                        self.refuse(operand.span(), m);
                        return Val::unknown();
                    }
                    if let Some(v) = self.enum_unary(sym, operand, &v.ty) {
                        return v;
                    }
                    self.unary_for(sym, &v.ty, operand.span());
                    return if plain {
                        Val::of(v.ty)
                    } else {
                        Val::of(self.ix.symbol_gives(sym, &[&v.ty]).unwrap_or(Ty::Unknown))
                    };
                };
                if op == UnOp::BitNot && p.is_float() {
                    self.unary_for("~", &v.ty, operand.span());
                    return Val::unknown();
                }
                if !p.is_int() && !p.is_float() || op == UnOp::Neg && !p.is_signed() {
                    self.unary_for(if op == UnOp::BitNot { "~" } else { "-" }, &v.ty, operand.span());
                    // N44: what has no sign is one size larger with one.
                    let of = match p.size() {
                        1 => Prim::I16,
                        2 => Prim::I32,
                        4 => Prim::I64,
                        _ => {
                            if p.is_int() && self.quiet == 0 && !v.untyped && v.k != Some(1 << 63) {
                                let t = self.ix.show(&v.ty);
                                self.refuse(operand.span(), format!("`-` takes no `{t}`, which has no sign: write `(int)` before it"));
                            }
                            return Val::unknown();
                        }
                    };
                    return if op == UnOp::Neg && p.is_int() && v.k.is_none() && !v.constant { Val::of(Ty::Prim(of)) } else { Val::unknown() };
                }
                // N43: `uint32 m = ~8` and `m &= ~8`: the 8 is a `uint32`
                // first, as upstream.
                if let Ty::Prim(w) = want
                    && op == UnOp::BitNot
                    && w.is_int()
                    && w.size() < 8
                    && v.k.is_some_and(|k| w.holds(k))
                    && (v.untyped || v.ty == *want)
                {
                    let k = v.k.map(|k| if w.is_signed() { !k } else { !k & ((1 << (w.size() * 8)) - 1) });
                    return Val { ty: want.clone(), k, constant: false, untyped: false, lit: false };
                }
                let k = v.k.map(|k| match op {
                    UnOp::Neg => -k,
                    UnOp::BitNot if !p.is_signed() => !k & ((1i128 << (p.size() * 8)) - 1),
                    UnOp::BitNot => !k,
                    _ => k,
                });
                Val { k, ..v }
            }
        }
    }

    /// N43: `b ? 1 : "a"`: each is what is wanted, or one what the other is.
    fn no_common(&mut self, op: &str, at: Span, a: &Val, b: &Val, want: &Ty) {
        let no = |c: &Self, v: &Val, t: &Ty| c.ix.converts(v, t, c.place.decl) == Tri::No;
        if self.quiet == 0
            && no(self, a, &b.ty)
            && no(self, b, &a.ty)
            && (want.is_unknown() || no(self, a, want) || no(self, b, want))
        {
            let (a, b) = (self.ix.show(&a.ty), self.ix.show(&b.ty));
            self.refuse(at, format!("the two sides of `{op}` are `{a}` and `{b}`, and neither converts to the other"));
        }
    }

    fn binary(&mut self, op: BinOp, lhs: &'a Expr, rhs: &'a Expr, want: &Ty) -> Val {
        let bool_ty = Ty::Prim(Prim::Bool);
        let alone = std::mem::take(&mut self.alone);
        match op {
            BinOp::And | BinOp::Or => {
                self.cond(lhs);
                self.cond(rhs);
                return Val::of(bool_ty);
            }
            BinOp::Case => {
                let v = self.expr(lhs, &Ty::Unknown);
                let n = self.locals.len();
                // (N42: what a `T?` has is matched: `n case let x` is a `T`.)
                match &v.ty {
                    Ty::Nullable(t) => self.pattern(rhs, &t.clone()),
                    t => self.pattern(rhs, t),
                }
                self.bound_twice(rhs, n);
                return Val::of(bool_ty);
            }
            BinOp::Is => {
                let v = self.expr(lhs, &Ty::Unknown);
                if self.text(rhs.span()) == "TypeInstance" && self.ix.is_corlib(&v.ty, "Type") {
                    self.wrap(lhs.span(), "(TypeInstances.Of(".into(), ") != null)");
                    self.put(Span { lo: lhs.span().hi, ..rhs.span() }, String::new());
                    return Val::of(Ty::Prim(Prim::Bool));
                }
                let mut t = self.elem_type(rhs);
                let mut hi = rhs.span().hi;
                // (`n is int?`, which the parser leaves the `?` out of.)
                let after = self.src.get(hi as usize..).unwrap_or("");
                if let Some(r) = after.trim_start().strip_prefix('?')
                    && r.trim_start().starts_with([')', ',', ';', '&', '|', ']', '}'])
                    && !t.is_unknown()
                {
                    hi += (after.len() - r.len()) as u32;
                    t = Ty::Nullable(Rc::new(t));
                }
                let of_value = matches!(&t, Ty::Prim(_)) || matches!(&t, Ty::Named(i, _) if self.ix.decls[*i].is_value());
                if of_value
                    && matches!(v.ty, Ty::Param(_))
                    && let (Some(p), Some(w)) = (self.written(&v.ty), self.written(&t))
                {
                    self.wrap(Span { hi, ..lhs.span() }, format!("(typeof({p}) == typeof({w}) || "), ")");
                }
                // N43: of a value it is known here: lowering does not tell an
                // `int` from an `int64` or an enum.
                let value = match &v.ty {
                    Ty::Prim(_) | Ty::Nullable(_) => true,
                    Ty::Named(i, _) => self.ix.decls[*i].is_value(),
                    _ => false,
                };
                if value && !t.is_unknown() && !matches!(t, Ty::Param(_)) && matches!(lhs, Expr::Ident(_) | Expr::Member { .. } | Expr::This(_) | Expr::Int(_) | Expr::Float(_) | Expr::Char(_) | Expr::Bool(..)) {
                    let is = match &t {
                        t if *t == v.ty || self.ix.is_corlib(t, "Object") => Some(true),
                        Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface) => match self.ix.converts(&Val::of(v.ty.clone()), &t, None) {
                            Tri::Yes => Some(true),
                            Tri::No => Some(false),
                            _ => None,
                        },
                        _ => Some(false),
                    };
                    if let Some(is) = is {
                        self.put(Span { hi, ..lhs.span() }, is.to_string());
                    }
                }
                if matches!(lhs, Expr::Str(_)) && (self.ix.is_corlib(&t, "String") || self.ix.is_corlib(&t, "Object")) {
                    self.put(Span { hi, ..lhs.span() }, "true".into());
                }
                return Val::of(bool_ty);
            }
            BinOp::As => {
                let v = self.expr(lhs, &Ty::Unknown);
                let mut t = self.elem_type(rhs);
                // N42: `v as int[]` of a `T v`: where `T` is that.
                if let (Ty::Param(_), Ty::Array(..), Some(p), Some(w)) = (&v.ty, &t, self.written(&v.ty), self.written(&t)) {
                    let at = Span { hi: rhs.span().hi, ..lhs.span() };
                    self.wrap(lhs.span(), format!("(typeof({p}) == typeof({w}) ? ({w})("), &format!(") : ({w})null)"));
                    self.put(Span { lo: lhs.span().hi, ..at }, String::new());
                    return Val::of(t);
                }
                // (The parser leaves the `?` of `x as Col?` out.)
                if !t.is_unknown() && self.src.get(rhs.span().hi as usize..).is_some_and(|s| s.trim_start().starts_with('?')) {
                    t = Ty::Nullable(Rc::new(t));
                }
                if matches!(t, Ty::Prim(_)) || matches!(t, Ty::Named(i, _) if self.ix.decls[i].is_value()) {
                    let t = self.ix.show(&t);
                    self.refuse(rhs.span(), format!("`as {t}` gives `null` where it is none, and a `{t}` cannot be that: write `as {t}?`"));
                }
                // N47: `t as TypeInstance`: a `TypeInstance` is a `Type` to
                // lowering, which is asked whether it is such a one.
                if self.text(rhs.span()) == "TypeInstance" && self.ix.is_corlib(&v.ty, "Type") {
                    self.wrap(lhs.span(), "TypeInstances.Of(".into(), ")");
                    self.put(Span { lo: lhs.span().hi, ..rhs.span() }, String::new());
                    return Val::of(v.ty);
                }
                return if self.is_class(&t) || matches!(t, Ty::Nullable(_) | Ty::Array(..)) { Val::of(t) } else { Val::unknown() };
            }
            BinOp::NullCoalesce => {
                let l = self.expr(lhs, want);
                let r = if let Ty::Fn { .. } = &l.ty {
                    self.note_lambda(rhs, &l.ty);
                    self.expr(rhs, &l.ty)
                } else {
                    self.expr(rhs, want)
                };
                let told = crate::lower::lambda_core(rhs).span();
                let dot = self.text(told).starts_with('.');
                let never_null = match &l.ty {
                    Ty::Prim(_) | Ty::Tuple(_) | Ty::Sized(..) => true,
                    Ty::Named(i, _) => self.ix.decls[*i].is_value() && self.ix.symbol_gives("??", &[&l.ty, &r.ty]).is_none(),
                    _ => false,
                };
                if never_null {
                    let t = self.ix.show(&l.ty);
                    self.refuse(lhs.span(), format!("`??` cannot follow a `{t}`, which is never null"));
                }
                let has = match &l.ty {
                    Ty::Nullable(t) => (**t).clone(),
                    t => t.clone(),
                };
                if !never_null && l.ty != Ty::Null && !dot {
                    self.no_common("??", lhs.span(), &Val { ty: has, ..l.clone() }, &r, want);
                }
                // N45: `maybe ?? null` is `maybe`. (It was 0.)
                if matches!(l.ty, Ty::Nullable(_)) && (r.ty == Ty::Null || matches!(rhs, Expr::Ident(s) if self.text(*s) == "default" && *want == l.ty)) {
                    self.put(Span { lo: lhs.span().hi, ..rhs.span() }, String::new());
                    return Val::of(l.ty);
                }
                let has = match l.ty.clone() {
                    Ty::Nullable(t) if !matches!(r.ty, Ty::Nullable(_)) => (*t).clone(),
                    t => t,
                };
                if dot || has == r.ty {
                    return Val::of(has);
                }
                if never_null || has.is_unknown() || r.ty.is_unknown() && !(matches!(r.ty, Ty::Tuple(_)) || matches!(rhs, Expr::Ident(s) if self.text(*s) == "default")) {
                    return Val::unknown();
                }
                self.chars_of(&r, &has, rhs.span());
                if matches!(&has, Ty::Named(i, _) if !self.ix.is_corlib(&has, "String") && self.ix.decls[*i].is_ref()) && let Some(t) = self.written(&has) {
                    if matches!(rhs, Expr::Ident(s) if self.text(*s) == "default") {
                        self.edit(rhs.span().hi, format!("({t})"));
                        return Val::of(has);
                    }
                    if r.ty != Ty::Null && !matches!(r.ty, Ty::Ptr(_) | Ty::Array(..) | Ty::Fn { .. }) && self.ix.converts(&r, &has, None) != Tri::No {
                        if self.ix.is_corlib(&has, "Object") {
                            self.name_it(rhs, &r.ty);
                        }
                        self.wrap(rhs.span(), format!("(({t})("), "))");
                        return Val::of(has);
                    }
                }
                return match (self.ix.converts(&r, &has, None), self.ix.converts(&Val::of(has.clone()), &r.ty, None)) {
                    (Tri::Yes, _) => Val::of(has),
                    (Tri::No, Tri::Yes) => Val::of(r.ty),
                    _ => Val::unknown(),
                };
            }
            BinOp::Range | BinOp::ClosedRange => {
                let l = self.expr(lhs, &Ty::Unknown);
                let r = self.expr(rhs, &Ty::Unknown);
                // N42: a value of its own, but for `1...`, `...^2`.
                let place = |e: &'a Expr| {
                    let mut e = e;
                    while let Expr::Paren { inner, .. } = e {
                        e = inner;
                    }
                    matches!(e, Expr::Unary { op: UnOp::FromEnd, .. }) || e.span().lo == e.span().hi
                };
                if place(lhs) || place(rhs) {
                    return Val::of(self.ix.corlib_ty("IndexRange"));
                }
                for (v, e) in [(&l, lhs), (&r, rhs)] {
                    if self.quiet == 0 && self.ix.converts(v, &Ty::Prim(Prim::Int), None) == Tri::No && !matches!(v.ty, Ty::Prim(_)) {
                        let t = self.ix.show(&v.ty);
                        self.refuse(e.span(), format!("a range goes from a whole number to another, and this is a `{t}`"));
                    }
                }
                if [&l, &r].iter().all(|v| matches!(v.ty, Ty::Prim(p) if p.is_int())) {
                    return Val::of(self.ix.corlib_ty(if op == BinOp::Range { "Range" } else { "ClosedRange" }));
                }
                return Val::unknown();
            }
            _ => {}
        }
        // `Vec v = .(1, 2) + .(3, 4);`
        if matches!(want, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Struct))
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div)
            && let Some(t) = self.written(want)
        {
            for e in [lhs, rhs] {
                if matches!(e, Expr::Call { callee, .. } if matches!(&**callee, Expr::DotIdent { name, .. } if self.text(*name) == ".")) {
                    self.wrap(e.span(), format!("({t})("), ")");
                }
            }
        }
        let compares = matches!(op, BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge | BinOp::Eq | BinOp::Ne | BinOp::Compare);
        let side = if compares { &Ty::Unknown } else { want };
        let worked = |e: &Expr| matches!(crate::lower::lambda_core(e), Expr::Binary { .. });
        self.alone = (compares || alone && want.is_unknown()) && worked(lhs);
        let l = self.expr(lhs, side);
        // N47: `mFunc != 0`: a `function` is a number underneath.
        if matches!(op, BinOp::Eq | BinOp::Ne) && matches!(l.ty, Ty::Fn { dlg: false, .. }) && matches!(rhs, Expr::Int(_)) && self.text(rhs.span()) == "0" {
            self.put(rhs.span(), "null".into());
            return Val::of(Ty::Prim(Prim::Bool));
        }
        // N43: `v < .One(3)`, `v + .Unit` of a struct or class.
        if let Some(n) = dot_name(rhs)
            && self.text(n) != "."
            && matches!(&l.ty, Ty::Named(i, a) if a.is_empty() && !self.ix.decls[*i].is(TypeKind::Enum))
            && self.ix.members(&l.ty, self.text(n)).0.first().is_some_and(|m| has(modifiers(m.m), Modifier::Static))
            && let Some(t) = self.written(&l.ty)
        {
            self.edit(n.lo - 1, t);
        }
        // (N42: `a | .B`, where nothing says what is wanted.)
        let by_left = compares || (want.is_unknown() || !l.ty.is_unknown()) && matches!(rhs, Expr::DotIdent { .. });
        let between = self.src.get(lhs.span().hi as usize..rhs.span().lo as usize).unwrap_or("");
        let round = op != BinOp::BitAnd && between.contains('&') && !between.contains("/*") && !between.contains("//");
        let beside = if round && !l.untyped { l.ty.clone() } else { super::ops::right_want(op, &l, want) };
        // (Any character may be compared with one of 8 bits.)
        self.alone = compares && l.ty.is_unknown() && worked(rhs);
        let r = match rhs {
            Expr::Char(_) if compares => self.expr(rhs, &Ty::Unknown),
            _ => self.expr(rhs, &if by_left { l.ty.clone() } else { beside }),
        };
        // (N44: the 2 of `i &* 2` is of the type of `i`, whatever is wanted.)
        let r = match &l.ty {
            Ty::Prim(p) if round && r.untyped && !l.untyped && p.is_int() && r.k.is_some_and(|k| p.holds(k)) => Val { ty: l.ty.clone(), untyped: false, ..r },
            _ => r,
        };
        if let Some(v) = self.enum_binary(op, lhs, rhs, &l, &r) {
            return v;
        }
        // N46: `n + Mode.B` is a `Mode`, as `Mode.B + n` is (it was a number).
        if matches!(op, BinOp::Add | BinOp::Sub)
            && matches!(l.ty, Ty::Prim(p) if p.is_int() && !p.is_char())
            && matches!(&r.ty, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Enum) && self.ix.is_typed_prim(*i))
            && let Some(t) = self.written(&r.ty)
        {
            self.wrap(Span { hi: rhs.span().hi, ..lhs.span() }, format!("(({t})("), "))");
            return Val::of(r.ty);
        }
        self.unseen_operator(op.as_str(), lhs, rhs, &l.ty, &r.ty);
        // N43: `state == "open"`, where an operator of the enum makes one.
        if compares && op != BinOp::Compare {
            for (e, v, o) in [(rhs, &r, &l), (lhs, &l, &r)] {
                if !matches!(v.ty, Ty::Prim(_))
                    && !self.ix.own_enum(&v.ty)
                    && let Some(by) = self.enum_made(v, &o.ty, false)
                {
                    self.wrap(e.span(), format!("{by}("), ")");
                    return Val::of(bool_ty);
                }
            }
        }
        // N42: an object and a number have no operator but a declared one.
        if self.trial.is_some() {
            let object = |t: &Ty| self.is_class(t) || matches!(t, Ty::Array(..));
            let number = |t: &Ty| matches!(t, Ty::Prim(p) if !p.is_char());
            if (object(&l.ty) && number(&r.ty) || number(&l.ty) && object(&r.ty)) && self.ix.symbol_gives(op.as_str(), &[&l.ty, &r.ty]).is_none() {
                self.trial = self.trial.map(|n| n + 1);
            }
        }
        // (An enum is compared with its own cases and with 0.)
        let beside = |c: &Self, e: &Val, n: &Val| {
            matches!((&e.ty, &n.ty), (Ty::Named(i, _), Ty::Prim(_)) if c.ix.decls[*i].is(TypeKind::Enum) && c.ix.is_typed_prim(*i))
                && c.ix.converts(n, &e.ty, c.place.decl) == Tri::No
        };
        if self.quiet == 0 && (self.ix.no_binary(op, &l.ty, &r.ty) || compares && (beside(self, &l, &r) || beside(self, &r, &l))) {
            let (a, b) = (self.ix.show(&l.ty), self.ix.show(&r.ty));
            self.refuse(lhs.span(), format!("no `{}` takes `{a}` and `{b}`", op.as_str()));
            return Val::unknown();
        }
        // N45: `n + null`, `n == null` and `n == p` took a 0 and an address.
        if self.quiet == 0 {
            let odd = |o: &Val, n: &Val| matches!(n.ty, Ty::Prim(_)) && (o.ty == Ty::Null || compares && matches!(o.ty, Ty::Ptr(_)) && n.k != Some(0));
            if odd(&l, &r) || odd(&r, &l) {
                let (a, b) = (self.ix.show(&l.ty), self.ix.show(&r.ty));
                self.refuse(lhs.span(), format!("no `{}` takes `{a}` and `{b}`", op.as_str()));
                return Val::unknown();
            }
            for e in [lhs, rhs] {
                if self.binds_method(e) && self.names_no_value(e) && !compares {
                    self.refuse(e.span(), format!("`=> {}` is a method, and `{}` takes values: call it with `()`", self.text(e.span()), op.as_str()));
                    return Val::unknown();
                }
            }
        }
        // N44: `u + i` of a `uint64` and an `int`.
        let nothing = compares || alone && want.is_unknown();
        if self.quiet == 0 && self.ix.signs_clash(op, &l, &r, if nothing { &Ty::Void } else { want }, self.place.decl) {
            let (a, b) = (self.ix.show(&l.ty), self.ix.show(&r.ty));
            self.refuse(lhs.span(), format!("no `{}` takes `{a}` and `{b}`, one with a sign and one without: write a cast before one of them", op.as_str()));
            return if compares { Val::of(bool_ty) } else { Val::unknown() };
        }
        if compares {
            // Lowering knows the type of a name and of a field: beside
            // anything longer, `.Case` and `default` are written with theirs.
            for (e, t, o) in [(rhs, &l.ty, lhs), (lhs, &r.ty, rhs)] {
                let simple = |e: &Expr| matches!(e, Expr::Ident(_) | Expr::DotIdent { .. });
                match e {
                    Expr::DotIdent { span, name } if !(simple(o) || matches!(o, Expr::Member { base, .. } if simple(base))) => {
                        self.write_enum(*span, *name, t);
                    }
                    Expr::Ident(s) if self.text(*s) == "default" => {
                        if matches!(t, Ty::Nullable(_)) {
                            self.put(*s, "null".into());
                        } else if let Some(t) = self.written(t) {
                            self.edit(s.hi, format!("({t})"));
                        }
                    }
                    // `h.mArea == .() { x = 1 }`
                    Expr::Initializer { base, .. } => {
                        let dot = match &**base {
                            Expr::Call { callee, .. } => &**callee,
                            b => b,
                        };
                        if let Expr::DotIdent { span, name } = dot
                            && self.text(*name) == "."
                            && matches!(t, Ty::Named(..))
                            && let Some(t) = self.written(t)
                        {
                            self.put(*span, t);
                        }
                    }
                    _ => {}
                }
            }
            let between = self.src.get(lhs.span().hi as usize..rhs.span().lo as usize).unwrap_or("");
            if between.contains("===") || between.contains("!==") {
                return Val::of(bool_ty);
            }
            let t = self.ix.binary(op, &l, &r, &Ty::Unknown, self.place.decl);
            // (A comparison by lanes gives a vector.)
            let both_prims = matches!((&l.ty, &r.ty), (Ty::Prim(_), Ty::Prim(_)));
            if both_prims {
                self.settle(lhs, &l);
                self.settle(rhs, &r);
            }
            return if both_prims && op != BinOp::Compare {
                Val::of(bool_ty)
            } else if both_prims {
                Val::of(Ty::Prim(Prim::Int))
            } else if op != BinOp::Compare && t.ty.is_unknown() && self.plainly_compared(op, &l.ty, &r.ty) {
                Val::of(bool_ty)
            } else {
                t
            };
        }
        // N43: `n + 1` of an `int? n` is an `int?`.
        if let (Ty::Nullable(_), Ty::Nullable(_) | Ty::Prim(_)) | (Ty::Prim(_), Ty::Nullable(_)) = (&l.ty, &r.ty) {
            let of = |v: &Val| match &v.ty {
                Ty::Nullable(t) => Val::of((**t).clone()),
                _ => v.clone(),
            };
            let v = self.ix.binary(op, &of(&l), &of(&r), &Ty::Unknown, self.place.decl);
            return if matches!(v.ty, Ty::Prim(_)) { Val::of(Ty::Nullable(Rc::new(v.ty))) } else { Val::unknown() };
        }
        self.shifts(op, &l.ty, &r, rhs.span());
        if op == BinOp::Add {
            self.text_choice(lhs, &l);
            self.text_choice(rhs, &r);
        }
        if matches!(op, BinOp::Div | BinOp::Mod | BinOp::Shr) {
            self.settle(lhs, &l);
            if op != BinOp::Shr {
                self.settle(rhs, &r);
            }
        }
        for (e, v, o) in [(lhs, &l, &r), (rhs, &r, &l)] {
            if matches!(o.ty, Ty::Prim(p) if p.is_float()) {
                self.settle(e, v);
            }
        }
        let wanted = if alone && want.is_unknown() { &Ty::Void } else { want };
        let mut v = self.ix.binary(op, &l, &r, wanted, self.place.decl);
        // `&*`, `&+`, `&-` go round; their value is not worked out.
        if round {
            v.constant = v.constant || v.k.is_some();
            v.k = None;
            if (matches!(lhs, Expr::Int(_)) || matches!(rhs, Expr::Int(_)) || v.constant)
                && let Ty::Prim(p) = v.ty
                && p.is_int()
                && p.size() < 8
                && !v.untyped
                && self.quiet == 0
            {
                self.wrap(Span { hi: rhs.span().hi, ..lhs.span() }, format!("(({})(", self.ix.show(&v.ty)), "))");
            }
        }
        // N44: a result of constants has room in its type (`CheckRangeError`).
        if let Ty::Prim(p) = v.ty
            && self.quiet == 0
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Shl)
            && !round
            && let Some(k) = if p.is_char() && l.constant && (r.constant || r.k.is_some()) {
                self.ix.folded(op, self.const_int(lhs), self.const_int(rhs))
            } else {
                v.k
            }
            && !p.has_room(k)
            && !(v.untyped && k > 0 && k <= u64::MAX as i128 && op != BinOp::Shl)
        {
            let t = self.ix.show(&v.ty);
            let all = Span { hi: rhs.span().hi, ..lhs.span() };
            let instead = match op {
                BinOp::Shl => String::new(),
                _ if Prim::Int.has_room(k) && !p.is_char() => format!(": write `(int)` before one side, or `&{}` for what goes round", op.as_str()),
                _ => format!(": `&{}` goes round", op.as_str()),
            };
            self.refuse(all, format!("`{}` is {k}, which a `{t}` has no room for{instead}", self.text(all)));
            return Val::of(v.ty);
        }
        // N41: two characters are compared or subtracted, not added (`n + c + c`
        // was the number and the characters, less 256 until it fitted).
        if let (Ty::Prim(a), Ty::Prim(b)) = (&l.ty, &r.ty)
            && a.is_char()
            && b.is_char()
            && matches!(op, BinOp::Add | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::BitXor)
        {
            let t = self.ix.show(&l.ty);
            self.refuse(lhs.span(), format!("`{}` takes no two characters (`{t}`): write `(int)` before one that is meant as a number", op.as_str()));
        }
        // (Lowering has `n + c` as a number.)
        if let (Ty::Prim(t), Ty::Prim(a)) = (&v.ty, &l.ty)
            && t.is_char()
            && a.is_int()
            && let Some(t) = self.written(&v.ty)
        {
            self.wrap(Span { hi: rhs.span().hi, ..lhs.span() }, format!("(({t})("), "))");
        }
        v
    }

    /// N43: `(u + 1) == 0` of a `uint32 u`, `1UL << 63 >> 1`: lowering works
    /// out what has a plain number in it as an `int`, which this makes the type
    /// that it has, where more than its low bits count.
    fn settle(&mut self, e: &'a Expr, v: &Val) {
        fn core<'e>(mut e: &'e Expr) -> &'e Expr {
            while let Expr::Paren { inner, .. } = e {
                e = inner;
            }
            e
        }
        fn loose(e: &Expr) -> bool {
            match core(e) {
                Expr::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Shl | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor, lhs, rhs, .. } => {
                    [lhs, rhs].iter().any(|e| matches!(core(e), Expr::Int(_)) || loose(e))
                }
                Expr::Unary { op: UnOp::Neg | UnOp::BitNot, operand, .. } => matches!(core(operand), Expr::Int(_)) || loose(operand),
                _ => false,
            }
        }
        // (A constant that does not fit stays the number it is.)
        let fits = |p: Prim| v.k.map_or(!v.constant, |k| p.holds(k));
        if self.quiet == 0
            && let Ty::Prim(p) = v.ty
            && p.is_int()
            && loose(e)
        {
            // (Inside its parentheses: `(i * 2).ToString(s)`.)
            let e = core(e);
            let high = v.k.is_some_and(|k| k > i64::MAX as i128 && k <= u64::MAX as i128);
            if v.untyped && high {
                self.wrap(e.span(), "(uint64)(".into(), ")");
            } else if !v.untyped && (p.size() < 8 || !p.is_signed()) && fits(p) {
                self.wrap(e.span(), format!("({})(", self.ix.show(&v.ty)), ")");
            }
        }
    }

    /// `-d` where the enum of `d` declares `operator -`.
    fn enum_unary(&mut self, sym: &str, operand: &'a Expr, of: &Ty) -> Option<Val> {
        let (of, op, gives, _) = self.ix.enum_operator(sym, &[of])?;
        let of = self.written(&of)?;
        let hi = operand.span().lo;
        let lo = hi - (self.src[..hi as usize].len() - self.src[..hi as usize].trim_end().len()) as u32 - 1;
        self.put(Span { lo, hi, ..operand.span() }, format!("{of}.{op}("));
        self.edit(operand.span().hi, ")".into());
        Some(Val::of(gives))
    }

    /// `d + 1` where the enum of `d` declares `operator +`; `d < e` also by
    /// its `<=>`.
    fn enum_binary(&mut self, op: BinOp, lhs: &'a Expr, rhs: &'a Expr, l: &Val, r: &Val) -> Option<Val> {
        let (sym, of) = (op.as_str(), [&l.ty, &r.ty]);
        let (found, open, close) = match (self.ix.enum_operator(sym, &of), op) {
            (Some(f), _) => (f, "", ")".to_string()),
            (None, BinOp::Ne) => (self.ix.enum_operator("==", &of)?, "!", ")".to_string()),
            (None, BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge) => (self.ix.enum_operator("<=>", &of)?, "(", format!(") {sym} 0)")),
            _ => return None,
        };
        let (of, name, gives, tys) = found;
        for (e, t) in [lhs, rhs].into_iter().zip(&tys) {
            if let Expr::DotIdent { span, name } = e {
                self.write_enum(*span, *name, t);
            }
        }
        let of = self.written(&of)?;
        let wide = Span { hi: rhs.span().hi, ..lhs.span() };
        self.wrap(wide, format!("{open}{of}.{name}("), &close);
        self.put(Span { lo: lhs.span().hi, hi: rhs.span().lo, ..lhs.span() }, ", ".into());
        Some(Val::of(if open.is_empty() { gives } else { Ty::Prim(Prim::Bool) }))
    }

    /// Whether comparing these can give nothing but a `bool`: no operator of a
    /// struct is asked (that of two vectors gives another).
    fn plainly_compared(&self, op: BinOp, l: &Ty, r: &Ty) -> bool {
        let plain = |t: &Ty| match t {
            Ty::Param(_) => true,
            Ty::Null | Ty::Prim(_) | Ty::Ptr(_) | Ty::Array(..) | Ty::Fn { .. } | Ty::Nullable(_) | Ty::Tuple(_) => true,
            Ty::Named(i, _) => !self.ix.decls[*i].is(TypeKind::Struct) || self.ix.symbol_gives(op.as_str(), &[l, r]).is_none(),
            _ => false,
        };
        *l == Ty::Null || *r == Ty::Null || plain(l) && plain(r) || (plain(l) || plain(r)) && (matches!(l, Ty::Unknown) || matches!(r, Ty::Unknown))
    }

    fn assign(&mut self, span: Span, op: AssignOp, target: &'a Expr, value: &'a Expr) -> Val {
        // `_ = e;`
        if matches!(target, Expr::Ident(s) if self.text(*s) == "_") {
            self.expr(value, &Ty::Unknown);
            return Val::unknown();
        }
        if let Expr::Tuple { elems, .. } = target {
            self.tuple_places(elems);
            let v = self.expr(value, &Ty::Unknown);
            self.tuple_names(elems, &v.ty);
            return Val::unknown();
        }
        let mut t = self.base_expr(target);
        // (An object's own `+=` changes the object, not what holds it.)
        if t.ty == Ty::Void && self.quiet == 0 && self.quietly(|c| c.expr(value, &Ty::Unknown)).ty != Ty::Void {
            self.refuse(target.span(), format!("cannot assign to `{}`: it gives nothing", self.text(target.span())));
            return Val::unknown();
        }
        let own = !matches!(op, AssignOp::Assign)
            && matches!(&t.ty, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Class)
                && (self.ix.is_corlib(&t.ty, "String") || self.ix.symbol_gives(&self.op_text(target.span().hi, value.span().lo), &[&t.ty]).is_some()));
        if !own {
            self.modify(target);
        }
        // `f..mA = 1` gives `f`.
        if let Expr::Member { name, .. } = target
            && self.before(*name).ends_with("..")
        {
            self.want(value, &t.ty);
            t = Val::unknown();
            return t;
        }
        if let (Ty::Meta(_), Expr::Ident(s)) = (&t.ty, target)
            && self.quiet == 0
            && self.find_local(self.text(*s)).is_none()
        {
            self.refuse(*s, format!("`{}` is a type: a variable of it has a name after it", self.text(*s)));
            return Val::unknown();
        }
        // An event's handlers are added with `+=`.
        if let Ty::Event(d) = &t.ty {
            self.want(value, d);
            return Val::unknown();
        }
        if let (Ty::Fn { .. }, AssignOp::Add | AssignOp::Sub) = (&t.ty, op)
            && self.quiet == 0
        {
            let what = self.text(target.span());
            self.refuse(target.span(), format!("`{}` adds to an `event`, and `{what}` is one `{}`", op.as_str(), self.ix.show(&t.ty)));
        }
        let bin = match op {
            AssignOp::Assign => {
                let bare = matches!(crate::lower::lambda_core(value), Expr::Lambda { params, .. } if params.is_empty());
                if bare || matches!(target, Expr::Index { .. }) || matches!(t.ty, Ty::Fn { .. }) && self.is_property(target) {
                    self.note_lambda(value, &t.ty);
                }
                // `a = b = 0`: still the constant, for `a`.
                let v = self.want(value, &t.ty);
                let field = match target {
                    Expr::Ident(s) => self.find_local(self.text(*s)).is_none(),
                    Expr::Member { base, .. } => match &**base {
                        // (A struct of the method's own goes with it.)
                        Expr::Ident(s) => self.find_local(self.text(*s)).is_none_or(|l| self.is_class(&l.val.ty)),
                        _ => true,
                    },
                    _ => false,
                };
                if field {
                    self.boxed_away(&v, &t.ty, value);
                }
                let number = matches!(t.ty, Ty::Prim(_));
                return Val { k: v.k.filter(|_| number), constant: v.constant, ..Val::of(t.ty) };
            }
            AssignOp::Add => BinOp::Add,
            AssignOp::Sub => BinOp::Sub,
            AssignOp::Mul => BinOp::Mul,
            AssignOp::Div => BinOp::Div,
            AssignOp::Mod => BinOp::Mod,
            AssignOp::And => BinOp::BitAnd,
            AssignOp::Or => BinOp::BitOr,
            AssignOp::Xor => BinOp::BitXor,
            AssignOp::Shl => BinOp::Shl,
            AssignOp::Shr => BinOp::Shr,
            AssignOp::NullCoalesce => {
                self.note_lambda(value, &t.ty);
                // N45: (nothing looked at what was given.)
                if !matches!(t.ty, Ty::Named(..) | Ty::Param(_)) && !t.ty.is_unknown() && !matches!(t.ty, Ty::Nullable(_) | Ty::Ptr(_) | Ty::Array(..) | Ty::Fn { .. })
                    || matches!(&t.ty, Ty::Named(i, _) if self.ix.decls[*i].is_value())
                {
                    let t = self.ix.show(&t.ty);
                    self.refuse(target.span(), format!("`??=` cannot follow a `{t}`, which is never null"));
                    return Val::unknown();
                }
                let v = self.want(value, &t.ty);
                self.chars_of(&v, &t.ty, value.span());
                return Val::of(t.ty);
            }
        };
        if matches!(t.ty, Ty::Prim(_)) {
            self.tell_casts(value, &t.ty);
        }
        let v = self.expr(value, &t.ty);
        // `n.Size += .(1, 1)` of a property or an indexer.
        if self.quiet == 0
            && self.text(value.span()).starts_with(".(")
            && matches!(&t.ty, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Struct))
            && (matches!(target, Expr::Index { .. }) || self.is_property(target))
            && let Some(of) = self.written(&t.ty)
        {
            self.put(Span { hi: value.span().lo + 1, ..value.span() }, of);
        }
        self.shifts(bin, &t.ty, &v, value.span());
        if matches!(t.ty, Ty::Prim(_)) && self.ix.is_corlib(&v.ty, "Type") {
            let m = self.no_conversion(&v, &t.ty);
            self.refuse(value.span(), m);
            return Val::of(t.ty);
        }
        // `d += 1` of an enum that declares `operator +`.
        if let Some((of, name, ..)) = self.ix.enum_operator(bin.as_str(), &[&t.ty, &v.ty])
            && let Some(of) = self.written(&of)
        {
            let text = self.text(target.span());
            self.put(Span { lo: target.span().hi, hi: value.span().lo, ..span }, format!(" = {of}.{name}({text}, "));
            self.edit(value.span().hi, ")".into());
            return Val::of(t.ty);
        }
        let own = format!("operator{}", op.as_str());
        match &t.ty {
            Ty::Prim(p) => {
                let shift = matches!(bin, BinOp::Shl | BinOp::Shr);
                let ok = match &v.ty {
                    Ty::Prim(q) if shift || p.is_char() => q.is_int() || q.is_char(),
                    // `flags |= x` of one size, whatever the sign.
                    Ty::Prim(q)
                        if matches!(bin, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
                            && p.is_int()
                            && q.is_int()
                            && p.size() == q.size() =>
                    {
                        true
                    }
                    Ty::Named(..) if !matches!(&v.ty, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Class)) => true,
                    _ => false,
                };
                if !ok {
                    self.check(&v, &t.ty, value.span());
                }
            }
            Ty::Named(id, _) if self.is_class(&t.ty) && !v.ty.is_unknown() => {
                // `s += x`: by an operator of the class, or of `x`.
                let sym = format!("operator{}", bin.as_str());
                let strings = self.ix.is_corlib(&t.ty, "String")
                    && (v.lit || self.ix.is_corlib(&v.ty, "String") || self.ix.is_corlib(&v.ty, "StringView") || matches!(v.ty, Ty::Prim(p) if p.is_char()));
                // An operator that could take it.
                let has_op = |c: &Self, t: &Ty| {
                    c.ix.methods(t, &sym).into_iter().chain(c.ix.methods(t, &own)).any(|m| match m.m {
                        Member::Method { params, return_ty, .. } => {
                            let o = c.cand(m.clone(), params, Some(return_ty), &[]);
                            o.tys.last().is_none_or(|p| c.ix.converts(&v, p, None) != Tri::No)
                        }
                        _ => true,
                    })
                };
                if !strings && !has_op(self, &t.ty) && !has_op(self, &v.ty) && self.ix.files[self.ix.decls[*id].file].user | self.ix.is_corlib(&t.ty, "String") {
                    let m = format!(
                        "`{}` does not take a `{}`: `{}` has no such operator",
                        op.as_str(),
                        self.ix.show(&v.ty),
                        self.ix.show(&t.ty)
                    );
                    self.refuse(span, m);
                }
            }
            Ty::Ptr(_) => {
                if !matches!(bin, BinOp::Add | BinOp::Sub) || !matches!(v.ty, Ty::Unknown | Ty::Prim(_) | Ty::Param(_)) || matches!(v.ty, Ty::Prim(p) if !p.is_int()) {
                    let (p, x) = (self.ix.show(&t.ty), self.ix.show(&v.ty));
                    self.refuse(span, format!("`{}` does not take a `{x}`: a `{p}` is moved by a whole number", op.as_str()));
                }
            }
            Ty::Array(..) | Ty::Tuple(_) | Ty::Sized(..) | Ty::Nullable(_) if self.ix.no_binary(bin, &t.ty, &v.ty) => {
                let (p, x) = (self.ix.show(&t.ty), self.ix.show(&v.ty));
                self.refuse(span, format!("no `{}` takes `{p}` and `{x}`", bin.as_str()));
            }
            _ => {}
        }
        Val::of(t.ty)
    }

    /// N43: `mShape = Square();` of an `IShape mShape`: the box is gone when
    /// the method returns, and the field is not. (Upstream says nothing.)
    fn boxed_away(&mut self, v: &Val, to: &Ty, value: &Expr) {
        let boxes = self.ix.is_corlib(to, "Object") || matches!(to, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface));
        let of_value = match &v.ty {
            Ty::Prim(_) => true,
            Ty::Named(i, _) => self.ix.decls[*i].is_value(),
            _ => false,
        };
        if boxes && of_value && !matches!(value, Expr::Prefix { .. }) {
            let (t, e) = (self.ix.show(&v.ty), self.text(value.span()).to_string());
            self.warn_at(value.span().lo, &format!("the `{t}` is boxed for this method only, and what it is put in stays: write `new box {e}`, and delete it"));
        }
    }

    /// Whether `e` is the name a declaration gives (`let x` in an argument).
    fn declares(&self, e: &Expr) -> bool {
        matches!(e, Expr::Ident(s) if self.after_word(*s, "let") || self.after_word(*s, "var"))
    }

    /// Whether lowering has a value of the type `t` as a plain number.
    fn is_erased(&self, t: &Ty) -> bool {
        match t {
            Ty::Named(i, _) => self.ix.decls[*i].is(TypeKind::Enum) && !self.ix.has_payload(*i),
            Ty::Prim(p) => p.is_char() || matches!(p, Prim::I64 | Prim::U64),
            _ => false,
        }
    }

    fn index(&mut self, base: &'a Expr, args: &'a [Expr]) -> Val {
        // `a?[i]`, and `a?.b[i]`, which lowering reads as `a?.b?[i]`.
        let base = match base {
            Expr::Member { base: of, name, conditional: true, .. } if self.text(*name) == "?" => &**of,
            _ => {
                if asks_null(base) {
                    self.edit(base.span().hi, "?".into());
                }
                base
            }
        };
        let b = self.base_expr(base);
        self.note(base, &b.ty);
        let mut cands: Vec<Cand<'a>> = Vec::new();
        if let Ty::Named(..) = &b.ty {
            for m in self.ix.members(&b.ty, "this").0 {
                if let Member::Property { ty, name, index_params, .. } = m.m
                    && index_params.len() == args.len()
                    // (Not that of `V IList.this[int i]`.)
                    && !self.ix.src(m.part.file)[..name.lo as usize].ends_with('.')
                    && !self.only_asked(&b.ty, &m)
                {
                    cands.push(self.cand(m.clone(), index_params, Some(ty), &[]));
                }
            }
        }
        let mut vals = Vec::new();
        for (k, a) in args.iter().enumerate() {
            // `d[.(1, 2)]`: the only indexer says of what type.
            let want = match &cands[..] {
                [c] => c.tys.get(k).cloned().unwrap_or(Ty::Unknown),
                _ => Ty::Unknown,
            };
            // (And `d[.() { mX = 3 }]`.)
            let made = if let Expr::Initializer { base, .. } = a { &**base } else { a };
            // (N44: and `d[new .(text)]`.)
            let (made, object) = match made {
                Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => (&**operand, true),
                e => (e, false),
            };
            if let Expr::Call { callee, .. } = made
                && let Expr::DotIdent { name, span } = &**callee
                && self.text(*name) == "."
                && let Ty::Named(id, _) = &want
                && self.ix.decls[*id].is_value() != object
                && let Some(t) = self.written(&want)
            {
                self.put(*span, t);
            }
            // N45: an array is indexed by an `int`, or a range.
            let whole = matches!(&b.ty, Ty::Array(..) | Ty::Sized(..) | Ty::Ptr(_));
            if whole && (matches!(a, Expr::DotIdent { .. }) || matches!(crate::lower::lambda_core(a), Expr::Lambda { .. }) || self.binds_method(a) && self.names_no_value(a)) {
                vals.push(self.want(a, &Ty::Prim(Prim::Int)));
                continue;
            }
            self.tell_casts(a, if whole { &Ty::Prim(Prim::Int) } else { &want });
            let v = self.expr(a, &want);
            if whole
                && self.quiet == 0
                // (N47: a character is as good an index as a number.)
                && (matches!(v.ty, Ty::Nullable(_) | Ty::Ptr(_)) || self.ix.is_corlib(&v.ty, "Type"))
            {
                let m = self.no_conversion(&v, &Ty::Prim(Prim::Int));
                self.refuse(a.span(), m);
            }
            vals.push(v);
        }
        if let [c] = &cands[..] {
            self.enum_args(c, args, &vals, 0);
        }
        if let (Ty::Named(..), [first, ..]) = (&b.ty, args)
            && self.ix.members(&b.ty, "this").0.is_empty()
            && self.known_bases(&b.ty)
        {
            self.say(first.span(), format!("`{}` has no indexer", self.ix.show(&b.ty)), true);
        }
        if let [a] = args
            && !cands.is_empty()
            && self.quiet == 0
        {
            let wants: Vec<Ty> = cands.iter().map(|c| c.tys[0].clone()).collect();
            let odd = matches!(vals[0].ty, Ty::Prim(_) | Ty::Null | Ty::Named(..)) && !vals[0].ty.is_unknown();
            if odd && wants.iter().all(|w| self.ix.converts(&vals[0], w, self.place.decl) == Tri::No) {
                let m = match &wants[..] {
                    [w] => self.no_conversion(&vals[0], &w.clone()),
                    _ => format!("`{}` has no indexer for `{}`", self.ix.show(&b.ty), self.ix.show(&vals[0].ty)),
                };
                self.say(a.span(), m, true);
            }
        }
        if let (Ty::Sized(of, _), [a], [v]) = (&b.ty, args, &vals[..])
            && ["Range", "ClosedRange", "IndexRange"].iter().any(|n| self.ix.is_corlib(&v.ty, n))
        {
            let of = self.ix.show(of);
            self.refuse(a.span(), format!("a fixed-size array has no indexer for a range: take a `Span<{of}>` of it"));
        }
        // `a[1...2]` is a view of those.
        if let (Ty::Array(t, 1), [Expr::Binary { op: BinOp::Range | BinOp::ClosedRange, .. }]) = (&b.ty, args)
            && let Some(s) = self.ix.generic_here(&["Span"], vec![(**t).clone()], &self.place)
        {
            if self.is_erased(t)
                && let Some(w) = self.written(&s)
                && let Some(n) = self.src[args[0].span().hi as usize..].find(']')
            {
                let hi = args[0].span().hi + n as u32 + 1;
                self.wrap(Span { hi, ..base.span() }, format!("(({w})("), "))");
            }
            return Val::of(s);
        }
        // N42: `let i = ^1; a[i]`.
        if let ([a], [v], Ty::Array(_, 1) | Ty::Sized(..)) = (args, &vals[..], &b.ty)
            && self.ix.is_corlib(&v.ty, "Index")
            && !matches!(a, Expr::Unary { op: UnOp::FromEnd, .. } | Expr::Paren { .. })
        {
            let again = self.text(base.span());
            if again.contains(['(', '+', '-', '[']) {
                self.refuse(a.span(), format!("an `Index` into `{again}`: give that a name first"));
            } else {
                self.wrap(a.span(), "(".into(), &format!(").Get({again}.Count)"));
            }
        }
        // N42: `let r = 1..<3; a[r]`: a view of those as well.
        if let ([a], [v]) = (args, &vals[..])
            && ["Range", "ClosedRange", "IndexRange"].iter().any(|n| self.ix.is_corlib(&v.ty, n))
            && !matches!(a, Expr::Binary { .. } | Expr::Paren { .. })
        {
            if let Ty::Array(t, 1) = &b.ty
                && let Some(s) = self.ix.generic_here(&["Span"], vec![(**t).clone()], &self.place)
                && let Some(w) = self.written(&s)
            {
                self.wrap(base.span(), format!("(({w})("), "))");
                self.wrap(a.span(), "(IndexRange)(".into(), ")");
                return Val::of(s);
            }
            if ["String", "StringView", "List", "Span"].iter().any(|n| self.ix.is_corlib(&b.ty, n)) {
                self.wrap(a.span(), "(IndexRange)(".into(), ")");
            }
        }
        if let (Ty::Array(_, rank), Some(a)) = (&b.ty, args.last())
            && args.len() != *rank as usize
            && self.quiet == 0
        {
            let (t, s) = (self.ix.show(&b.ty), if *rank == 1 { "index" } else { "indices" });
            self.refuse(a.span(), format!("a `{t}` takes {rank} {s}, not {}", args.len()));
        }
        match &b.ty {
            Ty::Array(t, _) | Ty::Ptr(t) | Ty::Sized(t, _) => {
                for (a, v) in args.iter().zip(&vals) {
                    // An enum, a string, or a truth is no place in an array.
                    let no = match &v.ty {
                        // (A character is a place in an array upstream too.)
                        Ty::Prim(p) => !p.is_int() && !p.is_char(),
                        Ty::Named(i, _) => self.is_class(&v.ty) || self.ix.files[self.ix.decls[*i].file].user && self.ix.is_typed_prim(*i),
                        Ty::Null | Ty::Array(..) => true,
                        _ => false,
                    };
                    if no {
                        self.check(v, &Ty::Prim(Prim::Int), a.span());
                    }
                }
                if matches!(vals.first(), Some(v) if matches!(v.ty, Ty::Prim(p) if p.is_int() || p.is_char()) || self.ix.is_corlib(&v.ty, "Index")) {
                    Val::of((**t).clone())
                } else {
                    Val::unknown()
                }
            }
            Ty::Named(..) => {
                // (`s[1...3]`: an `Index` beside an `IndexRange` leaves it open.)
                if matches!(base, Expr::Str(_)) {
                    self.wrap(base.span(), "((String)(".into(), "))");
                }
                let range = |t: &Ty| ["Range", "ClosedRange", "IndexRange"].iter().any(|n| self.ix.is_corlib(t, n));
                let by_range = || cands.iter().position(|c| matches!(&vals[..], [v] if range(&v.ty)) && self.ix.is_corlib(&c.tys[0], "IndexRange"));
                self.choose(&cands, &vals).or_else(by_range).map_or_else(Val::unknown, |i| Val::of(cands[i].ret.clone()))
            }
            _ => Val::unknown(),
        }
    }

    /// N42: `new:Name! T()` (or of an object whose class has a mixin `Alloc`)
    /// asks the mixin for the room: `new:(Name!<T>(size, align)) T()`, of
    /// which lowering knows the size.
    fn mixin_alloc(&mut self, q: Span, made: &'a Expr, t: &Ty) {
        let text = self.text(q);
        let generic = |m: &Mem<'a>| matches!(m.m, Member::Mixin { generic_params, .. } if !generic_params.is_empty());
        let (name, generic) = if let Some(n) = text.strip_suffix('!') {
            let n = n.trim_end();
            let all = self.bare_members(n).map(|m| m.0).unwrap_or_default();
            let local = || self.src.contains(&format!("mixin {n}<"));
            (n.to_string(), if all.is_empty() { local() } else { all.iter().any(generic) })
        } else {
            let on = match self.find_local(text) {
                Some(l) => l.val.ty.clone(),
                None => match self.bare_member(text) {
                    Some((m, _)) => self.member_ty(&m),
                    None => return,
                },
            };
            let found = ["AllocTyped", "Alloc"].iter().find_map(|n| {
                let m = self.ix.members(&on, n).0;
                m.iter().any(|m| matches!(m.m, Member::Mixin { .. })).then(|| (format!("{text}.{n}"), m.iter().any(generic)))
            });
            match found {
                Some(f) => f,
                None => return,
            }
        };
        // (Of `T[n]*` a pointer, of a struct itself.)
        let raw = matches!(made, Expr::Index { .. }) || matches!(made, Expr::Call { callee, .. } if matches!(**callee, Expr::Index { .. }));
        let of = match t {
            Ty::Ptr(s) if !raw => (**s).clone(),
            Ty::Array(..) => {
                return self.refuse(q, format!("`new:{text}`: NewBF cannot make an array through a mixin: `new:{text} T[n]*` it can"));
            }
            t => t.clone(),
        };
        // (`new:M! T()`, `new:M! List<T>()`: as it is written there.)
        let as_said = || match made {
            Expr::Call { callee, .. } if matches!(**callee, Expr::Ident(_) | Expr::Generic { .. } | Expr::Member { .. }) => Some(self.text(callee.span()).to_string()),
            _ => None,
        };
        let targs = match (generic, self.written(&of).or_else(as_said)) {
            (false, _) => String::new(),
            (true, Some(w)) => format!("<{w}>"),
            (true, None) => return self.refuse(q, format!("`new:{text}`: NewBF does not tell the type made here: write it")),
        };
        self.put(q, format!("({name}!{targs}(__newbf_size, __newbf_align))"));
    }

    /// N42: `new [&] () => A ~ B`: `B` is a second lambda, that the corlib
    /// calls when the first one's captures are freed.
    fn lambda_end(&mut self, args: &'a [Expr], want: &Ty) -> Val {
        let [made, Expr::Lambda { body, span: at, .. }] = args else { return Val::unknown() };
        let Expr::Prefix { operand, kw, .. } = made else { return Val::unknown() };
        let (Some(w), Ty::Fn { dlg: true, .. }) = (self.written(want), want) else {
            self.refuse(made.span(), "NewBF does not tell the type of this delegate, which has a destructor: give it a variable of its type".to_string());
            return Val::unknown();
        };
        let v = self.expr(made, want);
        self.lambda(&[], body, &Ty::Fn { dlg: true, ret: Rc::new(Ty::Void), params: Rc::new([]), outs: super::ty::Outs::default() });
        let word = if matches!(kw, PrefixKw::New) { "new" } else { "scope" };
        let head = self.src.get(made.span().lo as usize..operand.span().lo as usize).unwrap_or("");
        let cap = head.find('[').map_or("", |i| head[i..].trim_end());
        // (The mark: it has captures to free even where it has none.)
        let lo = made.span().lo;
        self.edit(lo, format!("__NewBFLambdaEnd.Of<{w}>({}{w}*/", super::NOTE));
        let after = lo + head.find('[').or_else(|| head.find(word).map(|i| i + word.len())).unwrap_or(0) as u32;
        self.edit(after, "/*~*/".into());
        self.put(Span { lo: made.span().hi, hi: at.lo, ..*at }, format!("), {}delegate void()*/new {cap} () => ", super::NOTE));
        self.edit(at.hi, "))".into());
        v
    }

    /// N42: `new T[n]*(a, b)`: `__NewBFFill.Of<T>(new T[n]*, new T[](a, b))`.
    fn fill(&mut self, whole: Span, made: &'a Expr, t: &Ty) {
        let Expr::Call { callee, args, span } = made else { return };
        let Expr::Index { span: at, args: dims, .. } = &**callee else { return };
        if !self.text(*at).ends_with('*') {
            return;
        }
        let (args, rest) = match args.split_last() {
            Some((Expr::Ident(s), rest)) if self.text(*s) == "?" => (rest, true),
            _ => (&args[..], self.text(*span).trim_end_matches(')').trim_end().ends_with(',')),
        };
        if let [n] = &dims[..]
            && let Some(n) = self.const_int(n)
        {
            let given = args.len() as i128;
            if given > n {
                self.refuse(args[n.max(0) as usize].span(), format!("too many elements, {} more than there is room for", given - n));
            } else if given < n && !rest {
                self.refuse(*span, format!("too few elements, {} more are expected: end with `, ?)` to leave the rest", n - given));
            }
        }
        let Some(w) = (if let Ty::Ptr(t) = t { self.written(t) } else { None }) else {
            return self.refuse(*at, "NewBF does not tell the type of these elements".to_string());
        };
        let (Some(first), Some(last)) = (args.first(), args.last()) else { return };
        self.edit(whole.lo, format!("__NewBFFill.Of<{w}>("));
        self.put(Span { lo: at.hi, hi: first.span().lo, ..*at }, format!(", new {w}[]("));
        self.put(Span { lo: last.span().hi, ..*span }, "))".into());
    }

    fn prefix(&mut self, kw: PrefixKw, operand: &'a Expr, want: &Ty) -> Val {
        match kw {
            PrefixKw::New | PrefixKw::Scope | PrefixKw::Append => {
                // `T(new => OnB)`: this object's `OnB`, which lowering knows
                // where the type is written beside it.
                if let Expr::Lambda { span, params, body, .. } = operand
                    && params.is_empty()
                    && self.text(*span).starts_with("=>")
                    && let Stmt::Expr { expr: Expr::Ident(s), .. } = &**body
                    && !self.method.is_static
                    && !self.locals.iter().any(|l| l.name == self.text(*s))
                    && let Some(id) = self.place.decl
                    && self.ix.decls[id].is(TypeKind::Class)
                {
                    let this = self.this();
                    let found = self.ix.methods(&this.ty, self.text(*s));
                    if !found.is_empty() && found.iter().all(|m| matches!(m.m, Member::Method { modifiers, .. } if !has(modifiers, Modifier::Static))) {
                        self.edit(s.lo, "this.".into());
                    }
                }
                self.create(operand, want)
            }
            PrefixKw::Box => {
                let v = self.expr(operand, &Ty::Unknown);
                // N43: `scope box Square()` as an `IShape` that it is not.
                if let Ty::Named(i, args) = want
                    && self.ix.decls[*i].is(TypeKind::Interface)
                    && self.quiet == 0
                {
                    let no = match &v.ty {
                        Ty::Named(f, _) if self.ix.decls[*f].is_value() => {
                            self.ix.derives(*f, *i) == Tri::No || self.ix.of_others(&v.ty, *i, args)
                        }
                        Ty::Prim(p) => !self.ix.number_lists(*p, *i, args),
                        _ => false,
                    };
                    let (t, w) = (self.ix.show(&v.ty), self.ix.show(want));
                    if no && self.ix.files[self.ix.decls[*i].file].user {
                        self.refuse(operand.span(), format!("cannot convert `{t}` to `{w}`"));
                    } else if no {
                        self.refuse(operand.span(), format!("`{t}` cannot be boxed as `{w}` in NewBF yet"));
                    }
                }
                if matches!(v.ty, Ty::Ptr(_)) && self.quiet == 0 {
                    self.ptr_object(&v, operand.span());
                } else if !matches!(v.ty, Ty::Array(..)) {
                    self.name_it(operand, &v.ty);
                }
                // (N45: a `bool` or a `void*` was made of its address.)
                match want {
                    Ty::Named(i, _) if self.ix.decls[*i].is_ref() => Val::unknown(),
                    w if self.no_function(w) || matches!(w, Ty::Fn { .. }) => Val::of(self.ix.corlib_ty("Object")),
                    _ => Val::unknown(),
                }
            }
            PrefixKw::Delete => {
                let v = self.expr(operand, &Ty::Unknown);
                let value = match &v.ty {
                    Ty::Prim(_) | Ty::Tuple(_) | Ty::Sized(..) | Ty::Nullable(_) => true,
                    Ty::Named(i, _) => self.ix.decls[*i].is_value(),
                    _ => false,
                };
                if value && self.quiet == 0 {
                    let t = self.ix.show(&v.ty);
                    self.refuse(operand.span(), format!("cannot delete a `{t}`: it is a value, and nothing made with `new`"));
                }
                // (An array is freed from its length on.)
                if matches!(v.ty, Ty::Array(..)) && !matches!(operand, Expr::Ident(_)) {
                    self.note(operand, &v.ty);
                }
                Val::of(Ty::Void)
            }
            PrefixKw::Ref | PrefixKw::Out | PrefixKw::Mut => {
                if self.binds_out(operand) {
                    return Val::unknown();
                }
                let v = self.expr(operand, &Ty::Unknown);
                if kw != PrefixKw::Mut {
                    self.modify(operand);
                }
                Val::of(v.ty)
            }
            PrefixKw::In => self.expr(operand, want),
            PrefixKw::Params => {
                self.expr(operand, &Ty::Unknown);
                Val::unknown()
            }
            PrefixKw::Sizeof | PrefixKw::Alignof | PrefixKw::Strideof => {
                Val { constant: true, ..Val::of(Ty::Prim(Prim::Int)) }
            }
            PrefixKw::Typeof => Val::of(self.ix.corlib_ty("Type")),
            PrefixKw::Default => {
                let of = self.type_expr(operand);
                if let (None, Expr::Ident(s)) = (&of, operand) {
                    self.no_type(*s, *s);
                }
                of.map_or_else(Val::unknown, Val::of)
            }
            PrefixKw::Nameof | PrefixKw::Comptype => Val::unknown(),
        }
    }

    /// `out var x`, `out int x`: whether it declares its name.
    fn binds_out(&mut self, e: &'a Expr) -> bool {
        let Expr::Ident(s) = e else { return false };
        if self.after_word(*s, "let") || self.after_word(*s, "var") {
            let kind = if self.after_word(*s, "let") { LocalKind::Let } else { LocalKind::Var };
            if !self.locals.iter().any(|l| l.name == self.text(*s) && l.at == s.lo) {
                self.bind(self.text(*s), Val::unknown(), kind);
                if let Some(l) = self.locals.last_mut() {
                    l.at = s.lo;
                }
            }
            return true;
        }
        if let Some(n) = self.name_after(*s) {
            self.bind(n, Val::unknown(), LocalKind::Var);
            return true;
        }
        false
    }

    /// `new T(…)`, `scope T[n]`, `new .(…)`.
    /// The elements of a `new T[n]`; those of `new .[n]` are written there.
    fn made_elem(&mut self, base: &'a Expr, want: &Ty) -> Ty {
        if let Expr::DotIdent { name, span } = base
            && self.text(*name) == "."
        {
            let (Ty::Array(e, 1) | Ty::Ptr(e)) = want else { return Ty::Unknown };
            if let Some(t) = self.written(e) {
                self.put(*span, t);
            }
            return (**e).clone();
        }
        self.elem_type(base)
    }

    /// N42: the variable that `M!(int n)`, `M!(var n)` and `M!(out T n)`
    /// declare: where its type or `var` starts, its name and, where it is
    /// written, its type.
    fn mixin_declares(&mut self, a: &'a Expr) -> Option<(u32, Span, Option<Ty>)> {
        let a = if let Expr::Prefix { kw: PrefixKw::Out, operand, .. } = a { operand } else { a };
        if let Expr::Ident(s) = a
            && self.declares(a)
        {
            let before = self.src.get(..s.lo as usize)?.trim_end();
            return Some((before.len() as u32 - 3, *s, None));
        }
        if !matches!(a, Expr::Ident(_) | Expr::Generic { .. } | Expr::Member { .. }) {
            return None;
        }
        let n = self.name_after(a.span())?;
        let t = self.type_expr(a)?;
        let lo = a.span().hi + self.src[a.span().hi as usize..].find(n)? as u32;
        Some((a.span().lo, Span { lo, hi: lo + n.len() as u32, ..a.span() }, Some(t)))
    }

    /// Bind what the arguments of a mixin declare, and write each as `out var`
    /// with its type before its name, as lowering has it.
    fn mixin_declared(&mut self, c: Option<(&Cand<'a>, &[Val])>, args: &'a [Expr]) {
        for (k, a) in args.iter().enumerate() {
            let Some((lo, n, t)) = self.mixin_declares(a) else { continue };
            let told = c.and_then(|(c, vals)| Some(c.tys.get(k)?.subst(&self.bind_targs(c, vals))));
            let t = t.or(told).unwrap_or(Ty::Unknown);
            let kind = if self.src[lo as usize..].starts_with("let") { LocalKind::Let } else { LocalKind::Var };
            match self.written(&t) {
                Some(w) => {
                    let out = if matches!(a, Expr::Prefix { .. }) { "" } else { "out " };
                    self.put(Span { lo, hi: n.lo, ..n }, format!("{out}var /*:{w}*/"));
                }
                None => self.refuse(n, format!("the type of `{}` is not told here: write it before the name", self.text(n))),
            }
            self.bind(self.text(n), Val::of(t), kind);
        }
    }

    /// N44: the same of one inside a method.
    fn local_mixin_gives(&mut self, params: &'a [Param], body: &'a Stmt, vals: &[Val]) -> Val {
        let last = match body {
            Stmt::Block { stmts, .. } => match stmts.split_last() {
                Some((Stmt::Expr { expr, .. }, rest))
                    if !self.src.get(expr.span().hi as usize..).is_some_and(|r| r.trim_start().starts_with(';')) => (rest, expr),
                _ => return Val::unknown(),
            },
            Stmt::Expr { expr, .. } => (&[][..], expr),
            _ => return Val::unknown(),
        };
        if params.len() != vals.len() {
            return Val::unknown();
        }
        let n = self.locals.len();
        self.quiet += 1;
        for (p, v) in params.iter().zip(vals) {
            if let Some(n) = p.name {
                let t = self.ix.ty(&p.ty, &self.place);
                let t = if t.is_unknown() { v.ty.clone() } else { t };
                self.bind(n.text(self.src), Val::of(t), LocalKind::Var);
            }
        }
        last.0.iter().for_each(|s| self.stmt(s));
        let v = self.expr(last.1, &Ty::Unknown);
        self.quiet -= 1;
        self.locals.truncate(n);
        if v.ty == Ty::Null { Val::unknown() } else { Val { constant: v.untyped, k: v.k, ..Val::of(v.ty) } }
    }

    /// What a mixin's body ends with, of these arguments.
    fn mixin_gives(&mut self, callee: &'a Expr, type_args: &'a [Type], args: &'a [Expr], vals: &[Val], end: u32) -> Val {
        if self.quiet > 12 {
            return Val::unknown();
        }
        self.known_args(type_args);
        let (core, targs) = match callee {
            Expr::Generic { base, args, .. } => (&**base, args.iter().map(|a| self.ix.ty(a, &self.place)).collect::<Vec<_>>()),
            c => (c, type_args.iter().map(|a| self.ix.ty(a, &self.place)).collect()),
        };
        if let Expr::Ident(s) = core
            && let Some((params, body)) = self.find_local(self.text(*s)).and_then(|l| l.mixin)
        {
            return self.local_mixin_gives(params, body, vals);
        }
        let mems = match core {
            Expr::Ident(s) => self.bare_members(self.text(*s)).map(|m| m.0).unwrap_or_default(),
            Expr::Member { base, name, .. } => {
                let on = match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                    Ty::Meta(t) | Ty::Ptr(t) => (*t).clone(),
                    t => t,
                };
                self.ix.members(&on, self.text(*name)).0
            }
            _ => Vec::new(),
        };
        let cands: Vec<Cand<'a>> = mems
            .into_iter()
            .filter_map(|m| match m.m {
                Member::Mixin { params, .. } => Some(self.cand(m, params, None, &targs)),
                _ => None,
            })
            .collect();
        // N43: what is given has the type that the one mixin of the name says.
        if let [c] = &cands[..]
            && self.quiet == 0
            && c.gps.is_empty()
            && !Self::variadic(c)
        {
            for (k, (v, a)) in vals.iter().zip(args).enumerate() {
                // N45: `Give!(=> M)` of a `var`: an address came out of it.
                let method = self.binds_method(a) && self.names_no_value(a);
                let any = c.params.get(k).is_some_and(|p| p.ty.span().text(self.ix.src(c.mem.part.file)) == "var");
                if any && (matches!(a, Expr::DotIdent { .. }) || v.ty == Ty::Null) {
                    let t = self.text(a.span());
                    self.refuse(a.span(), format!("`{t}` has no type of its own for a `var`: write its type before it"));
                }
                if any && (method || matches!(crate::lower::lambda_core(a), Expr::Lambda { .. }))
                {
                    let what = if method { "a method" } else { "a lambda" };
                    self.refuse(a.span(), format!("{what} has no type of its own for a `var`: put it in a variable of a `function` or `delegate` type first"));
                }
                if let (Some(t), Some(p)) = (c.tys.get(k), c.params.get(k))
                    && p.modifier.is_none()
                    && !matches!(a, Expr::Named { .. })
                    && self.ix.converts(v, t, self.place.decl) == Tri::No
                {
                    let m = self.no_conversion(v, t);
                    self.refuse(a.span(), m);
                }
            }
        }
        // `Sum!(1, 2)` of `mixin Sum(params int[] a)`: lowering is given the array.
        if let [c] = &cands[..]
            && Self::variadic(c)
            && vals.len() + 1 >= c.params.len()
        {
            let fixed = c.params.len() - 1;
            let map = self.bind_targs(c, vals);
            match args.get(fixed) {
                Some(Expr::Prefix { kw: PrefixKw::Params, span, operand, .. }) => {
                    self.put(Span { hi: operand.span().lo, ..*span }, String::new());
                }
                first => {
                    let elem = match c.tys[fixed].subst(&map) {
                        Ty::Array(e, 1) => (*e).clone(),
                        Ty::Named(_, a) if a.len() == 1 => a[0].clone(),
                        _ => Ty::Unknown,
                    };
                    let whole = vals.len() == c.params.len() && matches!(vals[fixed].ty, Ty::Array(..));
                    if let Some(t) = self.written(&elem).filter(|_| !whole) {
                        match (first, args.last()) {
                            (Some(a), Some(z)) => self.wrap(Span { hi: z.span().hi, ..a.span() }, format!("scope {t}[]("), ")"),
                            _ => self.edit(end - 1, format!("{}scope {t}[0]", if args.is_empty() { "" } else { ", " })),
                        }
                    }
                }
            }
        }
        let takes = |c: &Cand<'a>| {
            let rest = c.params.get(vals.len()..);
            rest.is_some_and(|r| r.iter().all(|p| p.default.is_some())) || Self::variadic(c) && vals.len() + 1 >= c.params.len()
        };
        let cands: Vec<Cand<'a>> = cands.into_iter().filter(takes).collect();
        let c = match &cands[..] {
            [c] => c,
            // (What a `T` is, lowering finds in each body.)
            _ if vals.iter().any(|v| v.ty.is_unknown() || matches!(v.ty, Ty::Param(_)))
                && cands.iter().filter(|c| self.fit(c, args, vals) != Tri::No).count() > 1 =>
            {
                self.mixin_declared(None, args);
                return Val::unknown();
            }
            _ => match self.resolve_call(&cands, args, vals, false, "", core.span()).or_else(|| self.choose(&cands, vals)) {
                Some(i) => {
                    // Lowering is told which of the type's it is.
                    let place = |c: &Cand<'a>| (c.mem.part.file, c.mem.m.span().lo);
                    let before = |c: &&Cand<'a>| c.mem.owner == cands[i].mem.owner && place(c) < place(&cands[i]);
                    let k = cands.iter().filter(before).count();
                    let at = core.span().hi.max(callee.span().hi);
                    let bang = self.src.get(at as usize..).and_then(|r| r.find('!')).unwrap_or(0) as u32;
                    self.edit(at + bang + 1, format!("/*#{k}*/"));
                    &cands[i]
                }
                None => {
                    self.mixin_declared(None, args);
                    return Val::unknown();
                }
            },
        };
        self.mixin_declared(Some((c, vals)), args);
        if self.ix.log.is_some() {
            self.saw_called(core.span(), c, args, &self.bind_targs(c, vals), true);
            self.saw_cands(std::slice::from_ref(c), self.text(core.span()), args, 0, Some(0));
        }
        // (What its body asks for of its `T`s.)
        if targs.is_empty() && !c.gps.is_empty() && self.ix.files[c.mem.part.file].user {
            let map = self.bind_targs(c, vals);
            let told: Option<Vec<String>> = c.gps.iter().map(|g| self.written(&map.iter().find(|(n, _)| n == g)?.1)).collect();
            let after = self.src.get(core.span().hi as usize..).unwrap_or("");
            if let (Some(told), Some(bang)) = (told, after.find('!')) {
                self.edit(core.span().hi + bang as u32 + 1, format!("/*<{}>*/", told.join(", ")));
            }
        }
        if targs.is_empty()
            && let Member::Mixin { constraints, name, .. } = c.mem.m
            && !constraints.is_empty()
            && self.ix.files[c.mem.part.file].user
        {
            let map = self.bind_targs(c, vals);
            let mut at = self.ix.place_in(c.mem.owner, c.mem.part);
            at.gps.extend(c.gps.iter().copied());
            let n = name.text(self.ix.src(c.mem.part.file));
            self.unmet(constraints, c.mem.part.file, &at, &map, n, core.span());
        }
        // A parameter that is a `Span<T>` takes an array as one.
        let map = self.bind_targs(c, vals);
        for (k, a) in args.iter().enumerate().take(c.tys.len()) {
            let t = c.tys[k].subst(&map);
            let tail = Self::variadic(c) && k + 1 == c.tys.len();
            if self.ix.is_corlib(&t, "Span") && (tail || matches!(vals[k].ty, Ty::Array(..) | Ty::Sized(..))) && let Some(t) = self.written(&t) {
                let a = match a {
                    Expr::Prefix { kw: PrefixKw::Params, operand, .. } => operand,
                    a => a,
                };
                let z = if tail { args.last().map_or(a.span().hi, |z| z.span().hi) } else { a.span().hi };
                self.wrap(Span { hi: z, ..a.span() }, format!("(({t})("), "))");
            }
        }
        let m = &c.mem;
        let Member::Mixin { params, body, .. } = m.m else { return Val::unknown() };
        let mut map: Vec<(&'a str, Ty)> = if targs.is_empty() { self.bind_targs(c, vals) } else { c.gps.iter().copied().zip(targs).collect() };
        map.extend(m.map.iter().cloned());
        let mut at = self.ix.place_in(m.owner, m.part);
        at.gps.extend(c.gps.iter().copied());
        let src = self.ix.src(m.part.file);
        let was = (
            std::mem::replace(&mut self.place, at),
            std::mem::replace(&mut self.src, src),
            std::mem::take(&mut self.locals),
            std::mem::take(&mut self.method),
            std::mem::take(&mut self.outs),
        );
        self.quiet += 1;
        for ((p, t), v) in params.iter().zip(&c.tys).zip(vals) {
            if let Some(n) = p.name {
                let t = if t.is_unknown() && !matches!(t, Ty::Param(_)) || matches!(t, Ty::Param(_)) { v.ty.clone() } else { t.subst(&map) };
                self.bind(n.text(src), Val::of(t), LocalKind::Var);
            }
        }
        for (p, t) in params.iter().zip(&c.tys).skip(vals.len()) {
            if let Some(n) = p.name {
                self.bind(n.text(src), Val::of(t.subst(&map)), LocalKind::Var);
            }
        }
        let v = match body {
            MethodBody::Block(Stmt::Block { stmts, .. }) => match stmts.split_last() {
                Some((Stmt::Expr { expr, .. }, rest))
                    if !src.get(expr.span().hi as usize..).is_some_and(|r| r.trim_start().starts_with(';')) =>
                {
                    rest.iter().for_each(|s| self.stmt(s));
                    self.expr(expr, &Ty::Unknown)
                }
                // (Nothing, unless it leaves or is a block's value.)
                Some((Stmt::Expr { .. } | Stmt::If { .. } | Stmt::Local { .. } | Stmt::While { .. } | Stmt::For { .. } | Stmt::ForEach { .. }, _)) | None => {
                    Val::of(Ty::Void)
                }
                _ => Val::unknown(),
            },
            MethodBody::Expr(e) => self.expr(e, &Ty::Unknown),
            _ => Val::unknown(),
        };
        self.quiet -= 1;
        (self.place, self.src, self.locals, self.method, self.outs) = was;
        let t = v.ty.subst(&map);
        // (A constant may be taken for a type of its own; what is written
        // there is the mixin's.)
        // (N42: the caller's own `T`, where the mixin has none of that name.)
        let own = matches!(&t, Ty::Param(n) if !c.gps.contains(&&**n) || map.iter().any(|(g, of)| *g == &**n && *of == t));
        match t {
            t if t.is_unknown() && !own || t == Ty::Null => Val::unknown(),
            t => Val { constant: v.untyped, k: v.k, ..Val::of(t) },
        }
    }

    fn create(&mut self, operand: &'a Expr, want: &Ty) -> Val {
        // `new T()..M(1)` is the `T`.
        if let Expr::Call { callee, args, span } = operand
            && let Expr::Member { base, name, .. } = &**callee
            && self.before(*name).ends_with("..")
        {
            self.quietly(|c| c.call_gives(*span, callee, args, &Ty::Unknown));
            if self.ix.log.is_some() {
                let on = self.quietly(|c| c.create(base, want));
                self.saw_cascade(&on, base, callee, *name, args);
            }
            // N47: `String s = scope .()..Append(t);`
            if let (Expr::Call { callee: made, .. }, Ty::Named(id, _)) = (&**base, want)
                && matches!(&**made, Expr::DotIdent { name, .. } if self.text(*name) == ".")
                && self.ix.decls[*id].is_ref()
                && let Some(w) = self.written(want)
            {
                self.put(made.span(), w);
            }
            return self.create(base, want);
        }
        match operand {
            Expr::Prefix { kw: PrefixKw::Box, .. } => self.expr(operand, want),
            Expr::Initializer { base, entries, .. } => {
                let v = self.create(base, want);
                let on = match &v.ty {
                    Ty::Ptr(t) => (**t).clone(),
                    t => t.clone(),
                };
                self.entries(&on, entries);
                v
            }
            Expr::Call { callee, args, span } => {
                // `new int[](1, 2)`, `new int[4](…)`
                if let Expr::Index { base, args: dims, span: at } = &**callee {
                    let t = self.made_elem(base, want);
                    // (`[,]` is one name, `,`.)
                    let commas = dims.iter().all(|d| matches!(d, Expr::Ident(n) if self.text(*n).trim() == ","));
                    let rank = if commas {
                        let text = self.text(*at);
                        text[text.rfind('[').unwrap_or(0)..].matches(',').count() + 1
                    } else {
                        dims.len()
                    };
                    for d in dims.iter().filter(|_| !commas) {
                        self.expr(d, &Ty::Unknown);
                    }
                    for a in args {
                        if !t.is_unknown() && rank < 2 { self.want_item(a, &t) } else { self.expr(a, &Ty::Unknown); };
                    }
                    if self.gives_ptr(callee) {
                        return Val::of(Ty::Ptr(Rc::new(t)));
                    }
                    return if t.is_unknown() && !matches!(t, Ty::Param(_)) { Val::unknown() } else { Val::of(Ty::Array(Rc::new(t), rank.max(1) as u32)) };
                }
                let t = match &**callee {
                    Expr::DotIdent { name, .. } if self.text(*name) == "." => match want {
                        // (Lowering knows no pointer a `.` stands for.)
                        Ty::Ptr(t) if matches!(**t, Ty::Named(..) | Ty::Prim(_)) => {
                            if let Some(w) = self.written(t) {
                                self.put(callee.span(), w);
                            }
                            (**t).clone()
                        }
                        t => t.clone(),
                    },
                    c => match self.type_expr(c) {
                        Some(t) => t,
                        None => {
                            self.no_made_type(c);
                            Ty::Unknown
                        }
                    },
                };
                let Ty::Named(id, _) = &t else {
                    // `Sum(scope .(1, 2))` of an `int[]`.
                    if let (Expr::DotIdent { span, .. }, Ty::Array(e, 1), false) = (&**callee, &t, false)
                        && !matches!(**e, Ty::Fn { .. })
                        && let Some(w) = self.written(&t)
                    {
                        self.put(*span, w);
                    }
                    // N45: `scope .()` of an `int?`, a `function` and a `void*`.
                    if matches!(&**callee, Expr::DotIdent { .. }) && matches!(t, Ty::Prim(_) | Ty::Nullable(_) | Ty::Fn { .. } | Ty::Sized(..) | Ty::Tuple(_) | Ty::Void | Ty::Ptr(_)) && !matches!(want, Ty::Ptr(w) if matches!(**w, Ty::Prim(_))) {
                        self.refuse(*span, format!("`.` cannot be made here: what is wanted is a `{}`, and no object", self.ix.show(want)));
                        return Val::unknown();
                    }
                    if matches!(t, Ty::Prim(_)) && !args.is_empty() {
                        self.refuse(*span, format!("`{}` takes no arguments here: `new {0}()` is one that is 0", self.ix.show(&t)));
                    }
                    for a in args {
                        match &t {
                            Ty::Array(e, 1) => self.want_item(a, e),
                            _ => {
                                self.expr(a, &Ty::Unknown);
                            }
                        };
                    }
                    return if matches!(t, Ty::Array(..)) { Val::of(t) } else { Val::unknown() };
                };
                self.makes_abstract(*id, *span);
                self.construct(&t, args, *span);
                self.made(t)
            }
            Expr::Index { base, args, .. } => {
                let t = self.made_elem(base, want);
                for d in args {
                    self.want(d, &Ty::Prim(Prim::Int));
                }
                if self.gives_ptr(operand) {
                    return Val::of(Ty::Ptr(Rc::new(t)));
                }
                if t.is_unknown() && !matches!(t, Ty::Param(_)) { Val::unknown() } else { Val::of(Ty::Array(Rc::new(t), args.len().max(1) as u32)) }
            }
            Expr::Lambda { .. } => self.expr(operand, want),
            Expr::DotIdent { .. } | Expr::Ident(_) | Expr::Member { .. } | Expr::Generic { .. } => Val::unknown(),
            Expr::Interp { .. } => self.expr(operand, want),
            _ => {
                self.quietly(|c| c.expr(operand, &Ty::Unknown));
                Val::unknown()
            }
        }
    }

    /// N41: the type `decltype(e)` stands for, written in its place.
    pub fn decltype(&mut self, t: &'a Type) -> Option<Ty> {
        let Type::Computed { kind: newbf_parser::ComputedKind::Decltype, expr, span } = t else { return None };
        let v = self.quietly(|c| c.expr(expr, &Ty::Unknown));
        let w = self.written(&v.ty)?;
        self.put(*span, w);
        self.ix.decltypes.borrow_mut().insert((span.file.0, span.lo), v.ty.clone());
        Some(v.ty)
    }

    /// The `T` of `new T[n]`.
    fn elem_type(&mut self, e: &'a Expr) -> Ty {
        match e {
            Expr::TypeOf { ty, .. } => self.ix.ty(ty, &self.place),
            e => match self.type_expr(e) {
                Some(t) => t,
                None => {
                    if let Expr::Ident(s) = e {
                        self.in_sight(*s, 0);
                    }
                    self.no_made_type(e);
                    Ty::Unknown
                }
            },
        }
    }

    /// `new T[n]*`: the elements alone. (The parser does not keep the star.)
    fn gives_ptr(&self, e: &Expr) -> bool {
        self.src.get(e.span().hi as usize..).is_some_and(|r| r.trim_start().starts_with('*')) || self.text(e.span()).ends_with('*')
    }

    /// What `new`, or `scope`, of a `t` gives: the object, or the address of
    /// the struct.
    fn made(&self, t: Ty) -> Val {
        match &t {
            Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Class) => Val::of(t),
            Ty::Named(i, _) if self.ix.decls[*i].is_value() => Val::of(Ty::Ptr(Rc::new(t))),
            _ => Val::unknown(),
        }
    }

    fn initializer(&mut self, base: &'a Expr, entries: &'a [Expr], want: &Ty) -> Val {
        let v = self.expr(base, want);
        let t = match &v.ty {
            Ty::Meta(t) => (**t).clone(),
            Ty::Unknown if matches!(base, Expr::DotIdent { name, .. } if self.text(*name) == ".") => want.clone(),
            Ty::Ptr(t) => (**t).clone(),
            t => t.clone(),
        };
        self.entries(&t, entries);
        match v.ty {
            Ty::Meta(t) => Val::of((*t).clone()),
            Ty::Unknown => Val::of(t),
            _ => v,
        }
    }

    fn entries(&mut self, t: &Ty, entries: &'a [Expr]) {
        for e in entries {
            match e {
                Expr::Assign { op: AssignOp::Assign, target, value, .. } => {
                    let field = match &**target {
                        Expr::Ident(s) => {
                            self.caret_entry(*s, t);
                            let (m, _) = self.ix.members(t, self.text(*s));
                            match m.first() {
                                Some(m) => {
                                    self.saw_member(*s, m, true);
                                    let m = m.clone();
                                    self.accessible(&m, *s, t);
                                    self.member_ty(&m)
                                }
                                None => Ty::Unknown,
                            }
                        }
                        _ => Ty::Unknown,
                    };
                    self.want(value, &field);
                }
                Expr::Assign { target, value, .. } => {
                    if let Expr::Ident(s) = &**target {
                        self.caret_entry(*s, t);
                        if let Some(m) = self.ix.members(t, self.text(*s)).0.first() {
                            self.saw_member(*s, m, true);
                        }
                    }
                    self.expr(value, &Ty::Unknown);
                }
                // `{ _.a = 1; }`
                Expr::Block { .. } => {
                    let n = self.locals.len();
                    self.bind("_", Val::of(t.clone()), LocalKind::Var);
                    self.expr(e, &Ty::Unknown);
                    self.locals.truncate(n);
                }
                // N43: `Dictionary<String, int>() { ("a", 1) }`.
                Expr::Tuple { elems, .. }
                    if elems.len() == 2 && matches!(t, Ty::Named(_, a) if a.len() == 2) && self.ix.is_corlib(t, "Dictionary") =>
                {
                    if let Ty::Named(_, a) = t {
                        for (e, t) in elems.iter().zip(a.iter()) {
                            self.want_item(e, t);
                        }
                    }
                }
                // `List<int>() { 1, 2 }`: its `Add`.
                e => {
                    let elem = match t {
                        Ty::Named(_, a) if self.ix.is_corlib(t, "List") || self.ix.is_corlib(t, "HashSet") => {
                            a.first().cloned().unwrap_or(Ty::Unknown)
                        }
                        Ty::Array(e, 1) | Ty::Sized(e, _) => (**e).clone(),
                        _ => Ty::Unknown,
                    };
                    self.want_item(e, &elem);
                }
            }
        }
    }

    /// `e`, one of the elements `elem` of a list: a lambda is written with
    /// its type.
    fn want_item(&mut self, e: &'a Expr, elem: &Ty) {
        self.note_lambda(e, elem);
        self.want(e, elem);
    }

    /// N43: `a << 70` of 64 bits.
    fn shifts(&mut self, op: BinOp, l: &Ty, r: &Val, at: Span) {
        if let (BinOp::Shl | BinOp::Shr, Ty::Prim(p), Some(n)) = (op, l, r.k)
            && p.is_int()
            && self.quiet == 0
            && !(0..8 * i128::from(p.size())).contains(&n)
        {
            let t = self.ix.show(l);
            self.refuse(at, format!("a `{t}` is not shifted by {n}: it has {} bits", 8 * p.size()));
        }
    }

    /// N43: the escapes of a literal: one that is none stayed as it is written.
    fn escapes(&mut self, s: Span) {
        let mut t = self.text(s);
        if t.starts_with('@') || self.quiet > 0 {
            return;
        }
        while let Some(i) = t.find('\\') {
            t = &t[i + 1..];
            match newbf_lexer::text::escape_char(t) {
                Some((_, n)) => t = &t[n..],
                None => return self.no_escape(s, t),
            }
        }
    }

    fn no_escape(&mut self, at: Span, rest: &str) {
        let c = rest.chars().next().unwrap_or(' ');
        let m = match c {
            'x' => "`\\x` wants two hexadecimal digits after it".to_string(),
            'u' => "`\\u` wants a character's number in braces after it, as `\\u{e9}`".to_string(),
            _ => format!("`\\{c}` stands for no character: write `\\\\` for a backslash"),
        };
        self.refuse(at, m);
    }

    /// Where lowering does not see what type a lambda is wanted as.
    fn note_lambda(&mut self, e: &'a Expr, elem: &Ty) {
        let elem = if let Ty::Nullable(t) = elem { t } else { elem };
        let mut core = e;
        while let Expr::Paren { inner: i, .. } | Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand: i, .. } = core {
            core = i;
        }
        // (N42: `() => 3` as well: it gave nothing where a 3 was wanted.)
        if matches!(core, Expr::Lambda { span, .. } if !self.text(*span).starts_with("=>"))
            && matches!(elem, Ty::Fn { .. })
            && let Some(t) = self.written(elem)
        {
            self.wrap(e.span(), format!("{}{t}*/", super::NOTE), ")");
        }
    }

    /// Whether `e` names a generic method of a type, or of the one around it.
    fn names_generic(&mut self, e: &'a Expr) -> Option<Vec<Mem<'a>>> {
        let e = if let Expr::Generic { base, .. } = e { &**base } else { e };
        let mems = match e {
            Expr::Ident(s) if self.find_local(self.text(*s)).is_none() => self.bare_members(self.text(*s)).map(|m| m.0),
            Expr::Member { base, name, .. } => match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                Ty::Meta(t) => Some(self.ix.methods(&t, self.text(*name))),
                t @ Ty::Named(..) => Some(self.ix.methods(&t, self.text(*name))),
                _ => None,
            },
            _ => None,
        };
        mems.filter(|m| !m.is_empty() && m.iter().all(|m| matches!(m.m, Member::Method { generic_params, .. } if !generic_params.is_empty())))
    }

    fn lambda(&mut self, names: &'a [Span], body: &'a Stmt, want: &Ty) -> Val {
        let (ret, tys) = match want {
            Ty::Fn { ret, params, .. } if params.len() == names.len() => ((**ret).clone(), Some(params.clone())),
            Ty::Fn { ret, .. } if names.is_empty() => ((**ret).clone(), None),
            _ => (Ty::Unknown, None),
        };
        let arrow = self.before_lambda_arrow(body);
        if let Ty::Fn { params, .. } = want
            && !arrow
            // (A tuple after `params` is several.)
            && !matches!(want, Ty::Fn { outs, .. } if outs.1)
            && params.len() != names.len()
            && self.quiet == 0
        {
            let (n, s) = (names.len(), if names.len() == 1 { "" } else { "s" });
            let m = format!("the lambda has {n} parameter{s}, and `{}` has {}", self.ix.show(want), params.len());
            self.refuse(names.first().copied().unwrap_or(body.span()), m);
        }
        // N43: `scope => Make<int>`: `scope (a) => Make<int>(a)`.
        if arrow
            && self.quiet == 0
            && let Ty::Fn { dlg: true, params, outs, .. } = want
            && !outs.1
            && outs.0.is_empty()
            && let Stmt::Expr { expr, .. } = body
            && let Some(mems) = self.names_generic(expr)
            && let Some(at) = self.src[..body.span().lo as usize].rfind("=>")
        {
            let all: Vec<String> = (0..params.len()).map(|i| format!("a{i}__")).collect();
            let all = all.join(", ");
            let targs = match expr {
                Expr::Generic { .. } => String::new(),
                _ => {
                    let vals: Vec<Val> = params.iter().map(|t| Val::of(t.clone())).collect();
                    let mut found = Vec::new();
                    for m in mems {
                        let Member::Method { params: ps, return_ty, .. } = m.m else { continue };
                        let c = self.cand(m.clone(), ps, Some(return_ty), &[]);
                        let map = self.bind_targs(&c, &vals);
                        if c.tys.len() == params.len()
                            && let Some(of) = c.gps.iter().map(|g| map.iter().find(|(n, t)| n == g && !t.is_unknown()).and_then(|(_, t)| self.written(t))).collect::<Option<Vec<_>>>()
                        {
                            found.push(of.join(", "));
                        }
                    }
                    let [of] = &found[..] else {
                        let (n, w) = (self.text(expr.span()), self.ix.show(want));
                        self.refuse(expr.span(), format!("no `{n}` is known to be a `{w}`: write its types, as in `{n}<int>`"));
                        return Val::of(want.clone());
                    };
                    format!("<{of}>")
                }
            };
            self.edit(at as u32, format!("({all}) "));
            self.edit(expr.span().hi, format!("{targs}({all})"));
            return Val::of(want.clone());
        }
        let n = self.locals.len();
        for (i, p) in names.iter().enumerate() {
            let ty = tys.as_ref().map_or(Ty::Unknown, |t| t[i].clone());
            self.bind(self.text(*p), Val::of(ty), LocalKind::Var);
            if let Some(l) = self.locals.last_mut() {
                l.lambda = true;
            }
            self.bound_is(What::Param);
        }
        let was = self.method.clone();
        self.method.ret = Some(ret.clone());
        self.method.nested = true;
        self.method.base = n;
        self.method.rets.clear();
        let gives = match body {
            // `=> M`, `=> dlg`: the method or the delegate itself.
            Stmt::Expr { expr, .. }
                if names.is_empty()
                    && matches!(expr, Expr::Ident(_) | Expr::Member { .. })
                    && (arrow
                        || matches!(want, Ty::Fn { params, .. } if !params.is_empty()) && self.names_no_value(expr)) =>
            {
                self.expr(expr, &Ty::Unknown);
                self.same_shape(expr, want);
                ret.clone()
            }
            Stmt::Expr { expr, .. } => {
                // N45: `() => () => 7`
                if matches!(ret, Ty::Fn { .. })
                    && self.quiet == 0
                    && matches!(crate::lower::lambda_core(expr), Expr::Lambda { .. })
                    && let Some(t) = self.written(&ret)
                {
                    self.wrap(expr.span(), format!("(({t})("), "))");
                }
                if ret == Ty::Void { self.expr(expr, &Ty::Unknown) } else { self.gives(expr, &ret) }.ty
            }
            s => {
                self.stmt(s);
                if !ret.is_unknown() && ret != Ty::Void && matches!(s, Stmt::Block { .. }) && self.quiet == 0 {
                    self.flow_inner(s, true, Vec::new());
                }
                let rets = std::mem::take(&mut self.method.rets);
                match &rets[..] {
                    [t, rest @ ..] if rest.iter().all(|r| r == t) => t.clone(),
                    _ => Ty::Unknown,
                }
            }
        };
        self.method = was;
        self.locals.truncate(n);
        match want {
            // What it returns is the method's to find.
            Ty::Fn { dlg, params, outs, .. } if ret.is_unknown() && !gives.is_unknown() => {
                Val::of(Ty::Fn { dlg: *dlg, ret: Rc::new(gives), params: params.clone(), outs: outs.clone() })
            }
            Ty::Fn { .. } => Val::of(want.clone()),
            _ => Val::unknown(),
        }
    }

    /// N43: whether one of the methods named by `e` can be a `want`.
    fn same_shape(&mut self, e: &'a Expr, want: &Ty) {
        let Ty::Fn { ret, params, outs, dlg } = want else { return };
        if self.quiet > 0 || want.is_open() || outs.1 || !outs.0.is_empty() {
            return;
        }
        let (mems, on_type) = match e {
            Expr::Ident(s) if self.find_local(self.text(*s)).is_none() => (self.bare_members(self.text(*s)).map(|m| m.0), false),
            Expr::Member { base, name, .. } => match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                Ty::Meta(t) => (Some(self.ix.methods(&t, self.text(*name))), true),
                t @ Ty::Named(..) => (Some(self.ix.methods(&t, self.text(*name))), false),
                _ => (None, false),
            },
            _ => (None, false),
        };
        let Some(mems) = mems.filter(|m| !m.is_empty()) else { return };
        self.which_overload(e, &mems, want);
        let (mut found, mut bound) = (None, None);
        for m in &mems {
            let Member::Method { params: ps, return_ty, generic_params, modifiers, .. } = m.m else { return };
            if !generic_params.is_empty() || ps.iter().any(|p| p.modifier.is_some()) || on_type && !has(modifiers, Modifier::Static) {
                return;
            }
            let c = self.cand(m.clone(), ps, Some(return_ty), &[]);
            // N45: a `function` is an address alone, and has no place for the
            // object (`F f = => obj.M;`).
            if !dlg && !has(modifiers, Modifier::Static) && c.tys.len() == params.len() && !matches!(params.first(), Some(Ty::Named(i, _)) if Some(*i) == Some(m.owner)) {
                bound = Some(self.ix.show(&self.ix.named(m.owner, Vec::new())));
                found = Some(String::new());
                continue;
            }
            // (`function int(A this, int)` takes the object first.)
            let takes_it = |t: &Ty| t.is_unknown() || matches!(t, Ty::Named(i, _) if self.ix.derives(*i, m.owner) != Tri::No) || matches!(t, Ty::Ptr(_));
            if !dlg && !has(modifiers, Modifier::Static) && c.tys.len() + 1 == params.len() && takes_it(&params[0]) {
                return;
            }
            let differs = |a: &Ty, b: &Ty| a != b && matches!((a, b), (Ty::Prim(_) | Ty::Void, Ty::Prim(_) | Ty::Void)) || matches!((a, b), (Ty::Prim(_) | Ty::Void, Ty::Named(..)) | (Ty::Named(..), Ty::Prim(_) | Ty::Void));
            let same_int = |a: &Ty, b: &Ty| matches!((a, b), (Ty::Prim(a), Ty::Prim(b)) if a.is_int() && b.is_int() && a.size() == b.size() && a.is_signed() == b.is_signed());
            if c.tys.len() == params.len()
                && !c.tys.iter().zip(params.iter()).chain([(&c.ret, &**ret)]).any(|(a, b)| differs(a, b) && !same_int(a, b))
            {
                return;
            }
            let of: Vec<String> = c.tys.iter().map(|t| self.ix.show(t)).collect();
            found = Some(format!("{}({})", self.ix.show(&c.ret), of.join(", ")));
        }
        if let Some(has) = found {
            let (name, want) = (self.text(e.span()), self.ix.show(want));
            let m = if let Some(t) = bound {
                format!("`{name}` is a method of a `{t}`, and a `{want}` has no place for the object: make it a `delegate`, or write a lambda that has the object from elsewhere")
            } else if mems.len() == 1 { format!("`{name}` is `{has}`, and no `{want}`") } else { format!("no `{name}` is a `{want}`") };
            self.refuse(e.span(), m);
        }
    }

    /// N43: `=> M` where `M` is overloaded: tell lowering which is meant, which
    /// knows no more of `List<function double(double)>` than that it holds
    /// addresses. (`scope => M` of a delegate has its own way.)
    fn which_overload(&mut self, e: &'a Expr, mems: &[Mem<'a>], want: &Ty) {
        if mems.len() < 2 {
            return;
        }
        if let Some(t) = self.written(want) {
            self.edit(e.span().lo, format!("/*:{t}*/"));
        }
    }

    /// The flow of a body inside the method's: `outs` are its own.
    fn flow_inner(&mut self, body: &'a Stmt, must_return: bool, outs: Vec<(&'a str, Ty)>) {
        let was = std::mem::replace(&mut self.outs, outs);
        self.flow(body, must_return);
        self.outs = was;
    }

    pub fn in_mixin(&self) -> bool {
        matches!(self.of, Some(Member::Mixin { .. }))
    }

    /// Whether the lambda of this body is `=> M`, with nothing before it.
    fn before_lambda_arrow(&self, body: &Stmt) -> bool {
        self.before(body.span()).strip_suffix("=>").is_some_and(|b| !b.trim_end().ends_with(')'))
    }

    /// The operator written between two places.
    fn op_text(&self, from: u32, to: u32) -> String {
        self.src.get(from as usize..to as usize).unwrap_or("").trim().to_string()
    }

    /// `.Case`, where another enum has a case of that name too: lowering,
    /// which knows enums by their values, is told which.
    fn say_enum(&mut self, at: Span, name: Span, want: &Ty) {
        if self.ix.twin_cases.contains(self.text(name)) {
            self.write_enum(at, name, want);
        }
    }

    /// N47: `F(b ? .A : .None)` and `F(.A | .B)`, read before it was known
    /// which `F` it is.
    fn name_cases(&mut self, e: &Expr, want: &Ty) {
        let e = crate::lower::strip_parens(e);
        for e in cases_of(e).into_iter().flatten() {
            match crate::lower::strip_parens(e) {
                Expr::DotIdent { name, span } => self.say_enum(*span, *name, want),
                e => self.name_cases(e, want),
            }
        }
    }

    /// Whether [`Self::name_cases`] would find one.
    fn names_cases(&self, e: &Expr) -> bool {
        let e = crate::lower::strip_parens(e);
        cases_of(e).into_iter().flatten().any(|e| matches!(crate::lower::strip_parens(e), Expr::DotIdent { .. }) || self.names_cases(e))
    }

    fn write_enum(&mut self, at: Span, name: Span, want: &Ty) {
        let want = match want {
            Ty::Nullable(t) => t,
            t => t,
        };
        let n = self.text(name);
        if self.quiet > 0 {
            return;
        }
        let Ty::Named(i, targs) = want else { return };
        let d = &self.ix.decls[*i];
        let has = |m: &Member, src: &str| matches!(m, Member::EnumCase { name, .. } if name.text(src) == n);
        if !targs.is_empty()
            || !d.gps.is_empty()
            || !d.is(TypeKind::Enum)
            || !d.parts.iter().any(|p| p.td.members.iter().any(|m| has(m, self.ix.src(p.file))))
        {
            return;
        }
        if let Some(t) = self.written(want)
            && !self.edits.iter().any(|e| e.at == at.lo && e.over == 0 && e.text == t)
        {
            self.edit(at.lo, t);
        }
    }

    /// `.Case`, `.sStatic` of the type wanted.
    fn dot(&mut self, name: Span, want: &Ty) -> Val {
        self.caret_dot(name, want);
        // (N45: of a pointer it is a member of what that points to.)
        let want = match want {
            Ty::Nullable(t) => t,
            Ty::Ptr(t) if matches!(**t, Ty::Named(..)) => t,
            t => t,
        };
        // N44: `int x = .MaxValue;`
        if let Ty::Prim(p) = want
            && let Some(m) = self.ix.members(&self.ix.corlib_ty(p.struct_name()), self.text(name)).0.first().cloned()
            && matches!(m.m, Member::Field { .. } | Member::Property { .. })
            && let Some(of) = self.written(want)
        {
            self.saw_member(name, &m, true);
            self.edit(name.lo - 1, of);
            return self.member_val(&m);
        }
        let Ty::Named(id, _) = want else {
            // (N45: whatever enum of the program has such a case.)
            if matches!(want, Ty::Prim(_) | Ty::Tuple(_) | Ty::Array(..) | Ty::Ptr(_) | Ty::Sized(..) | Ty::Fn { .. }) && self.text(name) != "." {
                let message = format!("`{}` has no `.{}`", self.ix.show(want), self.text(name));
                self.refuse(name, message);
            }
            return Val::unknown();
        };
        let (m, _) = self.ix.members(want, self.text(name));
        if let Some(m) = m.first() {
            self.saw_member(name, m, true);
        }
        match m.first().map(|m| m.m) {
            Some(Member::EnumCase { .. }) => {
                self.wants_payload(name, want);
                Val { constant: true, ..Val::of(want.clone()) }
            }
            Some(Member::Field { .. } | Member::Property { .. }) => {
                let m = m[0].clone();
                self.accessible(&m, name, want);
                if let Some(of) = self.apart_in(&m) {
                    self.edit(name.lo - 1, of.trim_end_matches('.').into());
                } else if self.ix.decls[*id].is(TypeKind::Enum)
                    && let Some(of) = self.written(want)
                {
                    // (`.Big` of an enum is a case to lowering.)
                    self.edit(name.lo - 1, of);
                }
                Val::of(self.member_ty(&m))
            }
            None => {
                // N47: of the types around it, as upstream looks on.
                let around: Vec<usize> = self.ix.chain(self.ix.decls[*id].outer).collect();
                for o in around {
                    let of = Ty::Named(o, [].into());
                    let m = self.ix.members(&of, self.text(name)).0.first().cloned();
                    if let Some(m) = m.filter(|m| self.ix.decls[o].gps.is_empty() && matches!(m.m, Member::Field { .. } | Member::Property { .. }) && has(modifiers(m.m), Modifier::Static))
                        && let Some(text) = self.written(&of)
                    {
                        self.saw_member(name, &m, true);
                        self.accessible(&m, name, &of);
                        self.edit(name.lo - 1, text);
                        return Val::of(self.member_ty(&m));
                    }
                }
                self.no_dot(name, *id, want);
                Val::unknown()
            }
            _ => Val::unknown(),
        }
    }

    /// A case with values is written with them.
    fn wants_payload(&mut self, name: Span, of: &Ty) {
        let n = self.text(name);
        if !self.any_values && self.payload(of, n).is_some_and(|p| p.iter().any(|t| *t != Ty::Void)) {
            let of = self.ix.show(of);
            self.refuse(name, format!("the case `{n}` of `{of}` has values: write them, `.{n}(…)`"));
        }
    }

    /// `.Nope` where a `want` is wanted.
    fn no_dot(&mut self, name: Span, id: usize, want: &Ty) {
        let d = &self.ix.decls[id];
        // (Of an enum that no attribute can add to, it is sure.)
        let whole = d.is(TypeKind::Enum) && self.ix.files[d.file].user && d.parts.iter().all(|p| p.td.attributes.is_empty());
        if whole
            && self.text(name) != "."
            && self.known_bases(want)
            && self.method.ret.as_ref() != Some(&Ty::Unknown)
            && self.ix.members(want, self.text(name)).0.is_empty()
            && self.ix.methods(want, self.text(name)).is_empty()
        {
            let message = format!("`{}` has no case `{}`", self.ix.show(want), self.text(name));
            return self.refuse(name, message);
        }
        if self.text(name) != "." && self.ix.methods(want, self.text(name)).is_empty() {
            let what = if d.is(TypeKind::Enum) { "case" } else { "static member" };
            // N45: lowering would take the case of that name that some enum has.
            // (`return .A;` of a `Result<Mode>` is taken.)
            let of_result = matches!(want, Ty::Named(_, a) if d.name == "Result" && a.iter().any(|t| matches!(t, Ty::Named(i, _) if self.ix.is_case(*i, self.text(name)))));
            let emitted = self.ix.files[d.file].user && d.parts.iter().any(|p| !p.td.attributes.is_empty());
            if (!d.is(TypeKind::Enum) || !self.ix.files[d.file].user) && !of_result && !emitted && self.known_bases(want) {
                let message = format!("`{}` has no {what} `{}`", self.ix.show(want), self.text(name));
                return self.refuse(name, message);
            }
            self.no_such(name, want, what);
        }
    }

    // ── names ───────────────────────────────────────────────────────

    pub fn find_local(&self, name: &str) -> Option<&Local<'a>> {
        let find = |n: &str, skip: usize| self.locals.iter().rev().filter(|l| l.name == n).nth(skip);
        // (N47: `@x` is the `x` that the last one hides.)
        find(name, 0).or_else(|| find(name.strip_prefix('@')?, 1))
    }

    /// N44: an instance method of an enum whose cases have no values: its
    /// `this` is a number to lowering, which finds no `F()` by itself.
    fn in_plain_enum(&self) -> bool {
        !self.method.is_static && self.place.decl.is_some_and(|d| self.ix.decls[d].is(TypeKind::Enum) && self.ix.is_typed_prim(d))
    }

    /// There, the member `m` read at `s` by its bare name is written with the
    /// `this.` that it has.
    fn this_of_enum(&mut self, m: &Mem<'a>, s: Span) {
        if self.in_plain_enum() && Some(m.owner) == self.place.decl && matches!(m.m, Member::Method { .. } | Member::Property { .. }) && !has(modifiers(m.m), Modifier::Static) {
            self.edit(s.lo, "this.".into());
        }
    }

    fn name(&mut self, s: Span) -> Val {
        let n = self.text(s);
        if n == "?" {
            return Val::unknown();
        }
        self.caret_name(s);
        if let Some(l) = self.find_local(n) {
            let v = l.val.clone();
            self.saw_local(s);
            if self.quiet == 0
                && let Some(i) = l.fault
            {
                let line = crate::lower::line_of(self.src, s);
                self.out[i].after.push(line);
                self.fault = Some(i);
            }
            return v;
        }
        if n == "Underlying" && self.in_plain_enum() && self.bare_member(n).is_none() {
            self.edit(s.lo, "this.".into());
            return Val::unknown();
        }
        if let Some((m, t)) = self.bare_member(n) {
            if self.ix.log.is_some() {
                self.saw_bare(s, &m);
            }
            self.this_of_enum(&m, s);
            if matches!(m.m, Member::Field { .. } | Member::Property { .. }) {
                self.accessible(&m, s, &t);
                if self.only_mut(&m) {
                    self.mut_of_this(&m, s);
                }
            }
            if let Some(of) = self.apart_in(&m) {
                self.edit(s.lo, of);
            }
            return self.member_val(&m);
        }
        self.saw_enumerator(s);
        let t = self.type_name(n);
        if matches!(t, Some(Ty::Named(..))) {
            self.in_sight(s, 0);
        }
        self.saw_type_at(&[n], &[], t.as_ref());
        self.write_self(s, t.as_ref());
        match t {
            Some(t) if matches!(t, Ty::Named(..)) && self.unalias(s, s, &t) => Val::of(Ty::Meta(Rc::new(t))),
            Some(t) => Val::of(Ty::Meta(Rc::new(t))),
            None => {
                self.in_sight(s, 0);
                if self.src[s.hi as usize..].starts_with('.') {
                    self.miscounted(s, 0);
                }
                Val::unknown()
            }
        }
    }

    /// `new Self()` and `Self.sN` in a generic type: `new Set<T>()`.
    fn write_self(&mut self, s: Span, t: Option<&Ty>) {
        if self.text(s) == "Self"
            && let Some(t @ Ty::Named(id, args)) = t
            && !args.is_empty()
            && !self.ix.decls[*id].is(TypeKind::Interface)
            && let Some(w) = self.written(t)
        {
            self.put(s, w);
        }
    }

    fn type_name(&self, n: &str) -> Option<Ty> {
        if let Some(p) = Prim::of(n) {
            return Some(Ty::Prim(p));
        }
        if self.place.gps.contains(&n) {
            return Some(Ty::Param(n.into()));
        }
        if n == "Self" {
            return match self.this().ty {
                Ty::Unknown => None,
                t => Some(t),
            };
        }
        match self.ix.named_here(n, &self.place) {
            Found::Ty(t) => Some(t),
            _ => None,
        }
    }

    /// A field, property or method named without its owner: of this type, its
    /// bases, the types around it, the globals, or a `using static`.
    pub fn bare_member(&self, n: &str) -> Option<(Mem<'a>, Ty)> {
        self.bare_members(n).and_then(|(m, t)| m.into_iter().next().map(|m| (m, t)))
    }

    pub fn bare_members(&self, n: &str) -> Option<(Vec<Mem<'a>>, Ty)> {
        self.ix.members_at(n, &self.place)
    }

    /// N43: `nameof(e)`: there is something of that name.
    fn named(&mut self, e: &'a Expr) {
        if !self.ix.files[self.place.file].user {
            return;
        }
        if self.ix.log.is_some() {
            self.saw_named(e);
        }
        match e {
            Expr::Ident(s) => {
                let n = self.text(*s);
                let space = || self.ix.decls.iter().any(|d| d.ns.split('.').any(|p| p == n));
                if n != "this"
                    && self.find_local(n).is_none()
                    && self.bare_members(n).is_none_or(|m| m.0.is_empty())
                    && !space()
                    && self.type_expr(e).is_none()
                {
                    self.refuse(*s, format!("there is nothing here that is named `{n}`"));
                }
            }
            Expr::Member { base, name, conditional: false, .. } => {
                let t = match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                    Ty::Meta(t) => (*t).clone(),
                    t => t,
                };
                if matches!(&t, Ty::Named(i, _) if self.ix.files[self.ix.decls[*i].file].user)
                    && self.ix.members(&t, self.text(*name)).0.is_empty()
                    && self.ix.methods(&t, self.text(*name)).is_empty()
                {
                    let m = format!("`{}` has no member `{}`", self.ix.show(&t), self.text(*name));
                    self.refuse(*name, m);
                }
            }
            _ => {}
        }
    }

    /// The declared type of a field, a property or an enum case.
    pub fn member_ty(&self, m: &Mem<'a>) -> Ty {
        let at = self.ix.place_in(m.owner, m.part);
        match m.m {
            Member::Field { is_event: true, ty, .. } => Ty::Event(Rc::new(self.ix.ty(ty, &at).subst(&m.map))),
            Member::Field { ty, .. } | Member::Property { ty, .. } => self.ix.ty(ty, &at).subst(&m.map),
            Member::EnumCase { .. } => {
                let args = self.ix.decls[m.owner].gps.iter().map(|g| Ty::Param((*g).into()).subst(&m.map)).collect();
                self.ix.named(m.owner, args)
            }
            _ => Ty::Unknown,
        }
    }

    /// The whole number a constant expression is.
    pub fn const_int(&self, e: &'a Expr) -> Option<i128> {
        self.ix.const_int(e, &self.place, &|n| self.find_local(n).map(|l| l.val.k), 0)
    }

    fn member_val(&mut self, m: &Mem<'a>) -> Val {
        let ty = self.member_ty(m);
        let mut v = Val::of(ty);
        v.constant = matches!(m.m, Member::EnumCase { .. });
        if let Member::Field { modifiers, init, .. } = m.m
            && has(modifiers, Modifier::Const)
        {
            v.k = init.as_ref().and_then(|e| self.ix.const_int(e, &self.ix.place_in(m.owner, m.part), &|_| None, 0));
            v.constant = v.k.is_none();
            v.lit = matches!(init, Some(Expr::Str(_)));
        }
        v
    }

    /// N43: whether `m`, a static field, a constant or the static constructor of
    /// the enum `id`, is written into a class of its own within it: lowering
    /// has an enum as a number or as its cases, with no place for more.
    fn apart(&self, m: &Member, id: usize) -> bool {
        let d = &self.ix.decls[id];
        d.is(TypeKind::Enum)
            && d.gps.is_empty()
            && self.ix.files[d.file].user
            && match m {
                Member::Field { .. } | Member::Constructor { .. } => true,
                // N45: `static int P { get; set; }`
                Member::Property { accessors, index_params, .. } => {
                    index_params.is_empty() && !accessors.is_empty() && accessors.iter().all(|a| matches!(a.body, MethodBody::None))
                }
                _ => false,
            }
            && (has(modifiers(m), Modifier::Static) || has(modifiers(m), Modifier::Const))
    }

    /// Where the member `m` of an enum is then: `E.__nbapart12.`
    fn apart_in(&self, m: &Mem<'a>) -> Option<String> {
        let (Member::Field { span, .. } | Member::Property { span, .. }) = m.m else { return None };
        if !self.apart(m.m, m.owner) {
            return None;
        }
        Some(format!("{}.{APART}{}.", self.written(&Ty::Named(m.owner, Rc::new([])))?, span.lo))
    }

    /// `b.name`
    /// N43: what is `static` is named after the type, and the rest after an
    /// object.
    fn standing(&mut self, m: &Mem<'a>, name: Span, base: &'a Expr, of_type: bool) {
        if !self.ix.files[self.place.file].user || !self.ix.files[m.part.file].user || matches!(base, Expr::This(_) | Expr::Base(_)) {
            return;
        }
        let mods = modifiers(m.m);
        let fixed = has(mods, Modifier::Static) || has(mods, Modifier::Const) && matches!(m.m, Member::Field { .. });
        let (n, of) = (self.text(name), self.ix.decls[m.owner].name);
        if matches!(m.m, Member::EnumCase { .. }) {
            if !of_type && !self.saw_the_type(base) {
                self.say(name, format!("`{n}` is a case of `{of}`: write `{of}.{n}`"), true);
            }
            return;
        }
        if fixed == of_type {
            return;
        }
        if of_type {
            self.say(name, format!("`{n}` of `{of}` is not `static`: it needs an object before it"), true);
        } else if self.saw_the_type(base) {
            // (`Tank.sCount`, where the property `Tank` is a `Tank`.)
        } else if !matches!(base, Expr::Ident(s) if self.type_expr(base).is_some() || self.text(*s) == of) {
            self.refuse(name, format!("`{n}` is static: write `{of}.{n}`"));
        }
    }

    fn member_of(&mut self, b: &Val, name: Span, base: &'a Expr) -> Val {
        if self.ix.log.is_some() {
            self.caret_member(b, base, name);
            self.saw_after_dot(b, base, name);
        }
        let n = self.text(name);
        let t = match &b.ty {
            Ty::Meta(t) => {
                // A nested type.
                if let Ty::Named(..) = &**t {
                    let (m, _) = self.ix.members(t, n);
                    if m.is_empty() {
                        return match self.type_expr_member(base, name) {
                            Some(t) => Val::of(Ty::Meta(Rc::new(t))),
                            // N42: `Outer<int>.Inner.F()`
                            None if self.ix.nests(t, n) => Val::unknown(),
                            None => {
                                if let Ty::Named(id, _) = &**t
                                    && self.ix.decls[*id].is(TypeKind::Enum)
                                {
                                    self.no_dot(name, *id, t);
                                }
                                self.no_such(name, t, "member");
                                Val::unknown()
                            }
                        };
                    }
                }
                (**t).clone()
            }
            Ty::Unknown => {
                // `Ns.Type`
                return match self.type_expr_member(base, name) {
                    Some(t) => Val::of(Ty::Meta(Rc::new(t))),
                    None => Val::unknown(),
                };
            }
            Ty::Ptr(t) => (**t).clone(),
            t => t.clone(),
        };
        match &t {
            Ty::Named(..) => {
                if self.face_only(name, base, &t) {
                    return Val::unknown();
                }
                let (m, _) = self.ix.members(&t, n);
                // (A property may share its name with a method, as the corlib's
                // `Length` does.)
                let at = m.iter().position(|m| matches!(m.m, Member::Field { .. } | Member::Property { .. })).unwrap_or(0);
                let alone = m.len() == 1 || at > 0;
                let Some(m) = m.into_iter().nth(at) else {
                    self.no_such(name, &t, "member");
                    return Val::unknown();
                };
                self.saw_member(name, &m, alone || !matches!(m.m, Member::Method { .. }));
                if matches!(m.m, Member::Field { .. } | Member::Property { .. }) {
                    let through = self.through(base, &t);
                    self.accessible(&m, name, &through);
                }
                self.standing(&m, name, base, matches!(b.ty, Ty::Meta(_)));
                if matches!(b.ty, Ty::Named(..)) && self.only_mut(&m) {
                    self.modify_value(base);
                }
                if let Some(of) = self.apart_in(&m) {
                    self.edit(name.lo, of.rsplit('.').nth(1).map(|n| format!("{n}.")).unwrap_or_default());
                }
                self.member_val(&m)
            }
            Ty::Nullable(inner) if matches!(b.ty, Ty::Nullable(_)) => match n {
                "HasValue" => Val::of(Ty::Prim(Prim::Bool)),
                "Value" => Val::of((**inner).clone()),
                _ => Val::unknown(),
            },
            Ty::Array(e, _) if matches!(n, "Ptr" | "IsEmpty") && !matches!(b.ty, Ty::Meta(_) | Ty::Ptr(_)) => {
                let (before, after, ty) = match (n, self.written(e)) {
                    ("IsEmpty", _) => ("(".to_string(), ".Count == 0)", Ty::Prim(Prim::Bool)),
                    (_, Some(t)) => (format!("(({t}*)"), ")", Ty::Ptr(e.clone())),
                    _ => return Val::unknown(),
                };
                self.edit(base.span().lo, before);
                self.put(Span { lo: base.span().hi, ..name }, after.into());
                Val::of(ty)
            }
            Ty::Array(..) if matches!(n, "Count" | "Length") && !matches!(b.ty, Ty::Meta(_)) => Val::of(Ty::Prim(Prim::Int)),
            Ty::Sized(..) if matches!(n, "Count" | "Length") => Val { constant: true, ..Val::of(Ty::Prim(Prim::Int)) },
            Ty::Tuple(e) => {
                let at = n.parse::<usize>().ok().and_then(|i| e.get(i));
                let at = at.or_else(|| e.iter().find(|(m, _)| m.as_deref() == Some(n)));
                at.map_or_else(Val::unknown, |(_, t)| Val::of(t.clone()))
            }
            Ty::Prim(p) if matches!(b.ty, Ty::Meta(_)) && matches!(n, "MaxValue" | "MinValue") => {
                let k = p.is_int().then(|| p.ends()).map(|(lo, hi)| if n == "MinValue" { lo } else { hi });
                Val { constant: k.is_none(), k, ..Val::of(Ty::Prim(*p)) }
            }
            Ty::Param(p) => match self.asked_members(p, n).first() {
                Some(m) if matches!(m.m, Member::Field { .. } | Member::Property { .. }) => {
                    let v = Val::of(self.member_ty(m));
                    self.via(p, name);
                    v
                }
                _ => Val::unknown(),
            },
            // `c.IsDigit`, `float.NaN`: the corlib's struct of the number.
            Ty::Prim(p) => match self.ix.members(&self.ix.corlib_ty(p.struct_name()), n).0.first() {
                Some(m) => match m.m {
                    Member::Field { .. } | Member::Property { .. } => {
                        let t = self.member_ty(m);
                        // (The struct's `int64` is the number's `int`.)
                        if t == Ty::Prim(*p) || !matches!(t, Ty::Prim(q) if q.is_int()) { Val::of(t) } else { Val::unknown() }
                    }
                    Member::Method { params, return_ty, generic_params, modifiers, .. }
                        if params.len() == 1 && generic_params.is_empty() && has(modifiers, Modifier::Static) && !matches!(b.ty, Ty::Meta(_)) =>
                    {
                        match self.ix.ty(return_ty, &self.ix.place_in(m.owner, m.part)) {
                            t @ Ty::Prim(Prim::Bool | Prim::C8 | Prim::C16 | Prim::C32) => Val::of(t),
                            _ => Val::unknown(),
                        }
                    }
                    _ => Val::unknown(),
                },
                None => {
                    self.trial = self.trial.map(|n| n + 1);
                    let message = format!("`{}` has no member `{n}`", self.ix.show(&t));
                    self.say(name, message, true);
                    Val::unknown()
                }
            },
            _ => Val::unknown(),
        }
    }

    /// Whether each type `t` derives from is one this pass knows.
    fn known_bases(&self, t: &Ty) -> bool {
        match t {
            Ty::Named(id, _) => !self.ix.bases_deep(*id).iter().any(|&b| self.ix.bases(b).iter().any(Option::is_none)),
            _ => true,
        }
    }

    /// The type a member is used through: `base.x` is of `this`.
    fn through(&self, base: &Expr, t: &Ty) -> Ty {
        if matches!(base, Expr::Base(_)) { Ty::Unknown } else { t.clone() }
    }

    pub fn type_expr_member(&self, base: &'a Expr, name: Span) -> Option<Ty> {
        let mut path = Vec::new();
        if !dotted(base, self.src, &mut path) {
            return None;
        }
        // A local or a member of that name is meant before a type.
        if self.find_local(path[0]).is_some() || self.bare_member(path[0]).is_some() {
            return None;
        }
        path.push(self.text(name));
        let t = self.ix.named_path(&path, &self.place);
        self.saw_type_at(&path, &[], t.as_ref());
        t
    }

    /// An expression that names a type.
    pub fn type_expr(&mut self, e: &'a Expr) -> Option<Ty> {
        match e {
            Expr::Ident(s) => {
                self.ix.caret_type(&[self.text(*s)], &self.place);
                let t = self.type_name(self.text(*s));
                self.saw_type_at(&[self.text(*s)], &[], t.as_ref());
                self.write_self(*s, t.as_ref());
                if let Some(t @ Ty::Named(..)) = &t {
                    self.in_sight(*s, 0);
                    self.unalias(*s, *s, t);
                }
                t
            }
            Expr::Member { base, name, .. } => {
                if self.ix.log.is_some() {
                    self.caret_path(base, *name);
                }
                let t = self.type_expr_member(base, *name);
                if let Some(t @ Ty::Named(..)) = &t {
                    self.unalias(e.span(), *name, t);
                }
                t
            }
            Expr::Paren { inner, .. } => self.type_expr(inner),
            Expr::Generic { base, args, .. } => {
                let mut path = Vec::new();
                if !dotted(base, self.src, &mut path) {
                    return None;
                }
                let n = args.len();
                self.known_args(args);
                let args: Vec<Ty> = args.iter().map(|a| self.ix.ty(a, &self.place)).collect();
                let t = self.ix.generic_here(&path, args.clone(), &self.place);
                self.saw_type_at(&path, &args, t.as_ref());
                if let Some(Ty::Named(id, args)) = &t {
                    self.met_by(*id, args, base.span());
                }
                if let (Some(t @ Ty::Named(..)), Expr::Ident(s)) = (&t, &**base) {
                    self.in_sight(*s, n);
                    self.unalias(e.span(), *s, t);
                }
                if let (None, Expr::Ident(s)) = (&t, &**base) {
                    self.in_sight(*s, n);
                }
                // N43: `new Ns.Box<int>()`: lowering wants the name alone.
                if let (Some(t @ Ty::Named(..)), Expr::Member { .. }) = (&t, &**base)
                    && let Some(w) = self.written(t)
                    && let Some((name, _)) = w.split_once('<')
                    && let Ty::Named(id, _) = t
                    && !name.is_empty()
                    && w.rfind('>') == Some(w.len() - 1)
                    && !w.contains(">.")
                {
                    let d = &self.ix.decls[*id];
                    let name = if d.outer.is_some() { d.name } else { name };
                    // (Of two such names lowering reads the whole path.)
                    let twin = |o: &super::ty::Decl| o.name == d.name && o.gps.len() == d.gps.len();
                    if self.ix.decls.iter().filter(|o| twin(o)).count() == 1 {
                        self.put(base.span(), name.to_string());
                    }
                }
                t
            }
            // N42: `(int, String)[2](…)`.
            Expr::Tuple { elems, .. } if elems.len() > 1 => {
                let mut of = Vec::new();
                for e in elems {
                    if matches!(e, Expr::Ident(n) if self.find_local(self.text(*n)).is_some()) {
                        return None;
                    }
                    of.push((None, self.type_expr(e)?));
                }
                Some(Ty::Tuple(of.into()))
            }
            // N42: `v as int[]`.
            Expr::Index { base, args, .. } if args.is_empty() => Some(Ty::Array(Rc::new(self.type_expr(base)?), 1)),
            // N42: `scope decltype(x)()`.
            Expr::Call { callee, args, span } if matches!(&**callee, Expr::Ident(s) if self.text(*s) == "decltype") && args.len() == 1 => {
                let v = self.quietly(|c| c.expr(&args[0], &Ty::Unknown));
                let w = self.written(&v.ty)?;
                self.put(*span, w);
                Some(v.ty)
            }
            _ => None,
        }
    }

    // ── calls ───────────────────────────────────────────────────────

    /// Read the base of a callee, without its name.
    fn callee_parts(&mut self, callee: &'a Expr) {
        match callee {
            Expr::Member { base, .. } => {
                self.expr(base, &Ty::Unknown);
            }
            Expr::Generic { base, .. } => self.callee_parts(base),
            _ => {}
        }
    }

    pub fn cand(&self, mem: Mem<'a>, params: &'a [Param], ret: Option<&'a Type>, targs: &[Ty]) -> Cand<'a> {
        let mut at = self.ix.place_in(mem.owner, mem.part);
        let src = self.ix.src(mem.part.file);
        let gps: Vec<&'a str> = match mem.m {
            Member::Method { generic_params, .. } | Member::Constructor { generic_params, .. } | Member::Mixin { generic_params, .. } => {
                generic_params.iter().map(|g| g.name.text(src)).collect()
            }
            _ => Vec::new(),
        };
        at.gps.extend(gps.iter().copied());
        let mut map: Vec<(&str, Ty)> = gps.iter().copied().zip(targs.iter().cloned()).filter(|(_, t)| !left_open(t)).collect();
        map.extend(mem.map.iter().map(|(n, t)| (*n, t.clone())));
        let ty = |t: &'a Type| self.ix.ty(t, &at).subst(&map);
        let tys = params.iter().map(|p| ty(&p.ty)).collect();
        let mut ret = ret.map_or(Ty::Unknown, ty);
        if ret == Ty::Void && matches!(mem.m, Member::Constructor { .. }) {
            ret = Ty::Unknown;
        }
        Cand { tys, ret, params, gps, mem }
    }

    pub fn as_cands(&self, mems: Vec<Mem<'a>>, targs: &[Ty]) -> Vec<Cand<'a>> {
        mems.into_iter()
            .filter_map(|m| match m.m {
                // (`I.F` is called through the interface only.)
                Member::Method { explicit_iface: Some(_), .. } => None,
                // (With type arguments, a generic one is meant.)
                Member::Method { generic_params, .. } if !targs.is_empty() && generic_params.is_empty() => None,
                Member::Method { params, return_ty, .. } => {
                    let mut c = self.cand(m.clone(), params, Some(return_ty), targs);
                    // (What is written is bound: the `where` clauses go by it.)
                    let told = c.gps.iter().copied().zip(targs.iter().cloned());
                    c.mem.map.extend(told.filter(|(_, t)| !t.is_unknown() || matches!(t, Ty::Param(n) if **n != *"?")));
                    Some(c)
                }
                _ => None,
            })
            .collect()
    }

    /// `Enum.GetValues<E>()`, `GetNames<E>()` and `GetEnumerator<E>()` of an
    /// enum of numbers: the list of its cases, as they are declared.
    fn enum_list(&mut self, span: Span, core: &'a Expr, targs: &[Ty], args: &'a [Expr]) -> Option<Val> {
        let Expr::Member { base, name, .. } = core else { return None };
        let what = self.text(*name);
        // (A name of `UNUSED_METHODS` is not to stand here as a word.)
        let parses = what.strip_prefix("Par") == Some("se") && matches!(args.len(), 1 | 2);
        if !parses && (!args.is_empty() || !matches!(what, "GetValues" | "GetNames" | "GetEnumerator")) || self.text(base.span()) != "Enum" {
            return None;
        }
        let [t @ Ty::Named(i, _)] = targs else { return None };
        if !self.ix.decls[*i].is(TypeKind::Enum) || self.ix.has_payload(*i) {
            return None;
        }
        let of = self.written(t)?;
        if parses {
            let mut table = String::new();
            for p in &self.ix.decls[*i].parts {
                for m in &p.td.members {
                    if let Member::EnumCase { name, .. } = m {
                        let name = name.text(self.ix.src(p.file));
                        table += &format!("{name}={};", self.ix.case_number(Some(*i), name, 0)?);
                    }
                }
            }
            self.want(&args[0], &self.ix.corlib_ty("StringView"));
            if let Some(a) = args.get(1) {
                self.want(a, &Ty::Prim(Prim::Bool));
            }
            self.put(base.span(), "EnumNames".into());
            self.put(*name, "Read".into());
            self.edit(args[0].span().hi, format!(", \"{table}\""));
            return Some(Val::of(self.ix.generic_here(&["Result"], vec![t.clone()], &self.place)?));
        }
        let mut cases = Vec::new();
        for p in &self.ix.decls[*i].parts {
            let src = self.ix.src(p.file);
            cases.extend(p.td.members.iter().filter_map(|m| match m {
                Member::EnumCase { name, .. } => Some(name.text(src)),
                _ => None,
            }));
        }
        let text = self.ix.corlib_ty("StringView");
        let (elem, item): (String, &dyn Fn(&str) -> String) = match what {
            "GetValues" => (of.clone(), &|c| format!("{of}.{c}")),
            "GetNames" => ("StringView".into(), &|c| format!("\"{c}\"")),
            _ => (format!("(StringView name, {of} value)"), &|c| format!("(\"{c}\", {of}.{c})")),
        };
        let list: Vec<String> = cases.iter().map(|c| item(c)).collect();
        self.put(span, format!("scope {elem}[{}]({})", list.len(), list.join(", ")));
        let elem = match what {
            "GetValues" => t.clone(),
            "GetNames" => text,
            _ => Ty::Tuple(vec![(Some("name".into()), text), (Some("value".into()), t.clone())].into()),
        };
        Some(Val::of(Ty::Array(Rc::new(elem), 1)))
    }

    fn call(&mut self, span: Span, callee: &'a Expr, args: &'a [Expr], want: &Ty) -> Val {
        let was = self.given_ty.take();
        if self.ix.log.is_some() {
            self.caret_callee(callee, want);
        }
        let v = self.call_gives(span, callee, args, want);
        self.saw_else(callee, args);
        let told = std::mem::replace(&mut self.given_ty, was);
        // `.. x` gives the argument or the receiver.
        let mut core = callee;
        if let Expr::Generic { base, .. } = core {
            core = base;
        }
        let given = match core {
            Expr::Member { base, name, .. } if self.before(*name).ends_with("..") => Some(&**base),
            // (`.. var e`)
            _ => args.iter().find(|a| {
                let b = self.before(a.span());
                b.strip_suffix("var").or(b.strip_suffix("let")).unwrap_or(b).trim_end().ends_with("..")
            }),
        };
        let Some(mut given) = given else { return v };
        // (`s..A()..B()` is `s`.)
        loop {
            let callee = match given {
                Expr::Call { callee, .. } => &**callee,
                _ => break,
            };
            match callee {
                Expr::Member { base, name, .. } if self.before(*name).ends_with("..") => given = base,
                _ => break,
            }
        }
        let mut t = self.quietly(|c| c.expr(given, &Ty::Unknown)).ty;
        if t.is_unknown()
            && let Some(p) = told
        {
            t = p;
        }
        if matches!(t, Ty::Named(..)) { Val::of(t) } else { Val::unknown() }
    }

    /// N42: `F(x)` of a local function `F<T>`: its type arguments are written
    /// where they are known, and what it gives is.
    fn call_generic(&mut self, name: Span, g: &Generic<'a>, targs: &[Ty], args: &'a [Expr]) -> Val {
        let mut map: Vec<(&'a str, Ty)> = g.gps.iter().copied().zip(targs.iter().cloned()).collect();
        for (t, a) in g.takes.iter().zip(args) {
            let own = g.gps.iter().any(|p| t.names(p));
            self.plain_tuple = own && matches!(a, Expr::Tuple { .. });
            let want = if own { &Ty::Unknown } else { t };
            let v = if own { self.expr(a, want) } else { self.want(a, want) };
            if targs.is_empty() {
                bind_to(t, &v.ty, &g.gps, &mut map);
            }
        }
        let told = g.gps.iter().all(|p| map.iter().any(|(n, t)| n == p && (!t.is_unknown() || matches!(t, Ty::Param(_)))));
        if !told {
            return Val::unknown();
        }
        if targs.is_empty() && self.quiet == 0 {
            let list: Option<Vec<String>> = g.gps.iter().map(|p| self.written(&map.iter().find(|(n, _)| n == p)?.1)).collect();
            if let Some(list) = list {
                self.edit(name.hi, format!("<{}>", list.join(", ")));
            }
        }
        Val::of(g.gives.subst(&map))
    }

    /// N44: refuses `c.F` where only an interface has a body for `F`, or where
    /// the `F` of `c` is an `I.F`: upstream finds neither but by the
    /// interface. (Where a base has an `F` as well, that is meant.)
    fn face_only(&mut self, name: Span, base: &Expr, t: &Ty) -> bool {
        let n = self.text(name);
        let Ty::Named(i, _) = t else { return false };
        if self.quiet > 0 || self.method.copied || self.ix.decls[*i].is(TypeKind::Interface) || !self.known_bases(t) {
            return false;
        }
        let face = match self.ix.own_of_face(t, n) {
            Some((_, Some(b))) => {
                if let Some(b) = self.written(&b) {
                    self.wrap(base.span(), format!("(({b})("), "))");
                }
                return false;
            }
            Some((face, None)) => face,
            None if self.ix.members(t, n).0.is_empty() => {
                let all = self.ix.methods(t, n);
                let ours = |m: &Mem| self.ix.decls[m.owner].is(TypeKind::Interface) && self.ix.files[self.ix.decls[m.owner].file].user;
                if all.is_empty() || !all.iter().all(ours) {
                    return false;
                }
                self.ix.decls[all[0].owner].name.to_string()
            }
            None => return false,
        };
        self.refuse(name, format!("`{}` has no `{n}` of its own: it is `{face}`'s, so it is asked of a `{face}`", self.ix.show(t)));
        true
    }

    fn call_gives(&mut self, span: Span, callee: &'a Expr, args: &'a [Expr], want: &Ty) -> Val {
        // `F<int, ?>(x)` and `F<int...>(x)` leave some to the arguments.
        let mut open = false;
        let (core, targs) = match callee {
            Expr::Generic { base, args, .. } => {
                self.known_args(args);
                let mut of = Vec::new();
                for a in args {
                    match a {
                        Type::Var(s) if self.text(*s) == "..." => open = true,
                        Type::Var(s) if self.text(*s) == "?" => {
                            open = true;
                            of.push(Ty::Param("?".into()));
                        }
                        a => of.push(self.ix.ty(a, &self.place)),
                    }
                }
                (&**base, of)
            }
            c => (c, Vec::new()),
        };
        if let Some(v) = self.enum_list(span, core, &targs, args) {
            return v;
        }
        // What the name may mean; `known` when nothing else can be meant.
        let mut known = true;
        let on;
        let mut through_type = false;
        let (name, cands): (Span, Vec<Cand<'a>>) = match core {
            Expr::Ident(s) => {
                let n = self.text(*s);
                if matches!(n, "default" | "nameof" | "comptype" | "rettype" | "decltype" | "alloctype" | "typeof" | "sizeof") {
                    let of = match (n, args) {
                        ("nameof", [e]) => {
                            self.named(e);
                            Some(self.ix.corlib_ty("String"))
                        }
                        ("nameof", _) => Some(self.ix.corlib_ty("String")),
                        ("default", [t]) => {
                            let of = self.type_expr(t);
                            if let (None, Expr::Ident(s)) = (&of, t) {
                                self.no_type(*s, *s);
                            }
                            of
                        }
                        _ => None,
                    };
                    return of.map_or_else(Val::unknown, Val::of);
                }
                // N43: `GetType()` for `this.GetType()`: every type has it.
                if matches!(n, "GetType" | "ToString" | "GetHashCode")
                    && !self.method.is_static
                    && self.find_local(n).is_none()
                    && self.bare_members(n).is_none_or(|m| m.0.is_empty())
                    && let Some(d) = self.place.decl
                    && !self.ix.decls[d].is(TypeKind::Interface)
                {
                    self.put(*s, format!("this.{n}"));
                    self.args(args);
                    return Val::of(match n {
                        "GetType" => self.ix.corlib_ty("Type"),
                        "ToString" => Ty::Unknown,
                        _ => Ty::Prim(Prim::Int),
                    });
                }
                self.saw_local(*s);
                if let Some(l) = self.find_local(n) {
                    // (One of several local functions goes by its arguments.)
                    let alike = self.locals.iter().filter(|l| l.name == n).count();
                    if l.func.is_some() && alike > 1 {
                        return self.local_overload(n, args, span);
                    }
                    let (need, most) = l.counts;
                    if let Some((takes, gives)) = l.func.clone() {
                        if !(need..=most).contains(&args.len()) {
                            let takes = match most {
                                usize::MAX => format!("{need} or more arguments"),
                                0 => "no arguments".to_string(),
                                1 if need == 1 => "1 argument".to_string(),
                                _ if need == most => format!("{need} arguments"),
                                _ => format!("{need} to {most} arguments"),
                            };
                            let given = if args.is_empty() { "none".to_string() } else { args.len().to_string() };
                            self.refuse(span, format!("`{n}` takes {takes}, not {given}"));
                        }
                        for (k, a) in args.iter().enumerate() {
                            let t = takes.get(k).filter(|_| !self.by_ref_arg(a) && !matches!(a, Expr::Named { .. }));
                            self.want(a, t.unwrap_or(&Ty::Unknown));
                            // N44: `F(let x)`
                            if let Some(t) = takes.get(k) {
                                self.declare_out(a, t.clone(), true);
                            }
                        }
                        return Val::of(gives);
                    }
                    if let Some(g) = l.generic.clone().filter(|g| g.takes.len() == args.len() && alike == 1) {
                        return self.call_generic(*s, &g, &targs, args);
                    }
                    let t = l.val.ty.clone();
                    return self.call_value(core, &t, args);
                }
                match self.bare_members(n) {
                    Some((m, t)) => {
                        on = t;
                        if let Some(Member::Field { .. } | Member::Property { .. }) = m.first().map(|m| m.m) {
                            let t = self.member_ty(&m[0]);
                            self.saw_member(*s, &m[0], true);
                            return self.call_value(core, &t, args);
                        }
                        if let Some(m) = m.first() {
                            self.this_of_enum(&m.clone(), *s);
                        }
                        // (A base that is not known may have others.)
                        known &= self.known_bases(&on);
                        if known && self.quiet == 0 && !self.method.copied && let Some((face, None)) = self.ix.own_of_face(&on, n) {
                            self.refuse(*s, format!("`{}` has no `{n}` of its own: it is `{face}`'s, so it is asked of a `{face}`", self.ix.show(&on)));
                            self.args(args);
                            return Val::unknown();
                        }
                        let all = self.ix.methods(&on, n);
                        let mut m = if all.len() > m.len() { all } else { m };
                        // (N45: a static method has no object for the others.)
                        let free = |m: &Mem<'a>| has(modifiers(m.m), Modifier::Static);
                        if self.method.is_static && !self.method.nested && m.iter().any(free) {
                            m.retain(free);
                        }
                        (*s, self.as_cands(m, &targs))
                    }
                    None => {
                        let t = self.type_expr(callee);
                        let Some(t) = t else {
                            self.args(args);
                            return Val::unknown();
                        };
                        if let Ty::Named(id, _) = &t
                            && self.ix.decls[*id].is(TypeKind::Struct)
                        {
                            self.construct(&t, args, span);
                        } else if self.enum_ctors(&t) {
                            self.construct(&t, args, span);
                            self.edit(callee.span().hi, ".__make".into());
                        } else {
                            self.args(args);
                        }
                        return if matches!(&t, Ty::Named(i, _) if self.ix.decls[*i].is_ref()) { Val::unknown() } else { Val::of(t) };
                    }
                }
            }
            Expr::Member { base, name, conditional, .. } => {
                let b = self.base_expr(base);
                self.stays_null(base, *name, *conditional);
                if let Ty::Ptr(of) = &b.ty
                    && self.text(*name) == "ToString"
                    && args.len() == 1
                    && !matches!(&**of, Ty::Named(..) | Ty::Prim(Prim::C8))
                {
                    self.show_ptr(base, &of.clone());
                } else {
                    // (N43: lowering finds whose generic method it is where
                    // the checks say what `mA.mB` is.)
                    self.note_all = match &**base {
                        Expr::This(_) | Expr::Base(_) => false,
                        Expr::Ident(s) if self.find_local(self.text(*s)).is_some() => false,
                        _ => {
                            !targs.is_empty()
                                || matches!(&b.ty, t @ Ty::Named(..) if self.ix.methods(t, self.text(*name)).iter().any(|m| matches!(m.m, Member::Method { generic_params, .. } if !generic_params.is_empty())))
                        }
                    };
                    self.note(base, &b.ty);
                    self.note_all = false;
                }
                let n = self.text(*name);
                self.own_not_type(base, &b.ty, n);
                known = !conditional;
                // N43: `n.ToString(s, "X", null)`: there is one culture.
                if let (Ty::Prim(_), "ToString", [o, f, c @ Expr::Null(_)]) = (&b.ty, n, args) {
                    // (`.. scope .()`: lowering asks no `ToString` with a format.)
                    let (at, text) = (o.span(), self.text(o.span()));
                    if let Some(i) = text.find(".(").filter(|i| text[..*i].trim_start_matches(['.', ' ']).trim_end() == "scope" || text[..*i].ends_with("new ")) {
                        let lo = at.lo + i as u32;
                        self.put(Span { lo, hi: lo + 1, ..at }, "String".into());
                    }
                    self.put(Span { lo: f.span().hi, ..c.span() }, String::new());
                    self.args(args);
                    return Val::of(Ty::Void);
                }
                if let Ty::Event(d) = &b.ty
                    && matches!((n, args), ("Add" | "AddFront" | "Contains", [_]) | ("Remove", [_] | [_, _]))
                {
                    self.want(&args[0], d);
                    self.args(&args[1..]);
                    return Val::of(match (n, self.ix.corlib_ty("Result")) {
                        ("Contains", _) => Ty::Prim(Prim::Bool),
                        ("Remove", Ty::Named(i, _)) => Ty::Named(i, [Ty::Void].into()),
                        _ => Ty::Void,
                    });
                }
                let t = match &b.ty {
                    Ty::Meta(t) => {
                        through_type = true;
                        (**t).clone()
                    }
                    Ty::Event(_) => {
                        self.args(args);
                        return Val::unknown();
                    }
                    Ty::Ptr(t) => (**t).clone(),
                    Ty::Unknown => {
                        // `Ns.Struct(…)`
                        if let Some(t) = self.type_expr(callee)
                            && matches!(&t, Ty::Named(i, _) if self.ix.decls[*i].is_value())
                        {
                            self.args(args);
                            return Val::of(t);
                        }
                        self.args(args);
                        return Val::unknown();
                    }
                    t => t.clone(),
                };
                if n == "GetType"
                    && args.is_empty()
                    && !through_type
                    && !*conditional
                    && matches!(t, Ty::Prim(_) | Ty::Tuple(_) | Ty::Array(..) | Ty::Fn { .. } | Ty::Param(_))
                {
                    return self.type_of(base, *name, span, &t);
                }
                let t = match t {
                    Ty::Prim(p) => {
                        known = false;
                        // (`c.ToString(s)`, which lowering has as a number.)
                        if matches!(p, Prim::C16 | Prim::C32)
                            && !through_type
                            && !matches!(&**base, Expr::Ident(s) if self.find_local(self.text(*s)).is_some_and(|l| l.declared))
                        {
                            self.wrap(base.span(), format!("(({})(", p.name()), "))");
                        }
                        self.ix.corlib_ty(p.struct_name())
                    }
                    t => t,
                };
                // `act.Invoke(1)`, `act?.Invoke(1)`
                if matches!(t, Ty::Fn { .. }) && n == "Invoke" {
                    // (N44: `Make().Invoke(1)` is `Make()(1)`.)
                    if !*conditional && matches!(&**base, Expr::Call { .. }) {
                        self.put(Span { lo: base.span().hi, ..*name }, String::new());
                    }
                    let v = self.call_value(base, &t, args);
                    return if *conditional { Val::unknown() } else { v };
                }
                // N47: `act.GetFuncPtr()`
                if matches!(t, Ty::Fn { dlg: true, .. })
                    && !*conditional
                    && args.is_empty()
                    && let Some((with, gives)) = match n {
                        "GetFuncPtr" => {
                            let of = vec![Ty::Ptr(Rc::new(Ty::Void))];
                            Some(("FuncPtr", self.ix.generic_here(&["Result"], of, &self.place).unwrap_or(Ty::Unknown)))
                        }
                        "GetTarget" => Some(("Target", Ty::Ptr(Rc::new(Ty::Void)))),
                        _ => None,
                    }
                {
                    self.put(Span { hi: base.span().lo, ..base.span() }, format!("DelegateParts.{with}("));
                    self.put(Span { lo: base.span().hi, ..span }, ")".into());
                    return Val::of(gives);
                }
                // `pair.mF(1)`
                if let Ty::Tuple(e) = &t
                    && let Some((_, f @ Ty::Fn { .. })) =
                        e.iter().enumerate().find(|(i, (name, _))| name.as_deref() == Some(n) || n.parse() == Ok(*i)).map(|(_, e)| e)
                {
                    return self.call_value(core, &f.clone(), args);
                }
                if let Ty::Param(p) = &t {
                    // (What it gives; the arguments are the instance's to say.)
                    self.args(args);
                    // N43: `T.Parse(s)` where `T : IParseable<T>`.
                    if through_type
                        // (Not named whole: lib.rs of the corlib, UNUSED_METHODS.)
                        && n.strip_prefix("Par") == Some("se")
                        && args.len() == 1
                        && self.asked_of(p).iter().any(|(a, f)| {
                            matches!(a, Type::Path { segments, .. } if segments.last().is_some_and(|s| s.args.len() == 1 && s.name.text(self.ix.src(*f)) == "IParseable"))
                        })
                    {
                        self.put(base.span(), format!("System.ParseAs<{p}>"));
                        return self.ix.generic_here(&["Result"], vec![t.clone()], &self.place).map_or(Val::unknown(), Val::of);
                    }
                    self.via(p, *name);
                    if self.ix.log.is_some() {
                        self.saw_asked(p, *name, args);
                    }
                    let gives: Vec<Ty> = (self.asked_members(p, n).into_iter())
                        .filter_map(|m| match m.m {
                            Member::Method { params, return_ty, generic_params, .. } if params.len() == args.len() && generic_params.is_empty() => {
                                Some(self.ix.ty(return_ty, &self.ix.place_in(m.owner, m.part)).subst(&m.map))
                            }
                            _ => None,
                        })
                        .collect();
                    return match &gives[..] {
                        // (The instance's own may give a type of its own for an
                        // interface.)
                        [Ty::Named(i, _), ..] if self.ix.decls[*i].is(TypeKind::Interface) => Val::unknown(),
                        [t, rest @ ..] if rest.iter().all(|r| r == t) => Val::of(t.clone()),
                        _ => Val::unknown(),
                    };
                }
                // `array.GetEnumerator()`: a `Span`'s.
                if let Ty::Array(of, 1) | Ty::Sized(of, _) = &t
                    && n == "GetEnumerator"
                    && args.is_empty()
                    && !conditional
                    && let Some(w) = self.written(of)
                    && let Some(span) = self.ix.generic_here(&["Span"], vec![(**of).clone()], &self.place)
                {
                    self.wrap(base.span(), format!("((Span<{w}>)("), "))");
                    let m = self.ix.methods(&span, n);
                    return m.first().map_or(Val::unknown(), |m| match m.m {
                        Member::Method { return_ty, .. } => Val::of(self.ix.ty(return_ty, &self.ix.place_in(m.owner, m.part)).subst(&m.map)),
                        _ => Val::unknown(),
                    });
                }
                // `array.CopyTo(other)`: ArrayMore.bf.
                // (N42: and of a fixed-size one, through a `Span`.)
                if let Ty::Array(of, 1) | Ty::Sized(of, _) = &t
                    && !conditional
                    && !through_type
                    && targs.is_empty()
                    && !(matches!(t, Ty::Sized(..)) && matches!(n, "CopyTo" | "CArray"))
                    && matches!(n, "CopyTo" | "IndexOf" | "IndexOfStrict" | "Contains" | "ContainsStrict" | "SetAll" | "CArray")
                    && !self.ix.ext_methods.contains(n)
                    && let Some(w) = self.written(of)
                {
                    let (on, shut) = if matches!(t, Ty::Sized(..)) {
                        (format!("SizedOps.{n}<{w}>((Span<{w}>)("), ")")
                    } else {
                        (format!("ArrayOps.{n}<{w}>("), "")
                    };
                    self.edit(base.span().lo, on);
                    let to = args.first().map_or(span.hi, |a| a.span().lo);
                    self.put(Span { lo: base.span().hi, hi: to, ..*name }, format!("{shut}{}", if args.is_empty() { ")" } else { ", " }));
                    for a in args {
                        self.want(a, if matches!(n, "CopyTo" | "CArray") { &Ty::Unknown } else { of });
                    }
                    return Val::of(match n {
                        "Contains" | "ContainsStrict" => Ty::Prim(Prim::Bool),
                        "IndexOf" | "IndexOfStrict" => Ty::Prim(Prim::Int),
                        "CArray" => Ty::Ptr(of.clone()),
                        _ => Ty::Void,
                    });
                }
                if matches!(t, Ty::Array(_, 1) | Ty::Sized(..))
                    && targs.is_empty()
                    && !conditional
                    && !through_type
                    && self.ix.ext_methods.contains(n)
                    // (`Array.Reverse(a)` is another.)
                    && self.ix.members(&self.ix.corlib_ty("Array"), n).0.iter().all(|m| match m.m {
                        Member::Method { modifiers, .. } => has(modifiers, Modifier::Static),
                        _ => self.no_call(&self.member_ty(m)),
                    })
                    && let Some(v) = self.extension_call(base, *name, args, &t, &targs, callee)
                {
                    return v;
                }
                if !matches!(t, Ty::Named(..)) {
                    self.args(args);
                    return Val::unknown();
                }
                on = if matches!(b.ty, Ty::Prim(_)) { b.ty.clone() } else { self.through(base, &t) };
                let (mut m, sure) = self.ix.members(&t, n);
                if let Some(Member::EnumCase { .. }) = m.first().map(|m| m.m) {
                    self.saw_member(*name, &m[0], true);
                    return self.case_of(*name, &t, n, args);
                }
                // N42: `list.Count(f)`: no field or property of the name is
                // meant that cannot be called, and no method that does not take
                // as many arguments, where an extension is about.
                let fit = |m: &Mem<'a>| match m.m {
                    Member::Method { params, .. } => {
                        let least = params.iter().filter(|p| p.default.is_none() && !matches!(p.modifier, Some((ParamModifier::Params, _)))).count();
                        let most = if params.iter().any(|p| matches!(p.modifier, Some((ParamModifier::Params, _)))) { usize::MAX } else { params.len() };
                        (least..=most).contains(&args.len())
                    }
                    _ => !self.no_call(&self.member_ty(m)),
                };
                if !m.is_empty()
                    && !conditional
                    && !through_type
                    && self.ix.ext_methods.contains(n)
                    && !m.iter().any(fit)
                    && !self.ix.methods(&t, n).iter().any(fit)
                    && let Some(v) = self.extension_call(base, *name, args, &b.ty, &targs, callee)
                {
                    return v;
                }
                if let Some(Member::Field { .. } | Member::Property { .. }) = m.first().map(|m| m.m) {
                    let m = m.remove(0);
                    let through = self.through(base, &t);
                    self.accessible(&m, *name, &through);
                    let t = self.member_ty(&m);
                    self.saw_member(*name, &m, true);
                    return self.call_value(core, &t, args);
                }
                if m.is_empty() && through_type {
                    // `Outer.Struct(…)`
                    self.args(args);
                    if self.face_only(*name, base, &t) {
                        return Val::unknown();
                    }
                    return match self.type_expr(callee) {
                        Some(t) if matches!(&t, Ty::Named(i, _) if self.ix.decls[*i].is_value()) => Val::of(t),
                        _ => {
                            self.no_such(*name, &t, "method");
                            Val::unknown()
                        }
                    };
                }
                known &= sure;
                known &= self.known_bases(&t);
                // A base's overloads, and the interfaces', count too.
                let all = self.ix.methods(&t, n);
                if !conditional && known && self.face_only(*name, base, &t) {
                    self.args(args);
                    return Val::unknown();
                }
                if all.len() > m.len() {
                    m = all;
                }
                // (A program's extension is meant, where upstream's `List` has
                // no such method.)
                let ours = newbf_corlib::LIST_OWN.contains(&n) && self.ix.is_corlib(&t, "List");
                if (m.is_empty() || ours)
                    && !conditional
                    && !through_type
                    && self.ix.ext_methods.contains(n)
                    && let Some(v) = self.extension_call(base, *name, args, &b.ty, &targs, callee)
                {
                    return v;
                }
                // N42: attr_fold.rs writes these.
                let of_param = n == "GetParamCustomAttribute" && args.len() == 1;
                if of_param && let [of] = &targs[..] {
                    self.expr(&args[0], &Ty::Prim(Prim::Int));
                    return match self.ix.corlib_ty("Result") {
                        Ty::Named(id, _) if self.ix.decls[id].gps.len() == 1 => Val::of(Ty::Named(id, [of.clone()].into())),
                        _ => Val::unknown(),
                    };
                }
                if m.is_empty() && matches!(n, "GetCustomAttribute" | "HasCustomAttribute" | "GetCustomAttributes") && args.is_empty() && let [of] = &targs[..] {
                    return match self.ix.corlib_ty(if n == "GetCustomAttributes" { "CustomAttributes" } else { "Result" }) {
                        _ if n == "HasCustomAttribute" => Val::of(Ty::Prim(Prim::Bool)),
                        Ty::Named(id, _) if self.ix.decls[id].gps.len() == 1 => Val::of(Ty::Named(id, [of.clone()].into())),
                        _ => Val::unknown(),
                    };
                }
                // (Lowering answers `GetType()` of any object.)
                if m.is_empty()
                    && n == "ToString"
                    && let [a] = args
                    && (self.is_class(&t) || matches!(&t, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface)))
                {
                    self.expr(a, &self.ix.corlib_ty("String"));
                    return Val::of(Ty::Void);
                }
                if m.is_empty() && n != "GetType" {
                    self.no_such(*name, &t, "method");
                }
                (*name, self.as_cands(m, &targs))
            }
            Expr::DotIdent { name, .. } => {
                let n = self.text(*name);
                let want = match want {
                    Ty::Nullable(t) => (**t).clone(),
                    t => t.clone(),
                };
                if n == "." {
                    if matches!(&want, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Struct)) {
                        self.construct(&want, args, span);
                        return Val::of(want);
                    }
                    if self.enum_ctors(&want) {
                        self.construct(&want, args, span);
                        if let Some(w) = self.written(&want) {
                            self.put(core.span(), format!("{w}.__make"));
                        }
                        return Val::of(want);
                    }
                    if let Ty::Sized(elem, _) = &want {
                        for a in args {
                            self.want_item(a, elem);
                        }
                        return Val::of(want);
                    }
                    self.args(args);
                    // N45: no delegate and no `Type`: it was null.
                    if matches!(want, Ty::Fn { .. } | Ty::Ptr(_)) || self.ix.is_corlib(&want, "Type") {
                        self.refuse(span, format!("`{}` cannot make a `{}`", self.text(span), self.ix.show(&want)));
                        return Val::unknown();
                    }
                    if (matches!(want, Ty::Array(..)) || self.is_class(&want)) && !self.appends(span) {
                        let (t, e) = (self.ix.show(&want), self.text(span));
                        let what = if matches!(want, Ty::Array(..)) { "an array" } else { "a class" };
                        self.refuse(span, format!("`{t}` is {what}, so it is made with `new` or `scope`: write `scope {e}`"));
                        return Val::of(want);
                    }
                    return Val::unknown();
                }
                // N44: `uint8 c = .Parse("7");`
                let holder = match &want {
                    Ty::Prim(p) => self.ix.corlib_ty(p.struct_name()),
                    t => t.clone(),
                };
                let holder = match holder {
                    Ty::Ptr(t) if matches!(*t, Ty::Named(..)) => (*t).clone(),
                    t => t,
                };
                if !matches!(holder, Ty::Named(..)) {
                    self.args(args);
                    if !holder.is_unknown() {
                        self.refuse(*name, format!("`{}` has no `.{n}`", self.ix.show(&holder)));
                    }
                    return Val::unknown();
                }
                if self.payload(&want, n).is_some() {
                    if let Some(m) = self.ix.members(&want, n).0.first() {
                        self.saw_member(*name, m, true);
                    }
                    self.say_enum(core.span(), *name, &want);
                    return self.case_of(*name, &want, n, args);
                }
                if let Ty::Named(id, _) = holder
                    && self.ix.members(&holder, n).0.is_empty()
                {
                    self.no_dot(*name, id, &want);
                }
                // N43: `Set s = .Of(1, 2)`: called by the type's name.
                let m = self.ix.methods(&holder, n);
                if !m.is_empty()
                    && m.iter().all(|m| has(modifiers(m.m), Modifier::Static))
                    && let Some(t) = self.written(&want)
                {
                    self.edit(name.lo - 1, t);
                    on = want;
                    through_type = true;
                    (*name, self.as_cands(m, &targs))
                } else {
                    self.args(args);
                    return Val::unknown();
                }
            }
            // N43: `int[](1, 2)`: an array of a fixed size, as many as are given.
            // (`for (let x in int[](1, 2))` is lowering's.)
            Expr::Index { base, args: dims, span: at } if dims.is_empty() && !args.is_empty() && !self.after_word(span, "in") && self.type_expr(base).is_some() => {
                let of = self.type_expr(base).unwrap_or(Ty::Unknown);
                for a in args {
                    self.want_item(a, &of);
                }
                self.edit(at.hi - 1, args.len().to_string());
                return Val::of(Ty::Sized(Rc::new(of), Some(args.len() as u32)));
            }
            _ => {
                let v = self.expr(core, &Ty::Unknown);
                return self.call_value(core, &v.ty, args);
            }
        };
        let n = self.text(name);
        // What may not be used here hides nothing: `e.Pair(s)` is the base's
        // where the class has a private `Pair` of its own.
        let mut cands = cands;
        let mut hidden = false;
        if cands.len() > 1 && !self.is_friend(name) {
            let usable: Vec<bool> = cands.iter().map(|c| self.can_use(&c.mem, &on)).collect();
            if usable.contains(&true) && usable.contains(&false) {
                hidden = !usable[0];
                let mut u = usable.iter();
                cands.retain(|_| *u.next().unwrap());
            }
        }
        if cands.len() > 1 && !matches!(on, Ty::Param(_)) && cands.iter().any(|c| !self.only_asked(&on, &c.mem)) {
            cands.retain(|c| !self.only_asked(&on, &c.mem));
        }
        if self.ix.log.is_some() {
            self.saw_cands(&cands, n, args, 0, None);
            if let Some(c) = cands.first() {
                self.saw_called(name, c, args, &[], cands.len() == 1);
            }
        }
        if n == "GetType" && args.is_empty() && cands.iter().all(|c| !self.ix.files[c.mem.part.file].user) {
            if matches!(&on, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Enum) && !self.ix.has_payload(*i))
                && let Expr::Member { base, name, .. } = core
            {
                return self.type_of(base, *name, span, &on);
            }
            // (Lowering finds an object's type, and an interface's value is one.)
            if matches!(&on, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface))
                && let Expr::Member { base, .. } = core
                && !matches!(**base, Expr::This(_))
            {
                self.wrap(base.span(), "((Object)(".into(), "))");
            }
            return Val::of(self.ix.corlib_ty("Type"));
        }
        known &= !self.ix.ext_methods.contains(n) && !cands.is_empty();
        // (What these print of an object or an enum, the compiler adds.)
        if (matches!(n, "Write" | "WriteLine") || n == "Append" && args.len() < 2) && cands.iter().all(|c| !self.ix.files[c.mem.part.file].user) {
            known = false;
        }
        let friend = self.is_friend(name) as u32;
        self.friend += friend;
        let mut vals = self.given(&cands, args);
        self.friend -= friend;
        // N45: `F(mut p)` of `F<T>(mut T v) where T : IFace`, where `p` points
        // to a struct: what it points to is what `IFace` is asked of.
        if let [c] = &cands[..] {
            for (k, a) in args.iter().enumerate() {
                if let (Expr::Prefix { kw: PrefixKw::Mut, operand, .. }, Some(p)) = (a, c.params.get(k))
                    && matches!(p.modifier, Some((ParamModifier::Mut, _)))
                    && targs.is_empty()
                    && c.gps.contains(&p.ty.span().text(self.ix.src(c.mem.part.file)))
                    && let Ty::Ptr(of) = &vals[k].ty
                    && matches!(&**of, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Struct))
                {
                    vals[k] = Val::of((**of).clone());
                    self.wrap(operand.span(), "*(".into(), ")");
                    self.through_ptr = true;
                }
            }
        }
        if self.mark_seen(&cands, &vals, name) {
            let first = cands[0].ret.clone();
            return if cands.iter().all(|c| c.ret == first && c.gps.is_empty()) { Val::of(first) } else { Val::unknown() };
        }
        let chosen = self.resolve_call(&cands, args, &vals, known, n, span);
        let opaque = if chosen.is_none() { self.opaque(&cands, args, &vals) } else { None };
        let chosen = chosen.or(opaque.as_ref().map(|o| o.0));
        // `F(params strings)` where it is the `Span<String>` that fits.
        if chosen.is_none()
            && let Some(Expr::Prefix { kw: PrefixKw::Params, operand, span, .. }) = args.last()
        {
            let v = self.quietly(|c| c.expr(operand, &Ty::Unknown));
            let last = |c: &&Cand<'a>| c.tys.len() == args.len() && c.gps.is_empty();
            if !cands.iter().filter(last).any(|c| Self::variadic(c) && self.same_array(&v.ty, &c.tys[args.len() - 1]))
                && let Some(c) = cands.iter().filter(last).find(|c| !Self::variadic(c) && self.same_array(&v.ty, &c.tys[args.len() - 1]))
            {
                let to = Some(&c.tys[args.len() - 1]).filter(|t| self.ix.is_corlib(t, "Span")).and_then(|t| self.written(t));
                self.put(Span { hi: operand.span().lo, ..*span }, String::new());
                if let Some(w) = to {
                    self.wrap(operand.span(), format!("(({w})("), "))");
                }
            }
        }
        self.name_printed(&cands, chosen, args, &vals, name);
        if let Some(i) = chosen {
            self.pin(&cands, i, &vals, args);
        }
        // N43: `all.Add(Square())` in a loop: there is one box for every round.
        if let Some(i) = chosen
            && self.rounds > 0
            && matches!(n, "Add" | "Insert" | "AddFront" | "Enqueue")
            && !self.ix.files[cands[i].mem.part.file].user
        {
            for (k, a) in args.iter().enumerate() {
                if let Some(to) = cands[i].tys.get(k).cloned() {
                    self.boxed_away(&vals[k], &to, a);
                }
            }
        }
        if let Some(i) = chosen
            && targs.is_empty()
            && self.quiet == 0
        {
            self.one_type(&cands[i], args, &vals, n);
        }
        let Some(i) = chosen else {
            self.leave_twins(&cands, n);
            // (The only one there is, of arguments that are not known here.)
            if cands.len() == 1 && targs.is_empty() && vals.iter().all(|v| !v.ty.is_unknown() || matches!(v.ty, Ty::Param(_))) {
                self.infer_targs(&cands, 0, name, args, &vals, false);
            }
            // Every one of them gives the same.
            let first = cands.first().map(|c| c.ret.clone());
            let all_private = !cands.is_empty() && cands.iter().all(|c| !self.can_use(&c.mem, &on));
            if all_private && known {
                let m = cands[0].mem.clone();
                self.accessible(&m, name, &on);
            }
            return match first {
                Some(t) if known && cands.iter().all(|c| c.ret == t && c.gps.is_empty()) => Val::of(t),
                Some(_) if known && targs.is_empty() => {
                    let mut gives = cands.iter().map(|c| self.gives_of(c, &vals));
                    match gives.next() {
                        Some(t) if !t.is_unknown() && gives.all(|g| g == t) => Val::of(t),
                        _ => Val::unknown(),
                    }
                }
                _ => Val::unknown(),
            };
        };
        if let Expr::Member { base, .. } = core
            && !matches!(on, Ty::Param(_))
            && cands.iter().all(|c| has(modifiers(c.mem.m), Modifier::Static) == has(modifiers(cands[i].mem.m), Modifier::Static))
            && !matches!(cands[i].params.first(), Some(p) if matches!(p.modifier, Some((ParamModifier::This | ParamModifier::ThisRef, _))))
        {
            let of_type = matches!(self.quietly(|c| c.expr(base, &Ty::Unknown)).ty, Ty::Meta(_));
            let m = cands[i].mem.clone();
            self.standing(&m, name, base, of_type);
        }
        // An array is a `Span<T>` before it is any sequence.
        let mut i = i;
        for (k, v) in vals.iter().enumerate() {
            let (Ty::Array(e, 1) | Ty::Sized(e, _)) = &v.ty else { continue };
            let span = |c: &Cand<'a>| {
                c.gps.is_empty() && c.tys.len() == vals.len() && self.ix.is_corlib(&c.tys[k], "Span") && matches!(&c.tys[k], Ty::Named(_, a) if a.first() == Some(&**e))
            };
            if cands.iter().any(|c| !c.gps.is_empty())
                && let Some(at) = cands.iter().position(span)
                && let Some(t) = self.written(&cands[at].tys[k])
            {
                i = at;
                self.wrap(args[k].span(), format!("(({t})("), "))");
            }
        }
        let i = i;
        if self.ix.log.is_some() {
            self.saw_cands(&cands, n, args, 0, Some(i));
            self.saw_called(name, &cands[i], args, &self.bind_targs(&cands[i], &vals), true);
        }
        if open {
            let c = &cands[i];
            let found = self.bind_targs(c, &vals);
            let all: Option<Vec<(&'a str, Ty)>> = (c.gps.iter().enumerate())
                .map(|(k, g)| match targs.get(k) {
                    Some(t) if !left_open(t) => Some((*g, t.clone())),
                    _ => found.iter().find(|(n, t)| n == g && !t.is_unknown()).cloned(),
                })
                .collect();
            let list = all.as_ref().and_then(|a| a.iter().map(|(_, t)| self.written(t)).collect::<Option<Vec<_>>>());
            let (Some(all), Some(list), Expr::Generic { base, span, .. }) = (all, list, callee) else {
                self.refuse(name, format!("the type arguments left out of `{n}` cannot be found from what it is given: write them"));
                return Val::unknown();
            };
            self.put(Span { lo: base.span().hi, ..*span }, format!("<{}>", list.join(", ")));
            return Val::of(self.ret_with(c, &all));
        }
        if let Some(k) = args.iter().position(|a| self.before(a.span()).ends_with(".."))
            && let Some(t) = cands[i].tys.get(k)
        {
            let t = t.subst(&self.bind_targs(&cands[i], &vals));
            self.made_given(&args[k], &t);
            self.given_ty = Some(t);
        }
        if n == "Create"
            && targs.is_empty()
            && self.quiet == 0
            && let [Val { ty: Ty::Ptr(of), .. }] = &vals[..]
            && Some(cands[i].mem.owner) == self.ix.corlib("Variant")
            && let Some(w) = self.written(of)
        {
            self.put(name, format!("__OfPointer<{w}>"));
            return Val::of(cands[i].ret.clone());
        }
        self.name_texts(&cands, i, args, &vals);
        // Lowering goes by the types alone, not by what a constant fits.
        for (k, v) in vals.iter().enumerate() {
            let c = &cands[i];
            if let Some(t @ Ty::Prim(p)) = c.tys.get(k)
                && v.untyped
                && v.k.is_some()
                && p.is_int()
                && self.ix.files[c.mem.part.file].user
                && c.gps.is_empty()
                && !Self::variadic(c)
                && cands.iter().any(|o| o.tys.len() == c.tys.len() && matches!(&o.tys[k], x @ Ty::Prim(q) if x != t && q.is_int()))
            {
                self.wrap(args[k].span(), format!("(({})(", p.name()), "))");
            }
        }
        self.enum_args(&cands[i], args, &vals, 0);
        let m = cands[i].mem.clone();
        if let Member::Method { constraints, generic_params, .. } = m.m
            && !constraints.is_empty()
            && self.ix.files[m.part.file].user
        {
            let map: Vec<(&'a str, Ty)> = if targs.len() == generic_params.len() {
                cands[i].gps.iter().copied().zip(targs.iter().cloned()).collect()
            } else {
                self.bind_targs(&cands[i], &vals)
            };
            let mut at = self.ix.place_in(m.owner, m.part);
            at.gps.extend(cands[i].gps.iter().copied());
            self.unmet(constraints, m.part.file, &at, &map, n, name);
        }
        // Lowering looks in the nearest type first: a base's overload is
        // called on the value as that base.
        let nearest = cands[0].mem.owner;
        let shadowed = m.owner != nearest
            && self.ix.bases_deep(nearest).contains(&m.owner)
            && self.ix.own(nearest, &[], n).iter().any(|o| {
                matches!((o.m, m.m), (Member::Method { params: a, generic_params, .. }, Member::Method { params: b, .. })
                    if generic_params.is_empty() || a.len() == b.len())
            })
            && !cands.iter().any(|c| c.mem.owner == nearest && c.tys == cands[i].tys);
        if (hidden || shadowed)
            && !through_type
            && !has(modifiers(m.m), Modifier::Static)
            && self.ix.decls[m.owner].gps.is_empty()
            && let Some(t) = self.written(&Ty::Named(m.owner, Rc::new([])))
        {
            match core {
                Expr::Member { base, .. } if !matches!(**base, Expr::Base(_)) => {
                    self.wrap(base.span(), format!("(({t})"), ")");
                }
                Expr::Ident(s) if !self.method.is_static => self.edit(s.lo, format!("(({t})this).")),
                _ => {}
            }
        }
        // Lowering takes one with as many parameters before one with `params`.
        let fixed = cands[i].params.len() - 1.min(cands[i].params.len());
        // `F(params strings)` of `params StringView[] s`: each would be read
        // as what it is not.
        if Self::variadic(&cands[i])
            && let Some(Expr::Prefix { kw: PrefixKw::Params, operand, span, .. }) = args.get(fixed)
            && let Ty::Array(x, 1) | Ty::Sized(x, _) = self.quietly(|c| c.expr(operand, &Ty::Unknown)).ty
            && let Some(Ty::Array(p, 1)) = cands[i].tys.last()
            && let Ty::Named(..) | Ty::Prim(_) = &*x
            && let Ty::Named(..) | Ty::Prim(_) = &**p
            && *x != **p
            && !self.ix.is_corlib(p, "FormatArg")
            && let (Some(x), Some(p)) = (self.written(&x), self.written(p))
        {
            self.refuse(*span, format!("`params` is given a `{x}[]` where the method takes `params {p}[]`"));
        }
        if Self::variadic(&cands[i])
            && args.len() > fixed
            && !matches!(args[fixed], Expr::Prefix { kw: PrefixKw::Params, .. })
            && !matches!(vals[fixed].ty, Ty::Array(..))
            && cands.iter().any(|c| !Self::variadic(c) && c.params.len() == args.len())
            && let Some(Ty::Array(elem, 1)) = cands[i].tys.last()
            && matches!(**elem, Ty::Prim(_))
            && let Some(t) = self.written(elem)
        {
            self.edit(args[fixed].span().lo, format!("params scope {t}[]("));
            self.edit(args[args.len() - 1].span().hi, ")".into());
        }
        if self.is_whole(&cands[i], args, &vals) {
            // (N43: so is one made there, or one of two: it was taken as an
            // element.)
            self.say_params(&args[fixed]);
        }
        // `F(b)` of an `int[3]`, beside `F(int[])` and `F(Span<int>)`.
        if cands.len() > 1 {
            for (k, a) in args.iter().enumerate() {
                // (An enum's array is its number's in lowering.)
                if matches!(&vals[k].ty, Ty::Sized(..)) | matches!(&vals[k].ty, Ty::Array(t, 1) if self.is_erased(t))
                    && let Some(to @ Ty::Named(id, _)) = self.param_at(&cands[i], args, k)
                    && self.ix.decls[id].name == "Span"
                    && let Some(t) = self.written(&to)
                {
                    self.wrap(a.span(), format!("(({t})("), "))");
                }
            }
        }
        self.accessible(&m, name, &on);
        self.left_before_params(&cands[i], args, span);
        let twin = self.twin(&cands[i].mem);
        if self.quiet == 0 && self.ix.same_names.contains(n) {
            self.same_read.insert((self.place.file, name.lo));
        }
        let from_edit = self.edits.len();
        if let Some((k, _)) = twin {
            let unless = opaque.as_ref().map_or("", |o| &o.1);
            self.edit(name.hi, format!("{}{k}{unless}", newbf_ir::TWIN_MARK));
        } else if let Some((_, unless)) = &opaque {
            self.edit(name.hi, unless.clone());
        }
        if targs.is_empty() {
            self.infer_targs(&cands, i, name, args, &vals, twin.is_some() || opaque.is_some());
        }
        if let Some((_, of)) = twin {
            self.twin_edits.push((from_edit..self.edits.len(), (of, n)));
        }
        if let Member::Method { modifiers, .. } = m.m {
            // (N43: lowering takes the one without `mut` where there is one.)
            let mutates = has(modifiers, Modifier::Mut)
                && !cands.iter().any(|c| !has(crate::check::ty::modifiers(c.mem.m), Modifier::Mut) && c.tys == cands[i].tys);
            if mutates
                && let Expr::Member { base, .. } = core
                && !through_type
            {
                self.modify_value(base);
            }
            if mutates
                && let Expr::Ident(s) = core
            {
                self.mut_of_this(&m, *s);
            }
            if has(modifiers, Modifier::Ref) && cands[i].ret.is_unknown() {
                return Val::unknown();
            }
        }
        // N41: what a `mut` parameter is given goes by address, with the word
        // or without it.
        for (p, a) in cands[i].params.iter().zip(args) {
            if matches!(p.modifier, Some((ParamModifier::Mut, _))) {
                match a {
                    Expr::Prefix { kw: PrefixKw::Mut, span, .. } => self.put(Span { hi: span.lo + 3, ..*span }, "ref".into()),
                    Expr::Prefix { .. } => {}
                    _ => self.wrap(a.span(), "ref (".into(), ")"),
                }
            }
        }
        let c = &cands[i];
        let map = self.bind_targs(c, &vals);
        let mut ret = self.ret_with(c, &map);
        if !self.ix.files[c.mem.part.file].user
            && ret == Ty::Prim(Prim::I64)
            && c.tys.len() == vals.len()
            && vals.iter().any(|v| v.ty == Ty::Prim(Prim::Int) && !v.untyped)
            && c.tys.iter().zip(&vals).all(|(t, v)| *t == self.int_for(&v.ty, true) && *t != v.ty)
        {
            ret = Ty::Prim(Prim::Int);
        }
        // `out var x` has the parameter's type.
        for (k, a) in args.iter().enumerate() {
            if let Some(t) = c.tys.get(k) {
                // (Of overloads that differ here, lowering is told the type.)
                let others = cands.iter().filter(|o| o.tys.len() == c.tys.len()).any(|o| o.tys.get(k) != c.tys.get(k));
                // (One of its own type parameters may not be found.)
                let left = c.gps.iter().any(|g| t.names(g) && !map.iter().any(|(n, _)| n == g));
                self.declare_out(a, if left { Ty::Unknown } else { t.subst(&map) }, others || !c.gps.is_empty());
            }
        }
        Val::of(ret)
    }

    /// `out var x`, given to a parameter of type `t`. `tell`: lowering is told
    /// the type.
    fn declare_out(&mut self, a: &'a Expr, t: Ty, tell: bool) {
        let a = if let Expr::Named { value, .. } = a { value } else { a };
        let a = if let Expr::Prefix { kw: PrefixKw::Out, operand, .. } = a { operand } else { a };
        let Expr::Ident(s) = a else { return };
        if !self.declares(a) {
            return;
        }
        let name = s.text(self.src);
        // (N42: another variable of the name is hidden by this one.)
        if !self.locals.iter().any(|l| l.name == name && l.at == s.lo) {
            let kind = if self.after_word(*s, "let") { LocalKind::Let } else { LocalKind::Var };
            self.bind(name, Val::unknown(), kind);
            if let Some(l) = self.locals.last_mut() {
                l.at = s.lo;
            }
        }
        if (tell || matches!(t, Ty::Array(..) | Ty::Ptr(_))) && let Some(w) = self.written(&t) {
            self.edit(s.lo, format!("/*:{w}*/"));
        }
        let Some(l) = self.locals.iter_mut().rev().find(|l| l.name == name) else { return };
        if l.val.ty != t {
            self.asked.clear();
        }
        l.val = Val::of(t);
        let name = l.name;
        self.saw_bind(name);
    }

    fn case_of(&mut self, at: Span, t: &Ty, name: &str, args: &'a [Expr]) -> Val {
        let payload = self.payload(t, name).unwrap_or_default();
        self.saw_case(t, name, args);
        if args.len() != payload.len() {
            let (n, s) = (payload.len(), if payload.len() == 1 { "" } else { "s" });
            let m = format!("the case `{name}` of `{}` has {n} value{s}, not {}", self.ix.show(t), args.len());
            self.refuse(at, m);
        }
        for (i, a) in args.iter().enumerate() {
            let w = payload.get(i).cloned().unwrap_or(Ty::Unknown);
            self.want(a, &w);
        }
        Val::of(t.clone())
    }

    fn call_value(&mut self, f: &'a Expr, t: &Ty, args: &'a [Expr]) -> Val {
        self.saw_value_called(f, t, args);
        if let Ty::Event(d) = t {
            if matches!(&**d, Ty::Fn { outs, .. } if outs.1) {
                return self.call_value(f, &(**d).clone(), args);
            }
            if let Ty::Fn { ret, params, .. } = &**d
                && params.len() == args.len()
            {
                for (a, p) in args.iter().zip(params.iter()) {
                    self.want(a, if self.by_ref_arg(a) { &Ty::Unknown } else { p });
                }
                return Val::of((**ret).clone());
            }
            self.args(args);
            return Val::unknown();
        }
        let Ty::Fn { ret, params, dlg, outs } = t else {
            self.args(args);
            return Val::unknown();
        };
        // Lowering finds the type of a variable and of a field; that of an
        // element, a property or a loop's variable it is told.
        let known = match f {
            Expr::Index { base, .. } | Expr::Member { base, .. }
                if matches!(self.quietly(|c| c.expr(base, &Ty::Unknown)).ty, Ty::Sized(..) | Ty::Tuple(_)) =>
            {
                false
            }
            // (Nor that of a field of a generic type, by the type's name or
            // where it is of an alias.)
            Expr::Member { base, .. }
                if let t = self.quietly(|c| c.expr(base, &Ty::Unknown)).ty
                    && let Ty::Named(i, a) = (match &t {
                        Ty::Meta(b) | Ty::Ptr(b) => &**b,
                        t => t,
                    })
                    && !a.is_empty()
                    && self.ix.files[self.ix.decls[*i].file].user =>
            {
                false
            }
            f if self.is_property(f) => false,
            Expr::Ident(s) => self.find_local(self.text(*s)).is_none_or(|l| l.declared || l.kind == LocalKind::Param),
            Expr::Member { .. } | Expr::Call { .. } | Expr::Index { .. } => *dlg,
            _ => true,
        };
        if !known && !args.iter().any(|a| self.by_ref_arg(a)) && let Some(t) = self.written(t) {
            self.wrap(f.span(), format!("{}{t}*/", super::NOTE), ")");
        }
        // N41: what a `params T[]` at the end takes is made an array here.
        // (Lowering makes the `Span<T>` of one.)
        if outs.1
            && let Some(Ty::Array(elem, 1)) = params.last()
            && args.len() + 1 >= params.len()
        {
            let fixed = params.len() - 1;
            for (a, p) in args.iter().zip(params[..fixed].iter()) {
                self.want(a, if self.by_ref_arg(a) { &Ty::Unknown } else { p });
            }
            let rest = &args[fixed..];
            if let [Expr::Prefix { kw: PrefixKw::Params, operand, span, .. }] = rest {
                self.want(operand, &params[fixed]);
                self.put(Span { hi: operand.span().lo, ..*span }, String::new());
                return Val::of((**ret).clone());
            }
            let vals: Vec<Val> = rest.iter().map(|a| self.expr(a, elem)).collect();
            if let [v] = &vals[..]
                && v.ty == params[fixed]
            {
                return Val::of((**ret).clone());
            }
            for (a, v) in rest.iter().zip(&vals) {
                self.check(v, elem, a.span());
            }
            if let Some(t) = self.written(elem) {
                match (rest, args.last()) {
                    ([first, .., last], _) | ([first @ last], _) => {
                        self.edit(first.span().lo, format!("scope {t}[]("));
                        self.edit(last.span().hi, ")".into());
                    }
                    ([], Some(a)) => self.edit(a.span().hi, format!(", scope {t}[0]")),
                    ([], None) => {
                        let at = f.span().hi as usize;
                        if let Some(n) = self.src[at..].find('(') {
                            self.edit((at + n + 1) as u32, format!("scope {t}[0]"));
                        }
                    }
                }
            }
            return Val::of((**ret).clone());
        }
        let fits = params.len() == args.len();
        for (i, a) in args.iter().enumerate() {
            let w = if fits && !self.by_ref_arg(a) { params[i].clone() } else { Ty::Unknown };
            if fits
                && i < 32
                && outs.2 >> i & 1 == 1
                && !self.by_ref_arg(a)
                && !self.declares(a)
                && !matches!(a, Expr::Named { .. })
                && self.text(a.span()) != "?"
            {
                self.refuse(a.span(), format!("`{}` takes this by `ref` or `out`: write the word before it", self.text(f.span())));
            }
            self.want(a, &w);
            if fits {
                self.declare_out(a, outs.0.get(i).cloned().unwrap_or(Ty::Unknown), true);
            }
        }
        Val::of((**ret).clone())
    }

    /// Whether `e` names a property.
    fn is_property(&mut self, e: &'a Expr) -> bool {
        self.property(e).is_some()
    }

    /// The modifiers of the property that `e` names.
    fn property(&mut self, e: &'a Expr) -> Option<&'a [(Modifier, Span)]> {
        let m = match e {
            Expr::Ident(s) if self.find_local(self.text(*s)).is_none() => self.bare_member(self.text(*s)).map(|m| m.0),
            Expr::Member { base, name, .. } => match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                Ty::Meta(t) | Ty::Ptr(t) => self.ix.members(&t, self.text(*name)).0.into_iter().next(),
                t => self.ix.members(&t, self.text(*name)).0.into_iter().next(),
            },
            _ => None,
        };
        match m?.m {
            Member::Property { modifiers, .. } => Some(modifiers),
            _ => None,
        }
    }

    fn args(&mut self, args: &'a [Expr]) {
        for a in args {
            self.expr(a, &Ty::Unknown);
        }
    }

    fn by_ref_arg(&self, a: &Expr) -> bool {
        matches!(a, Expr::Prefix { kw: PrefixKw::Ref | PrefixKw::Out | PrefixKw::Mut, .. })
    }

    /// The arguments' values, each read with the type its parameter has when
    /// only one method is meant.
    fn given_after(&mut self, cands: &[Cand<'a>], args: &'a [Expr], first: &Val) -> Vec<Val> {
        // As methods without the first parameter, what it tells filled in.
        let rest: Vec<Cand<'a>> = cands
            .iter()
            .filter(|c| self.meets(c, std::slice::from_ref(first)) != Tri::No)
            .map(|c| {
                let map = self.bind_targs(c, std::slice::from_ref(first));
                let mut mem = c.mem.clone();
                mem.map.extend(map.iter().cloned());
                Cand {
                    tys: c.tys[1..].iter().map(|t| t.subst(&map)).collect(),
                    ret: c.ret.clone(),
                    params: &c.params[1..],
                    gps: c.gps.clone(),
                    mem,
                }
            })
            .collect();
        self.given(&rest, args)
    }

    pub fn given(&mut self, cands: &[Cand<'a>], args: &'a [Expr]) -> Vec<Val> {
        let fit: Vec<usize> = (0..cands.len()).filter(|&i| self.takes(&cands[i], args)).collect();
        let mut vals = vec![Val::unknown(); args.len()];
        // N45: a lambda where each overload takes a text, a number or an object:
        // its address was written. (The program's own say so themselves.)
        if self.quiet == 0 && fit.len() > 1 && fit.iter().all(|&i| !self.ix.files[cands[i].mem.part.file].user) {
            for (k, a) in args.iter().enumerate() {
                let core = crate::lower::lambda_core(a);
                let method = self.binds_method(a) && self.names_no_value(a);
                if !method && !matches!(core, Expr::Lambda { .. }) {
                    continue;
                }
                let takes = |c: &Cand<'a>| match c.tys.get(k).or(c.tys.last()) {
                    Some(Ty::Prim(_) | Ty::Array(..) | Ty::Nullable(_)) => false,
                    Some(t @ Ty::Named(..)) => t.is_open() || !self.no_function(t) && !self.ix.is_corlib(t, "FormatArg"),
                    Some(t) => !self.no_function(t),
                    None => true,
                };
                if fit.iter().all(|&i| !takes(&cands[i])) {
                    let what = if method { format!("`=> {}` is a method", self.text(a.span())) } else { "this is a lambda".to_string() };
                    self.refuse(a.span(), format!("{what}, and no `{}` takes one", self.ix.decls[cands[fit[0]].mem.owner].name));
                }
            }
        }
        self.tell(args);
        let lambda = |a: &Expr| match a {
            Expr::Named { value, .. } => matches!(crate::lower::lambda_core(value), Expr::Lambda { .. }),
            Expr::Lambda { .. } => true,
            Expr::Prefix { operand, .. } => matches!(**operand, Expr::Lambda { .. }),
            _ => false,
        };
        // The lambdas last: what they take may come from the others.
        let mut fit = fit;
        for last in [false, true] {
            // (N42: those that the others do not fit are not meant.)
            if last && args.iter().any(lambda) {
                let left: Vec<usize> = fit.iter().copied().filter(|&i| self.meets(&cands[i], &vals) != Tri::No).collect();
                if !left.is_empty() {
                    fit = left;
                }
            }
            // (N43: then `.Name`: which type's it is, the others may tell.)
            let order = |dots: bool| args.iter().enumerate().filter(move |(_, a)| dot_name(a).is_some() == dots);
            for (k, a) in order(false).chain(order(true)).filter(|(_, a)| lambda(a) == last) {
                let mut w = None;
                for &i in &fit {
                    let t = self.param_at(&cands[i], args, k);
                    // Its own type parameters are not settled yet.
                    let t = if cands[i].gps.is_empty() {
                        t
                    } else if last {
                        let mut map = self.bind_targs(&cands[i], &vals);
                        map.extend(cands[i].gps.iter().map(|g| (*g, Ty::Unknown)));
                        let t = match t {
                            Some(Ty::Param(p)) => Some(self.delegate_of(&cands[i], &p).unwrap_or(Ty::Param(p))),
                            t => t,
                        };
                        t.map(|t| t.subst(&map))
                    } else {
                        t.filter(|t| !t.is_unknown())
                    };
                    match (&w, t) {
                        (None, Some(t)) => w = Some(t),
                        (Some(x), Some(t)) if *x == t => {}
                        _ => {
                            w = Some(Ty::Unknown);
                            break;
                        }
                    }
                }
                let v = match a {
                    Expr::Named { value, .. } => value,
                    a => a,
                };
                let mut w = w.unwrap_or(Ty::Unknown);
                if (last || self.before(v.span()).ends_with("=>")) && w == Ty::Unknown && fit.len() > 1 {
                    w = self.suited(cands, &fit, args, k, v, &vals);
                }
                if w.is_unknown()
                    && fit.len() > 1
                    && let Some(name) = dot_name(a).or_else(|| case_in(a))
                    && let Some(t) = self.dot_means(cands, &fit, args, k, name, &vals)
                {
                    w = t;
                }
                // N45: `(.)n` and `new .(1)`: the one type among them that it can be.
                if w.is_unknown()
                    && fit.len() > 1
                    && let t @ (Ty::Prim(_) | Ty::Named(..) | Ty::Ptr(_) | Ty::Array(..) | Ty::Nullable(_) | Ty::Sized(..) | Ty::Tuple(_) | Ty::Fn { .. }) = self.one_of(cands, &fit, args, k, v, &vals)
                {
                    w = t;
                }
                // (What a `T` or a `(K, V)` is has the types it has alone.)
                self.plain_tuple = matches!(v, Expr::Tuple { .. })
                    && fit.iter().all(|&i| matches!(self.param_at(&cands[i], args, k), Some(t) if cands[i].gps.iter().any(|g| t.names(g))));
                // N42: `.Red`, one of a `params Col[]`.
                if w.is_unknown()
                    && let Expr::DotIdent { span, name } = v
                    && let [i] = fit[..]
                    && Self::variadic(&cands[i])
                    && k + 1 >= cands[i].tys.len()
                    && let Some(Ty::Array(of, 1)) = cands[i].tys.last().map(|t| self.gone_over_span(t))
                {
                    w = (*of).clone();
                    self.write_enum(*span, *name, &w);
                }
                // N42: one of `params function int()[] all`.
                if (last || self.before(v.span()).ends_with("=>"))
                    && w.is_unknown()
                    && let [i] = fit[..]
                    && Self::variadic(&cands[i])
                    && k + 1 >= cands[i].tys.len()
                    && let Some(Ty::Array(of, 1)) = cands[i].tys.last().map(|t| self.gone_over_span(t))
                    && matches!(&*of, Ty::Fn { .. })
                {
                    w = (*of).clone();
                }
                // N45: what takes its type from where it goes, one of `params T[]`.
                let mut item = None;
                if w.is_unknown()
                    && let [i] = fit[..]
                    && Self::variadic(&cands[i])
                    && cands[i].gps.is_empty()
                    && k + 1 >= cands[i].tys.len()
                    && let Some(Ty::Array(of, 1)) = cands[i].tys.last().map(|t| self.gone_over_span(t))
                    && !of.is_unknown()
                    && !of.is_open()
                    && !matches!(*of, Ty::Param(_))
                    && (matches!(crate::lower::lambda_core(v), Expr::Lambda { .. })
                        || self.before(v.span()).ends_with("=>")
                        || matches!(v, Expr::SizeOf { .. } | Expr::Prefix { kw: PrefixKw::Ref | PrefixKw::Sizeof, .. })
                        || matches!(v, Expr::Cast { ty, .. } if self.text(ty.span()) == ".")
                        || matches!(v, Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, qualifier: None, .. } if self.text(v.span()).contains("box "))
                        || matches!(v, Expr::Prefix { operand, .. } if matches!(&**operand, Expr::Call { callee, .. } if matches!(&**callee, Expr::DotIdent { name, .. } if self.text(*name) == ".")))
                        || args.len() > cands[i].tys.len() && matches!(v, Expr::DotIdent { .. } | Expr::Call { .. } | Expr::Tuple { .. }))
                {
                    item = Some((*of).clone());
                }
                if let Some(of) = item {
                    vals[k] = self.want(v, &of);
                    continue;
                }
                // N42: `list.Add(() => 3)` of functions.
                if last && !w.is_unknown() && matches!(crate::lower::lambda_core(v), Expr::Lambda { params, .. } if params.is_empty()) {
                    self.note_lambda(v, &w);
                }
                vals[k] = self.expr(v, &w);
                // (`=> M` is read as `M`.)
                if let Ty::Meta(t) = &vals[k].ty
                    && !matches!(**t, Ty::Param(_) | Ty::Unknown | Ty::Const(_))
                    && matches!(v, Expr::Ident(_))
                    && self.quiet == 0
                {
                    self.refuse(v.span(), format!("`{}` is a type, and a value is wanted here: `typeof({0})` is one", self.text(v.span())));
                }
                if matches!(w, Ty::Fn { .. }) && vals[k].ty.is_unknown() && self.before(v.span()).ends_with("=>") {
                    vals[k].ty = w.clone();
                }
                // `F(1, ?)`: nobody asks what comes out.
                if matches!(a, Expr::Ident(s) if self.text(*s) == "?") {
                    self.put(a.span(), format!("let __newbf_out{}", a.span().lo));
                }
                // N45: `.A` of a `Mode?`.
                if let (Some(_), Ty::Nullable(_)) = (dot_name(v), &w)
                    && let Expr::DotIdent { span, name } = (match v {
                        Expr::Call { callee, .. } => &**callee,
                        v => v,
                    })
                    && self.text(*name) != "."
                    && !self.edits.iter().any(|e| e.at == name.lo - 1)
                {
                    self.write_enum(*span, *name, &w);
                }
                // N45: `F((1, 2, 3))` of an `int[3]`.
                if matches!(v, Expr::Tuple { .. })
                    && matches!(w, Ty::Sized(..))
                    && let Some(t) = self.written(&w)
                {
                    self.edit(v.span().lo, t);
                }
                // `F((3, 4))` where a struct with a conversion from it is wanted.
                if matches!(v, Expr::Tuple { .. })
                    && matches!(&w, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Struct))
                    && let Some(t) = self.written(&w)
                {
                    self.wrap(v.span(), format!("(({t})"), ")");
                }
            }
        }
        vals
    }

    /// N43: the type of `.Name` or `.(…)`, the argument `k` of a call, where the
    /// overloads take different ones there: the one that has the name, of
    /// those that the other arguments fit. It is written out, as lowering
    /// chooses by what it sees.
    fn dot_means(&mut self, cands: &[Cand<'a>], fit: &[usize], args: &'a [Expr], k: usize, name: Span, vals: &[Val]) -> Option<Ty> {
        let n = self.text(name);
        let mut found: Option<Ty> = None;
        for &i in fit {
            let others = (0..args.len()).filter(|&j| j != k && dot_name(&args[j]).is_none());
            if others.into_iter().any(|j| self.suits(&cands[i], args, vals, j) == Tri::No) {
                continue;
            }
            // (N45: one of a `params S[]`, too.)
            let one = || match cands[i].tys.last() {
                Some(Ty::Array(t, 1)) if Self::variadic(&cands[i]) && k + 1 >= cands[i].tys.len() => Some((**t).clone()),
                _ => None,
            };
            let Some(t) = self.param_at(&cands[i], args, k).or_else(one) else { continue };
            let of = match &t {
                Ty::Nullable(t) => &**t,
                t => t,
            };
            let Ty::Named(id, targs) = of else {
                continue;
            };
            let d = &self.ix.decls[*id];
            let has = match n {
                "." => d.is_value() && !d.is(TypeKind::Enum),
                n => !self.ix.members(of, n).0.is_empty() || !self.ix.methods(of, n).is_empty(),
            };
            if !has {
                continue;
            }
            if (!targs.is_empty() || !d.gps.is_empty()) && (t.is_open() || !cands[i].gps.is_empty()) || found.as_ref().is_some_and(|f| *f != t) {
                return None;
            }
            found = Some(t);
        }
        let t = found?;
        if self.quiet == 0
            && let Some(w) = self.written(match &t {
                Ty::Nullable(t) => t,
                t => t,
            })
        {
            match n {
                "." => self.put(name, w),
                _ => self.edit(name.lo - 1, w),
            }
        }
        Some(t)
    }

    /// N45: what `(.)x`, `new .(…)` or `scope .(…)` is, the argument `k` of a
    /// call, where the overloads take different types there. It is written out,
    /// as lowering took the first.
    fn one_of(&mut self, cands: &[Cand<'a>], fit: &[usize], args: &'a [Expr], k: usize, e: &'a Expr, vals: &[Val]) -> Ty {
        let dot = match e {
            Expr::Cast { ty, .. } if self.text(ty.span()) == "." => ty.span(),
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => match &**operand {
                Expr::Call { callee, .. } if matches!(&**callee, Expr::DotIdent { name, .. } if self.text(*name) == ".") => callee.span(),
                _ => return Ty::Unknown,
            },
            // `F((1, 2, 3))` of an `int[3]`.
            Expr::Tuple { span, .. } => Span { hi: span.lo, ..*span },
            _ => return Ty::Unknown,
        };
        let mut tys: Vec<Ty> = Vec::new();
        for &i in fit {
            if (0..args.len()).any(|j| self.suits(&cands[i], args, vals, j) == Tri::No) {
                continue;
            }
            match self.param_at(&cands[i], args, k) {
                Some(t) if !t.is_unknown() && !t.is_open() && cands[i].gps.is_empty() && !Self::variadic(&cands[i]) => {
                    if !tys.contains(&t) {
                        tys.push(t);
                    }
                }
                _ => return Ty::Unknown,
            }
        }
        match &tys[..] {
            [t] => {
                let of = match (e, t) {
                    (Expr::Prefix { .. }, Ty::Ptr(t)) => &**t,
                    _ => t,
                };
                if matches!(e, Expr::Tuple { .. }) && !matches!(t, Ty::Sized(..)) {
                    return Ty::Unknown;
                }
                if self.quiet == 0 && dot.lo < dot.hi && !matches!(of, Ty::Array(..)) && let Some(w) = self.written(of) {
                    self.put(dot, w);
                }
                tys.swap_remove(0)
            }
            [_, _, ..] if matches!(e, Expr::Cast { .. }) => {
                let shown: Vec<String> = tys.iter().map(|t| format!("`{}`", self.ix.show(t))).collect();
                self.refuse(e.span(), format!("ambiguous: `(.)` may mean a {} here: write the type", shown.join(" or a ")));
                Ty::Unknown
            }
            _ => Ty::Unknown,
        }
    }

    /// N42: what the lambda `e`, the argument `k` of a call, is, where the
    /// overloads take delegates (or functions) of different types: the one it
    /// compiles as, and of two that differ only in what they return the one
    /// that returns what it gives.
    fn suited(&mut self, cands: &[Cand<'a>], fit: &[usize], args: &'a [Expr], k: usize, e: &'a Expr, vals: &[Val]) -> Ty {
        let core = crate::lower::lambda_core(e);
        let arrow = self.before(e.span()).ends_with("=>");
        let (names, body) = match core {
            Expr::Lambda { params, body, .. } => (&params[..], Some(&**body)),
            _ if arrow => (&[][..], None),
            _ => return Ty::Unknown,
        };
        let mut tys: Vec<Ty> = Vec::new();
        for &i in fit {
            // (What the other arguments rule out.)
            if (0..args.len()).any(|j| j != k && self.suits(&cands[i], args, vals, j) == Tri::No) {
                continue;
            }
            match self.param_at(&cands[i], args, k) {
                Some(t @ Ty::Fn { .. }) if cands[i].gps.is_empty() && !t.is_unknown() => {
                    if matches!(&t, Ty::Fn { params, .. } if params.len() == names.len()) && !tys.contains(&t) {
                        tys.push(t);
                    }
                }
                Some(Ty::Param(_) | Ty::Unknown) | None => return Ty::Unknown,
                Some(t) if t.is_unknown() || !cands[i].gps.is_empty() => return Ty::Unknown,
                _ => {}
            }
        }
        // `=> M`: by the parameters of `M`.
        let named = match body {
            Some(Stmt::Expr { expr, .. }) if names.is_empty() => Some(expr),
            None => Some(e),
            _ => None,
        };
        if let Some(of) = named.and_then(|e| self.params_named(e)) {
            tys.clear();
            for &i in fit {
                if let Some(t @ Ty::Fn { .. }) = self.param_at(&cands[i], args, k)
                    && matches!(&t, Ty::Fn { params, .. } if of.iter().any(|o| o[..] == params[..]))
                    && !tys.contains(&t)
                {
                    tys.push(t);
                }
            }
            return if tys.len() == 1 { tys.remove(0) } else { Ty::Unknown };
        }
        let Some(body) = body else { return Ty::Unknown };
        if tys.len() < 2 {
            return tys.pop().unwrap_or(Ty::Unknown);
        }
        let good: Vec<Ty> = tys.iter().filter(|t| self.tried(e, t).0).cloned().collect();
        // (None: the first, for what is wrong with it.)
        let Some(first) = good.first() else { return tys.swap_remove(0) };
        if good.len() == 1 {
            return first.clone();
        }
        let gives = |c: &mut Self, t: &Ty| {
            let Ty::Fn { dlg, params, outs, .. } = t else { return None };
            let open = Ty::Fn { dlg: *dlg, ret: Rc::new(Ty::Unknown), params: params.clone(), outs: outs.clone() };
            match c.tried(e, &open).1 {
                Ty::Fn { ret, .. } if !ret.is_unknown() => Some((*ret).clone()),
                _ if !matches!(body, Stmt::Expr { .. }) && !body.span().text(c.src).contains("return ") => Some(Ty::Void),
                _ => None,
            }
        };
        let same: Vec<Ty> = good
            .iter()
            .filter(|t| {
                let g = gives(self, t);
                matches!(t, Ty::Fn { ret, .. } if g.as_ref() == Some(&**ret))
            })
            .cloned()
            .collect();
        if let [t] = &same[..] {
            return t.clone();
        }
        let shown: Vec<String> = good.iter().map(|t| format!("`{}`", self.ix.show(t))).collect();
        let cast = self.written(first).unwrap_or_else(|| self.ix.show(first));
        self.refuse(e.span(), format!("ambiguous: this lambda may be a {}; say which it is, as in `F(({cast})(scope (x) => …))`, or give the method a variable of the type", shown.join(" or a ")));
        Ty::Unknown
    }

    /// What the methods that `e` names, and does not call, take.
    fn params_named(&mut self, e: &'a Expr) -> Option<Vec<Vec<Ty>>> {
        let all: Vec<Mem<'a>> = match e {
            Expr::Ident(s) if self.find_local(self.text(*s)).is_none() => self.bare_members(self.text(*s))?.0,
            Expr::Member { base, name, conditional: false, .. } => {
                let t = match self.quietly(|c| c.expr(base, &Ty::Unknown)).ty {
                    Ty::Meta(t) => (*t).clone(),
                    t => t,
                };
                self.ix.members(&t, self.text(*name)).0
            }
            _ => return None,
        };
        let of: Vec<Vec<Ty>> = all
            .iter()
            .filter_map(|m| match m.m {
                Member::Method { params, generic_params, .. } if generic_params.is_empty() => Some(self.cand(m.clone(), params, None, &[]).tys),
                _ => None,
            })
            .collect();
        (!of.is_empty()).then_some(of)
    }

    /// Whether `e` can be read as a `t`, and what it is then. Nothing that is
    /// found or written on the way stays.
    fn tried(&mut self, e: &'a Expr, t: &Ty) -> (bool, Ty) {
        let quiet = std::mem::replace(&mut self.quiet, 0);
        let (out, edits, twins, fault) = (self.out.len(), self.edits.len(), self.twin_edits.len(), self.fault);
        let open = self.open_twins.clone();
        let warned = self.warnings.len();
        let seen = std::mem::take(&mut self.seen);
        let read = self.same_read.clone();
        let (untyped, trial) = (self.untyped.take(), self.trial.replace(0));
        let v = self.expr(e, t);
        let good = self.out.len() == out && self.trial == Some(0);
        self.out.truncate(out);
        self.edits.truncate(edits);
        self.twin_edits.truncate(twins);
        self.warnings.truncate(warned);
        (self.fault, self.open_twins, self.seen, self.same_read) = (fault, open, seen, read);
        (self.untyped, self.trial, self.quiet) = (untyped, trial.map(|n| n + u32::from(!good)), quiet);
        (good, v.ty)
    }

    fn variadic(c: &Cand<'a>) -> bool {
        Self::c_variadic(c) || matches!(c.params.last(), Some(p) if matches!(p.modifier, Some((ParamModifier::Params, _))))
    }

    /// N44: what goes into a C function's `...`: a number, a pointer, an object.
    fn c_rest(&mut self, from: usize, args: &'a [Expr], vals: &[Val], name: &str) {
        for (a, v) in args.iter().zip(vals).skip(from) {
            let value = match &v.ty {
                Ty::Tuple(_) | Ty::Nullable(_) | Ty::Sized(..) | Ty::Fn { .. } => true,
                Ty::Named(i, _) => (self.ix.decls[*i].is(TypeKind::Struct) || self.ix.decls[*i].is(TypeKind::Enum)) && !self.ix.is_typed_prim(*i),
                _ => false,
            };
            self.chars_of(v, &Ty::Ptr(Ty::Prim(Prim::C8).into()), a.span());
            if value {
                let text = self.ix.show(&v.ty);
                self.refuse(a.span(), format!("a `{text}` cannot go into the `...` of `{name}`: a number, a pointer, a `char8*` or a `String` can"));
            }
        }
    }

    /// Whether `c` is a C function that ends in `...`.
    fn c_variadic(c: &Cand<'a>) -> bool {
        c.params.len() > 1 && matches!(c.params.last(), Some(p) if p.name.is_none() && p.modifier.is_none() && matches!(p.ty, Type::Var(_)))
    }

    /// Whether `c` takes as many arguments.
    pub fn takes(&self, c: &Cand<'a>, args: &[Expr]) -> bool {
        let this = matches!(c.params.first(), Some(p) if matches!(p.modifier, Some((ParamModifier::This | ParamModifier::ThisRef, _))));
        if this {
            return true;
        }
        let need = c.params.iter().filter(|p| p.default.is_none() && !matches!(p.modifier, Some((ParamModifier::Params, _)))).count() - usize::from(Self::c_variadic(c));
        args.len() >= need && (args.len() <= c.params.len() || Self::variadic(c))
    }

    /// The type wanted of argument `k`; `None` where it is not told.
    /// A `Span<T>` as a `T[]`.
    fn gone_over_span(&self, t: &Ty) -> Ty {
        match t {
            Ty::Named(_, a) if a.len() == 1 && self.ix.is_corlib(t, "Span") => Ty::Array(Rc::new(a[0].clone()), 1),
            t => t.clone(),
        }
    }

    fn param_at(&self, c: &Cand<'a>, args: &[Expr], k: usize) -> Option<Ty> {
        let named = |k: usize| match &args[k] {
            Expr::Named { name, .. } => Some(self.text(*name)),
            _ => None,
        };
        let i = match named(k) {
            Some(n) => {
                let src = self.ix.src(c.mem.part.file);
                c.params.iter().position(|p| p.name.is_some_and(|s| s.text(src) == n))?
            }
            None => k,
        };
        if Self::variadic(c) && i + 1 >= c.params.len() {
            // N41: `F(scope .(1, 2), scope .(3))` of `F(params int[][] rows)`.
            return match c.tys.last() {
                Some(Ty::Array(t, _)) if args.len() > c.params.len() && matches!(**t, Ty::Array(..)) => Some((**t).clone()),
                _ => None,
            };
        }
        c.tys.get(i).cloned()
    }

    /// Whether the program's class `id` can be made only with arguments.
    pub fn makes_only_with(&self, id: usize, targs: &[Ty]) -> bool {
        let d = &self.ix.decls[id];
        let mut some = false;
        self.ix.files[d.file].user
            && d.is(TypeKind::Class)
            && d.parts.iter().all(|p| p.td.attributes.is_empty())
            && self.ix.own(id, targs, "$ctor").into_iter().filter(|m| !has(modifiers(m.m), Modifier::Static) && !self.is_init_block(m)).all(|m| {
                let Member::Constructor { params, .. } = m.m else { return true };
                some = true;
                !self.takes(&self.cand(m.clone(), params, None, &[]), &[])
            })
            && some
    }

    /// How many arguments the methods of `cands` take, as words.
    fn counts(&self, cands: &[Cand<'a>]) -> String {
        let mut n: Vec<usize> = Vec::new();
        let mut open = false;
        for c in cands {
            let need = c.params.iter().filter(|p| p.default.is_none() && !matches!(p.modifier, Some((ParamModifier::Params, _)))).count() - usize::from(Self::c_variadic(c));
            open |= Self::variadic(c);
            n.extend(need..=c.params.len() - usize::from(Self::variadic(c)));
        }
        n.sort_unstable();
        n.dedup();
        let last = n.pop().unwrap_or(0);
        let s = if last == 1 && !open && n.is_empty() { "" } else { "s" };
        if open {
            return format!("{} or more arguments", n.first().copied().unwrap_or(last));
        }
        if n.is_empty() {
            return if last == 0 { "no arguments".into() } else { format!("{last} argument{s}") };
        }
        let n: Vec<String> = n.iter().map(ToString::to_string).collect();
        format!("{} or {last} arguments", n.join(", "))
    }

    /// Whether argument `k` suits `c`.
    fn suits(&self, c: &Cand<'a>, args: &[Expr], vals: &[Val], k: usize) -> Tri {
        let i = match &args[k] {
            Expr::Named { name, .. } => {
                let src = self.ix.src(c.mem.part.file);
                match c.params.iter().position(|p| p.name.is_some_and(|s| s.text(src) == self.text(*name))) {
                    Some(i) => i,
                    None => return Tri::No,
                }
            }
            _ => k,
        };
        let by_ref = self.by_ref_arg(&args[k]);
        if Self::variadic(c) && i + 1 >= c.params.len() {
            let Some(last) = c.tys.last() else { return Tri::Maybe };
            let elem = match last {
                Ty::Array(t, _) | Ty::Sized(t, _) => (**t).clone(),
                Ty::Named(_, a) if self.ix.is_corlib(last, "Span") => a.first().cloned().unwrap_or(Ty::Unknown),
                _ => return Tri::Maybe,
            };
            let one = self.ix.converts(&vals[k], &elem, self.place.decl);
            return if one != Tri::No || args.len() > c.params.len() {
                one
            } else {
                self.ix.converts(&vals[k], last, self.place.decl)
            };
        }
        let (Some(p), Some(t)) = (c.params.get(i), c.tys.get(i)) else { return Tri::Maybe };
        match p.modifier {
            Some((ParamModifier::Ref | ParamModifier::Out | ParamModifier::Mut, _)) => {
                if !by_ref || vals[k].ty.is_unknown() || t.is_unknown() {
                    return Tri::Maybe;
                }
                if vals[k].ty == *t {
                    return Tri::Yes;
                }
                // The same number under another name.
                match (&vals[k].ty, t) {
                    (Ty::Prim(a), Ty::Prim(b)) if a.is_int() && b.is_int() && a.size() == b.size() && a.is_signed() == b.is_signed() => Tri::Yes,
                    (Ty::Prim(_), Ty::Prim(_)) => Tri::No,
                    (Ty::Prim(_), _) | (_, Ty::Prim(_)) => Tri::No,
                    _ => Tri::Maybe,
                }
            }
            // N45: it read the address as the value.
            _ if by_ref => if t.is_open() || matches!(t, Ty::Param(_)) { Tri::Maybe } else { Tri::No },
            _ if self.no_lambda(&args[k], t) => Tri::No,
            _ if self.cannot_be(&args[k], t) => Tri::No,
            _ if !matches!(args[k], Expr::Tuple { .. }) && matches!((&vals[k].ty, t), (Ty::Tuple(_), Ty::Sized(..))) => Tri::No,
            _ => self.ix.converts(&vals[k], t, self.place.decl),
        }
    }

    /// N45: notes what is known of the arguments that take their type from the
    /// parameter, before it is known which method is meant.
    fn tell(&mut self, args: &'a [Expr]) {
        for a in args {
            let a = if let Expr::Named { value, .. } = a { &**value } else { a };
            let at = (self.place.file, a.span().lo);
            let told = match a {
                Expr::Cast { ty, operand, .. } if self.text(ty.span()) == "." => {
                    let v = self.quietly(|c| c.expr(operand, &Ty::Unknown));
                    if v.ty.is_unknown() || v.ty.is_open() {
                        continue;
                    }
                    Told::Cast(v)
                }
                Expr::Prefix { operand, .. } if let Expr::Prefix { kw: PrefixKw::Box, operand: of, .. } = &**operand => {
                    Told::Box(self.quietly(|c| c.expr(of, &Ty::Unknown)).ty)
                }
                Expr::Tuple { elems, .. } => Told::Tuple(elems.iter().map(|e| self.quietly(|c| c.expr(if let Expr::Named { value, .. } = e { value } else { e }, &Ty::Unknown))).collect()),
                _ => {
                    let core = crate::lower::lambda_core(a);
                    let of = match core {
                        Expr::Lambda { params, body, span } if params.is_empty() && self.text(*span).starts_with("=>") => match &**body {
                            Stmt::Expr { expr, .. } => expr,
                            _ => continue,
                        },
                        Expr::Ident(_) | Expr::Member { .. } if self.before(core.span()).ends_with("=>") => core,
                        _ => continue,
                    };
                    match self.params_named(of) {
                        Some(m) => Told::Method(m),
                        None => continue,
                    }
                }
            };
            self.told.insert(at, told);
        }
    }

    /// N45: whether a `T` may be made with so many arguments.
    fn makes_with(&self, id: usize, targs: &[Ty], args: &[Expr]) -> bool {
        let d = &self.ix.decls[id];
        if !d.parts.iter().all(|p| p.td.attributes.is_empty()) || d.is(TypeKind::Enum) {
            return true;
        }
        let all: Vec<_> = self.ix.own(id, targs, "$ctor").into_iter().filter(|m| !has(modifiers(m.m), Modifier::Static) && !self.is_init_block(m)).collect();
        args.is_empty() && (all.is_empty() || d.is_value()) || all.iter().any(|m| {
            let Member::Constructor { params, .. } = m.m else { return true };
            self.takes(&self.cand(m.clone(), params, None, &[]), args)
        })
    }

    /// N45: whether the argument `a`, that has no type by itself, is no `t`.
    fn cannot_be(&self, a: &Expr, t: &Ty) -> bool {
        let a = if let Expr::Named { value, .. } = a { &**value } else { a };
        if t.is_unknown() || t.is_open() || matches!(t, Ty::Param(_)) {
            return false;
        }
        let under = match t {
            Ty::Nullable(t) => &**t,
            t => t,
        };
        if matches!(under, Ty::Param(_)) {
            return false;
        }
        match self.told.get(&(self.place.file, a.span().lo)) {
            Some(Told::Method(of)) => {
                let Ty::Fn { dlg, params, outs, .. } = t else { return false };
                let same = |o: &[Ty]| {
                    o.len() == params.len() && o.iter().zip(params.iter()).all(|(a, b)| a.is_open() || !self.ix.apart(a, b) || self.ix.converts(&Val::of(b.clone()), a, None) != Tri::No)
                };
                return !outs.1 && !of.iter().any(|o| same(o) || !dlg && o.len() + 1 == params.len());
            }
            Some(Told::Cast(v)) => return self.ix.casts(v, t) == Tri::No,
            Some(Told::Tuple(of)) => {
                let goes = |v: &Val, t: &Ty| v.ty.is_open() || self.ix.converts(&Val { constant: v.constant || v.k.is_some(), ..v.clone() }, t, self.place.decl) != Tri::No;
                return match under {
                    Ty::Tuple(to) => to.len() != of.len() || of.iter().zip(to.iter()).any(|(v, (_, t))| !goes(v, t)),
                    // (`F((1, 2, 3))` of an `int[3]`.)
                    Ty::Sized(e, n) => n.is_some_and(|n| n as usize != of.len()) || of.iter().any(|v| !goes(v, e)),
                    _ => self.ix.converts(&Val::of(Ty::Tuple(of.iter().map(|v| (None, v.ty.clone())).collect())), under, self.place.decl) == Tri::No,
                };
            }
            Some(Told::Box(of)) => {
                return match t {
                    Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface) => match of {
                        Ty::Named(f, _) => self.ix.derives(*f, *i) == Tri::No,
                        _ => false,
                    },
                    Ty::Named(..) => !self.ix.is_corlib(t, "Object") && !self.ix.is_corlib(t, "ValueType"),
                    _ => true,
                };
            }
            None => {}
        }
        let made = |t: &Ty, args: &[Expr], class: bool| match t {
            Ty::Named(i, targs) => {
                let d = &self.ix.decls[*i];
                d.is(TypeKind::Interface) || d.is_value() == class || self.ix.is_corlib(t, "Type") || !self.makes_with(*i, targs, args)
            }
            Ty::Array(..) | Ty::Ptr(_) => !class,
            Ty::Tuple(_) | Ty::Sized(..) => class,
            _ => true,
        };
        match a {
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => match &**operand {
                Expr::Call { callee, args, .. } if matches!(&**callee, Expr::DotIdent { name, .. } if self.text(*name) == ".") => made(t, args, true),
                _ => false,
            },
            Expr::Call { callee, args, .. } if matches!(&**callee, Expr::DotIdent { name, .. } if self.text(*name) == ".") => made(under, args, false),
            // (N47: `b ? .A : .None`)
            Expr::Ternary { then, els, .. } => [then, els].into_iter().map(|e| crate::lower::strip_parens(e)).any(|e| dot_name(e).is_some() && self.cannot_be(e, t)),
            Expr::SizeOf { .. } | Expr::OffsetOf { .. } => {
                matches!(under, Ty::Prim(p) if !p.is_int() && !p.is_float()) || matches!(under, Ty::Named(i, _) if self.ix.is_typed_prim(*i))
            }
            _ => {
                let Some(name) = dot_name(a) else { return false };
                let of = match under {
                    Ty::Prim(p) => self.ix.corlib_ty(p.struct_name()),
                    Ty::Ptr(t) => (**t).clone(),
                    t => t.clone(),
                };
                let Ty::Named(id, targs) = &of else { return true };
                let n = self.text(name);
                let emitted = self.ix.decls[*id].parts.iter().any(|p| !p.td.attributes.is_empty()) && self.ix.files[self.ix.decls[*id].file].user;
                let of_result = self.ix.is_corlib(&of, "Result") && targs.iter().any(|t| matches!(t, Ty::Named(i, _) if self.ix.is_case(*i, n)));
                !emitted && !of_result && n != "." && self.known_bases(&of) && self.ix.members(&of, n).0.is_empty() && self.ix.methods(&of, n).is_empty()
            }
        }
    }

    /// Whether `e` is a lambda that can be no `t`: a number, an enum or an
    /// array is none (it got the lambda's address), nor is a delegate with
    /// another number of parameters.
    fn no_lambda(&self, e: &Expr, t: &Ty) -> bool {
        let e = if let Expr::Named { value, .. } = e { &**value } else { e };
        let Expr::Lambda { span, params, .. } = crate::lower::lambda_core(e) else {
            // N45: nor is `=> M`.
            return !matches!(t, Ty::Fn { .. }) && self.binds_method(e) && self.no_function(t);
        };
        match t {
            t if self.no_function(t) => true,
            // (`=> M` has those of `M`; a tuple after `params` is several.)
            Ty::Fn { params: of, outs, .. } => !outs.1 && of.len() != params.len() && !self.text(*span).starts_with("=>"),
            _ => false,
        }
    }

    /// N45: whether `t` is known, and neither a delegate nor a `function`:
    /// upstream makes a lambda of nothing else, `Object` and `void*` neither.
    fn no_function(&self, t: &Ty) -> bool {
        match t {
            Ty::Prim(_) | Ty::Array(..) | Ty::Sized(..) | Ty::Tuple(_) | Ty::Ptr(_) | Ty::Void => true,
            Ty::Nullable(t) => self.no_function(t),
            Ty::Named(..) => true,
            _ => false,
        }
    }

    /// N45: `=> M`, a method without a call, that no `scope` makes a delegate of.
    fn binds_method(&self, e: &Expr) -> bool {
        if self.whole_body == Some(e.span().lo) {
            return false;
        }
        matches!(e, Expr::Ident(_) | Expr::Member { .. } | Expr::Generic { .. })
            // (Not `int Count => mN;`.)
            && self.before(e.span()).strip_suffix("=>").is_some_and(|b| {
                let b = b.trim_end();
                b.ends_with(['=', '(', ',', ':', '?', '{', '[', '+', '-', '*', '/', '%', '&', '|', '^', '<', '>']) || b.ends_with("return") || b.ends_with("=>") || b.ends_with("case")
            })
    }

    fn fit(&self, c: &Cand<'a>, args: &[Expr], vals: &[Val]) -> Tri {
        let mut all = Tri::Yes;
        for k in 0..args.len() {
            match self.suits(c, args, vals, k) {
                Tri::No => return Tri::No,
                Tri::Maybe => all = Tri::Maybe,
                Tri::Yes => {}
            }
        }
        match self.meets(c, vals) {
            Tri::Yes => all,
            t => t,
        }
    }

    /// N47: a call of one of several local functions named `n`: chosen as one
    /// of several methods is, and lowering told which.
    fn local_overload(&mut self, n: &'a str, args: &'a [Expr], span: Span) -> Val {
        let mut cands = Vec::new();
        for l in self.locals.iter().filter(|l| l.name == n) {
            let (Some(Stmt::LocalFunction { params, return_ty, generic_params, .. }), Some(m), Some(owner)) = (l.stmt, self.of, self.place.decl) else {
                cands.clear();
                break;
            };
            let Some(part) = self.ix.decls[owner].parts.iter().find(|p| p.file == self.place.file).copied().filter(|_| generic_params.is_empty()) else {
                cands.clear();
                break;
            };
            let tys = params.iter().map(|p| self.ix.ty(&p.ty, &self.place)).collect();
            let ret = self.ix.ty(return_ty, &self.place);
            cands.push(Cand { mem: Mem { m, owner, part, map: Vec::new() }, params, ret, tys, gps: Vec::new() });
        }
        if cands.is_empty() {
            self.args(args);
            return Val::unknown();
        }
        let vals = self.given(&cands, args);
        let Some(i) = self.resolve_call(&cands, args, &vals, true, n, span) else { return Val::unknown() };
        let c = &cands[i];
        self.saw_inner(n, span, i);
        for (k, a) in args.iter().enumerate() {
            if let Some(t) = c.tys.get(k) {
                self.declare_out(a, t.clone(), true);
            }
        }
        if let Some(a) = args.first() {
            let tys: String = c.params.iter().map(|p| format!("{}|", self.text(p.ty.span()))).collect();
            if !tys.contains(['\n', '/']) {
                self.edit(a.span().lo, format!("/*@local:{tys}*/"));
            }
        }
        Val::of(c.ret.clone())
    }

    /// N44: lowering is told which of several methods of the program is called,
    /// by the parameters that it is written with: `F(/*@F:int[]|*/a)`.
    fn pin(&mut self, cands: &[Cand<'a>], i: usize, vals: &[Val], args: &[Expr]) {
        let c = &cands[i];
        let Some(first) = args.first() else { return };
        // (N46: of the corlib's those that take a delegate beside an interface.)
        let iface = |t: &Ty| matches!(t, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface));
        let beside = || c.tys.iter().enumerate().any(|(k, t)| matches!(t, Ty::Fn { .. }) && cands.iter().any(|o| o.tys.get(k).is_some_and(iface)));
        let ours = self.ix.files[c.mem.part.file].user || beside();
        if self.quiet > 0 || cands.len() < 2 || !c.gps.is_empty() || !ours || vals.iter().any(|v| v.ty.is_unknown()) {
            return;
        }
        let src = self.ix.src(c.mem.part.file);
        let name = match c.mem.m {
            Member::Method { name, .. } => name.text(src),
            _ => "$ctor",
        };
        let mut text = format!("/*@{name}:");
        for (p, ty) in c.params.iter().zip(&c.tys) {
            let t = p.ty.span().text(src);
            if let (Type::Path { .. }, Ty::Fn { params, .. }) = (&p.ty, ty) {
                if t.contains(['\n', '/']) {
                    return;
                }
                text.push_str(&format!("~{}~{t}|", params.len()));
                continue;
            }
            if t.contains(['.', '\n', '/']) {
                return;
            }
            text.push_str(t);
            text.push('|');
        }
        self.edit(first.span().lo, text + "*/");
    }

    pub fn resolve_call(&mut self, cands: &[Cand<'a>], args: &'a [Expr], vals: &[Val], known: bool, name: &str, span: Span) -> Option<usize> {
        if cands.iter().any(|c| Self::c_variadic(c) && !matches!(c.mem.m, Member::Method { body: MethodBody::None, .. })) {
            self.refuse(span, format!("`{name}` takes `...`, which NewBF can call only where it is a C function (`VarArgs` is not here yet; `params` takes any number)"));
            return None;
        }
        let i = self.resolved(cands, args, vals, known, name, span)?;
        if self.quiet == 0 {
            if name == "Assert"
                && let Some(cond) = args.first()
                && !self.ix.files[cands[i].mem.part.file].user
                && self.ix.decls[cands[i].mem.owner].name == "Compiler"
                && self.ix.truth(cond, &self.place, &|n| self.find_local(n).map(|l| l.val.k), 0) == Some(false)
            {
                let said = match args.get(1) {
                    Some(Expr::Str(s)) => self.text(*s).trim_matches('"').to_string(),
                    _ => "Assert failed".to_string(),
                };
                self.refuse(span, said);
            }
            if Self::c_variadic(&cands[i]) {
                self.c_rest(cands[i].params.len() - 1, args, vals, name);
            }
            self.by_place(&cands[i], args, name);
            self.in_order(&cands[i], args);
            // N44: beside an `F(int)`, lowering takes an enum for its number,
            // and beside an `F(Span<T>)` a struct for another.
            if cands.len() > 1 && cands[i].gps.is_empty() {
                for (k, a) in args.iter().enumerate() {
                    if let (Some(to), Some(Val { ty: Ty::Array(..), .. })) = (cands[i].tys.get(k), vals.get(k))
                        && self.ix.is_corlib(to, "Span")
                        && !matches!(a, Expr::Prefix { kw: PrefixKw::Params, .. } | Expr::Named { .. })
                        && cands.iter().any(|c| matches!(c.tys.get(k), Some(Ty::Named(i, _)) if matches!(self.ix.decls[*i].td(), Some(t) if matches!(t.kind, TypeKind::Interface | TypeKind::Class) || c.tys.get(k) != Some(to) && self.ix.is_corlib(&c.tys[k], "Span"))))
                        && let Some(w) = self.written(to)
                    {
                        self.wrap(a.span(), format!("(({w})("), "))");
                    }
                    if let (Some(to @ Ty::Named(f, _)), Some(Val { ty: Ty::Named(e, _), .. })) = (cands[i].tys.get(k), vals.get(k))
                        && self.ix.decls[*f].is(TypeKind::Interface)
                        && (self.ix.decls[*e].is(TypeKind::Enum) && self.ix.is_typed_prim(*e) || self.ix.decls[*e].is(TypeKind::Struct))
                        && let Some(w) = self.written(to)
                    {
                        self.wrap(a.span(), format!("(({w})("), "))");
                    }
                }
            }
        }
        Some(i)
    }

    /// N43: `F<T>(T a, T b)` is given one type.
    fn one_type(&mut self, c: &Cand<'a>, args: &[Expr], vals: &[Val], name: &str) {
        for (i, a) in c.tys.iter().enumerate().take(vals.len()) {
            let Ty::Param(p) = a else { continue };
            if !c.gps.iter().any(|g| *g == &**p) || c.params.get(i).is_some_and(|p| p.modifier.is_some()) {
                continue;
            }
            for (j, b) in c.tys.iter().enumerate().take(vals.len()).skip(i + 1) {
                if a == b
                    && c.params.get(j).is_none_or(|p| p.modifier.is_none())
                    && self.ix.converts(&vals[i], &vals[j].ty, self.place.decl) == Tri::No
                    && self.ix.converts(&vals[j], &vals[i].ty, self.place.decl) == Tri::No
                {
                    let (x, y) = (self.ix.show(&vals[i].ty), self.ix.show(&vals[j].ty));
                    self.refuse(args[j].span(), format!("`{p}` of `{name}` is one type, and it is given a `{x}` and a `{y}`"));
                    return;
                }
            }
        }
    }

    /// N45: `F(a: 1, b: 2)`, named as they stand: the names say nothing more,
    /// and lowering knows more of arguments without them.
    fn in_order(&mut self, c: &Cand<'a>, args: &'a [Expr]) {
        if !args.iter().any(|a| matches!(a, Expr::Named { .. })) || Self::variadic(c) && args.len() < c.params.len() {
            return;
        }
        let src = self.ix.src(c.mem.part.file);
        let stands = args.iter().enumerate().all(|(k, a)| match a {
            Expr::Named { name, .. } => c.params.get(k).and_then(|p| p.name).is_some_and(|n| n.text(src) == self.text(*name)),
            _ => true,
        });
        if !stands {
            return;
        }
        for a in args {
            let Expr::Named { name, value, .. } = a else { continue };
            // (`v: => M`: up to the colon.)
            let rest = self.src.get(name.hi as usize..value.span().lo as usize).unwrap_or("");
            let Some(colon) = rest.find(':') else { continue };
            self.put(Span { hi: name.hi + colon as u32 + 1, ..*name }, String::new());
            // (After what is written before the argument.)
            if self.quiet == 0
                && let Some(e) = self.edits.last_mut()
                && e.at == name.lo
            {
                e.order = i64::MAX;
            }
        }
    }

    /// N43: `ref` and `out` are written at the call too.
    fn by_place(&mut self, c: &Cand<'a>, args: &'a [Expr], name: &str) {
        let src = self.ix.src(c.mem.part.file);
        let user = self.ix.files[c.mem.part.file].user;
        for (k, a) in args.iter().enumerate() {
            let (i, a) = match a {
                Expr::Named { name, value, .. } => (c.params.iter().position(|p| p.name.is_some_and(|s| s.text(src) == self.text(*name))), &**value),
                a => (Some(k), a),
            };
            let Some(p) = i.and_then(|i| c.params.get(i)) else { continue };
            let want = match p.modifier {
                Some((ParamModifier::Ref, _)) => "ref",
                Some((ParamModifier::Out, _)) => "out",
                _ => continue,
            };
            let b = self.before(a.span());
            let before = b.strip_suffix("var").or(b.strip_suffix("let")).unwrap_or(b).trim_end();
            if before.ends_with("..") || self.declares(a) || self.text(a.span()) == "?" {
                continue;
            }
            let given = match a {
                Expr::Prefix { kw: PrefixKw::Ref, .. } => "ref",
                Expr::Prefix { kw: PrefixKw::Out, .. } => "out",
                Expr::Prefix { kw: PrefixKw::Mut, .. } => continue,
                _ => "",
            };
            if given == want || !given.is_empty() && !user {
                continue;
            }
            let n = p.name.map_or("", |s| s.text(src));
            let (a_text, given) = (self.text(a.span()), if given.is_empty() { "it is not".to_string() } else { format!("it is `{given}`") });
            let a_text = a_text.trim_start_matches("ref ").trim_start_matches("out ");
            self.refuse(a.span(), format!("`{name}` takes `{n}` by `{want}`, and {given} here: write `{want} {a_text}`"));
        }
    }

    /// N47: a class's own method that takes the arguments goes before those of
    /// its bases, however well they fit; an `override` is its base's.
    fn nearest(&self, cands: &[Cand<'a>], ok: Vec<(usize, Tri)>) -> Vec<(usize, Tri)> {
        let owner = |i: usize| cands[i].mem.owner;
        if ok.len() < 2 || ok.iter().all(|(i, _)| owner(*i) == owner(ok[0].0)) {
            return ok;
        }
        let over = |i: usize| has(modifiers(cands[i].mem.m), Modifier::Override);
        let ours = |i: usize| self.ix.files[cands[i].mem.part.file].user && !self.ix.decls[owner(i)].is(TypeKind::Interface);
        let Some(&(near, Tri::Yes)) = ok.iter().find(|(i, _)| !over(*i)) else { return ok };
        if !ours(near) {
            return ok;
        }
        let bases = self.ix.bases_deep(owner(near));
        let below: Vec<usize> = ok.iter().map(|(i, _)| *i).filter(|&i| ours(i) && !over(i) && owner(i) != owner(near) && bases.contains(&owner(i))).collect();
        ok.into_iter().filter(|(i, _)| !below.contains(i) && !(over(*i) && below.iter().any(|&b| cands[b].tys == cands[*i].tys))).collect()
    }

    /// N45: of `F(int)` and `F<V>(V) where V : const int`, the second is for a
    /// constant, and the first for anything else.
    fn by_const(&self, cands: &[Cand<'a>], vals: &[Val], ok: Vec<(usize, Tri)>, args: &[Expr]) -> Vec<(usize, Tri)> {
        if ok.len() < 2 || args.iter().any(|a| matches!(a, Expr::Named { .. })) {
            return ok;
        }
        let of: Vec<_> = ok.iter().map(|(i, _)| self.const_params(&cands[*i])).collect();
        if of.iter().all(|c| c.is_empty()) {
            return ok;
        }
        let constant = |k: &usize| vals.get(*k).is_some_and(|v| v.k.is_some());
        let takes: Vec<bool> = of.iter().map(|c| !c.is_empty() && c.iter().all(|(k, _)| constant(k))).collect();
        // (`F<T>(T, int)` beside `F<T, V>(T, V)`, not beside `F<T, V>(List<T>, V)`.)
        let beside = |a: usize, b: usize| {
            let (x, y) = (&cands[ok[a].0].tys, &cands[ok[b].0].tys);
            x.len() == y.len() && x.iter().zip(y).enumerate().all(|(k, (s, t))| of[b].iter().any(|(j, _)| *j == k) || s == t)
        };
        let keep = |a: usize| {
            (of[a].is_empty() || takes[a]) && !(of[a].is_empty() && (0..ok.len()).any(|b| takes[b] && beside(a, b)))
        };
        let left: Vec<_> = (0..ok.len()).filter(|&a| keep(a)).map(|a| ok[a]).collect();
        if left.is_empty() { ok } else { left }
    }

    fn resolved(&mut self, cands: &[Cand<'a>], args: &'a [Expr], vals: &[Val], known: bool, name: &str, span: Span) -> Option<usize> {
        let fit: Vec<usize> = (0..cands.len()).filter(|&i| self.takes(&cands[i], args)).collect();
        let ok: Vec<(usize, Tri)> =
            fit.iter().map(|&i| (i, self.fit(&cands[i], args, vals))).filter(|(_, t)| *t != Tri::No).collect();
        let ok = self.by_const(cands, vals, ok, args);
        let ok = self.nearest(cands, ok);
        match ok[..] {
            [(i, _)] => return Some(i),
            [] => {}
            // One method, and the interface's it stands for.
            [(i, _), ref rest @ ..]
                if cands[i].gps.is_empty()
                    && rest.iter().all(|(j, _)| cands[*j].tys == cands[i].tys && cands[*j].mem.owner != cands[i].mem.owner) =>
            {
                return Some(i);
            }
            _ => {
                // N45: the parameters as the arguments name them.
                let named: Vec<Cand<'a>>;
                let cands = if args.iter().any(|a| matches!(a, Expr::Named { .. })) {
                    let of = |c: &Cand<'a>| (0..args.len()).map(|k| self.placed(c, args, k).and_then(|(i, _)| c.tys.get(i).cloned()).unwrap_or(Ty::Unknown)).collect();
                    named = cands.iter().map(|c| Cand { tys: of(c), ret: c.ret.clone(), params: c.params, gps: c.gps.clone(), mem: c.mem.clone() }).collect();
                    &named[..]
                } else {
                    cands
                };
                let outs = args.iter().any(|a| self.declares(a));
                let exact = |c: &Cand<'a>| {
                    if Self::variadic(c)
                        && let Some((Ty::Array(elem, 1), fixed)) = c.tys.split_last()
                    {
                        let want = fixed.iter().chain(std::iter::repeat(&**elem));
                        return c.gps.is_empty() && vals.len() > fixed.len() && want.zip(vals).all(|(t, v)| *t == v.ty && !t.is_unknown());
                    }
                    // (`F(17, let r)`: an `int` goes to the `int64` of two.)
                    let same = |k: usize, t: &Ty, v: &Val| {
                        *t == v.ty && !t.is_unknown()
                            || outs && v.untyped && v.ty == Ty::Prim(Prim::Int) && *t == Ty::Prim(Prim::I64)
                            || self.declares(&args[k]) && v.ty.is_unknown()
                    };
                    c.gps.is_empty() && c.tys.len() == vals.len() && c.tys.iter().zip(vals).enumerate().all(|(k, (t, v))| same(k, t, v))
                };
                let all: Vec<usize> = ok.iter().map(|(i, _)| *i).collect();
                if let Some(i) = self.tightest(cands, &all, vals) {
                    return Some(i);
                }
                let mut e = ok.iter().filter(|(i, _)| exact(&cands[*i]));
                let one = match (e.next(), e.next()) {
                    (Some((i, _)), None) => Some(*i),
                    (None, _) => self.by_int64(cands, &all, vals).or_else(|| self.best(cands, &all, vals)),
                    _ => self.best(cands, &all, vals),
                };
                // N45: `F(null)` of an `int?` and an `Obj`: the first was taken.
                if one.is_none()
                    && self.quiet == 0
                    && let Some(k) = vals.iter().position(|v| v.ty == Ty::Null)
                    && all.iter().all(|&i| {
                        let c = &cands[i];
                        let alike = |j: usize| j == k && !c.tys[k].is_open() || c.tys[j] == cands[all[0]].tys[j];
                        c.gps.is_empty() && !Self::variadic(c) && self.ix.files[c.mem.part.file].user && c.tys.len() == vals.len() && (0..vals.len()).all(alike)
                    })
                    && all.iter().all(|&i| cands[i].mem.owner == cands[all[0]].mem.owner)
                {
                    let shown: Vec<String> = all.iter().map(|&i| format!("`{}`", self.ix.show(&cands[i].tys[k]))).collect();
                    let cast = self.ix.show(&cands[all[0]].tys[k]);
                    self.refuse(args[k].span(), format!("ambiguous: `null` may be a {} here: say which, as `({cast})null`", shown.join(" or a ")));
                }
                return one;
            }
        }
        if known && fit.is_empty() && self.quiet == 0 && !cands.is_empty() {
            let given = if args.is_empty() { "none".to_string() } else { args.len().to_string() };
            self.say(span, format!("`{name}` takes {}, not {given}", self.counts(cands)), true);
        }
        if !known || fit.is_empty() || self.quiet > 0 {
            return None;
        }
        // Of one method, the argument; of several, what was given.
        if let [i] = fit[..] {
            let c = &cands[i];
            for k in 0..args.len() {
                if self.suits(c, args, vals, k) == Tri::No {
                    let t = self.param_at(c, args, k);
                    // (Said where the lambda was read.)
                    if matches!(&t, Some(t) if self.no_lambda(&args[k], t) || vals[k].ty == *t && !self.by_ref_arg(&args[k])) {
                        continue;
                    }
                    let by_value = k < c.params.len() && c.params[k].modifier.is_none();
                    let m = match t {
                        Some(t) if self.by_ref_arg(&args[k]) && by_value => {
                            format!("`{name}` takes a `{}` by value here, not by `ref`: leave `ref` out", self.ix.show(&t))
                        }
                        Some(t) if vals[k].ty.is_unknown() => format!("`{}` cannot be a `{}`", self.text(args[k].span()), self.ix.show(&t)),
                        Some(t) if !self.by_ref_arg(&args[k]) => self.no_conversion(&vals[k], &t),
                        Some(t) => format!("`{name}` takes a `ref {}`, not a `ref {}`", self.ix.show(&t), self.ix.show(&vals[k].ty)),
                        None => format!("`{name}` does not take a `{}` here", self.ix.show(&vals[k].ty)),
                    };
                    self.refuse(args[k].span(), m);
                }
            }
            return Some(i);
        }
        let given = vals
            .iter()
            .zip(args)
            .map(|(v, a)| match crate::lower::lambda_core(a) {
                Expr::Lambda { params, .. } => format!("a lambda with {} parameter{}", params.len(), if params.len() == 1 { "" } else { "s" }),
                _ if v.ty.is_unknown() => "?".to_string(),
                _ => self.ix.show(&v.ty),
            })
            .collect::<Vec<_>>();
        self.refuse(span, format!("no `{name}` takes ({})", given.join(", ")));
        None
    }

    /// N42: `Math.Max(n, 2)` of `int`s: the corlib here has it for `int64`
    /// alone. What it gives then is an `int` too ([`Self::int_for`]).
    fn by_int64(&self, cands: &[Cand<'a>], ok: &[usize], vals: &[Val]) -> Option<usize> {
        let mut fits = ok.iter().copied().filter(|&i| {
            let c = &cands[i];
            !self.ix.files[c.mem.part.file].user
                && c.gps.is_empty()
                && c.tys.len() == vals.len()
                && c.tys.iter().zip(vals).all(|(t, v)| *t == self.int_for(&v.ty, true))
        });
        if vals.iter().all(|v| v.untyped) {
            return None;
        }
        let one = fits.next()?;
        fits.next().is_none().then_some(one)
    }

    /// The `int64` of an `int`, or the other way.
    fn int_for(&self, t: &Ty, wide: bool) -> Ty {
        match t {
            Ty::Prim(Prim::Int) if wide => Ty::Prim(Prim::I64),
            Ty::Prim(Prim::I64) if !wide => Ty::Prim(Prim::Int),
            t => t.clone(),
        }
    }

    /// Of methods that differ in the integer types a constant goes into
    /// (`F(1000)` of `F(int8)`, `F(int16)` and `F(int)`): the one with the
    /// smallest types that hold it.
    fn tightest(&self, cands: &[Cand<'a>], ok: &[usize], vals: &[Val]) -> Option<usize> {
        let mut best: Option<(Vec<u32>, usize)> = None;
        for &i in ok {
            let c = &cands[i];
            if !c.gps.is_empty() || !self.ix.files[c.mem.part.file].user || c.tys.len() != vals.len() || Self::variadic(c) {
                return None;
            }
            let mut rank = Vec::new();
            for (k, (t, v)) in c.tys.iter().zip(vals).enumerate() {
                match t {
                    Ty::Prim(p) if v.untyped && v.k.is_some() && (p.is_int() || *p == Prim::Int) => {
                        rank.push(p.size() * 4 + u32::from(!p.is_signed()) * 2 + u32::from(matches!(p, Prim::I64 | Prim::U64)));
                    }
                    t if ok.iter().all(|&j| cands[j].tys[k] == *t) => {}
                    _ => return None,
                }
            }
            if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                best = Some((rank, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// N42: `F(v)` of a `T v`, where `F<T>(T)` stands beside `F<T>(T[])`: the
    /// one that takes any `T`. Which would be the better one where `T` is an
    /// array is told to lowering, that refuses such an instance.
    fn opaque(&self, cands: &[Cand<'a>], args: &[Expr], vals: &[Val]) -> Option<(usize, String)> {
        fn open(t: &Ty) -> bool {
            match t {
                Ty::Param(_) => true,
                Ty::Array(t, _) | Ty::Ptr(t) | Ty::Nullable(t) | Ty::Sized(t, _) => open(t),
                Ty::Named(_, a) => a.iter().any(open),
                Ty::Tuple(e) => e.iter().any(|(_, t)| open(t)),
                _ => false,
            }
        }
        // What `t` wants a type parameter in `v` to be.
        fn asks<'t>(t: &'t Ty, v: &'t Ty, out: &mut Vec<(&'t Ty, &'t str)>) {
            match (t, v) {
                (Ty::Param(_), _) => {}
                (t, Ty::Param(n)) => out.push((t, n)),
                (Ty::Array(t, _), Ty::Array(v, _)) | (Ty::Ptr(t), Ty::Ptr(v)) | (Ty::Nullable(t), Ty::Nullable(v)) => asks(t, v, out),
                (Ty::Named(i, a), Ty::Named(j, b)) if i == j => a.iter().zip(b.iter()).for_each(|(t, v)| asks(t, v, out)),
                _ => {}
            }
        }
        // (N45: without twins too, where it is all the program's.)
        let twins = cands.iter().all(|c| self.twin(&c.mem).is_some());
        let own = || cands.iter().all(|c| self.ix.files[c.mem.part.file].user && matches!(c.mem.m, Member::Method { explicit_iface: None, .. }));
        if !vals.iter().any(|v| open(&v.ty)) || !(twins || own()) {
            return None;
        }
        let ok: Vec<usize> = (0..cands.len())
            .filter(|&i| cands[i].tys.len() == vals.len() && self.takes(&cands[i], args) && self.fit(&cands[i], args, vals) != Tri::No)
            .collect();
        let wants = |i: usize| {
            let mut out = Vec::new();
            cands[i].tys.iter().zip(vals).for_each(|(t, v)| asks(t, &v.ty, &mut out));
            out
        };
        let any: Vec<usize> = ok.iter().copied().filter(|&i| wants(i).is_empty()).collect();
        let one = match any[..] {
            [] => return None,
            [i] => i,
            _ => self.best(cands, &any, vals)?,
        };
        if !twins && cands[one].gps.is_empty() {
            return None;
        }
        let (mut kinds, mut plain, mut seen) = (Vec::new(), Vec::new(), Vec::new());
        for &i in &ok {
            let all = wants(i);
            // N45: `F(int)` beside it is the one where `T` is `int`.
            // (One with a `T` of its own lowering does not call there: `!`.)
            if !all.is_empty()
                && !all.iter().any(|(t, _)| open(t) || matches!(t, Ty::Array(..) | Ty::Ptr(_) | Ty::Fn { .. }))
                && let Some(met) = all.iter().map(|(t, n)| Some(format!("typeof({n}) == typeof({})", self.written(t)?))).collect::<Option<Vec<_>>>()
                && let Member::Method { name, .. } = cands[i].mem.m
            {
                let twin = self.twin(&cands[i].mem).map_or(String::new(), |(k, _)| format!("{}{k}", newbf_ir::TWIN_MARK));
                let name = if cands[i].gps.is_empty() { name.text(self.ix.src(cands[i].mem.part.file)) } else { "!" };
                plain.push((all.len(), format!("{}?{name}{}", met.join(" && "), if name == "!" { "" } else { &twin })));
                seen.push(i);
            }
        }
        plain.sort_by_key(|p| std::cmp::Reverse(p.0));
        let told = plain.len();
        let plain = if plain.is_empty() { String::new() } else { format!("/*?{}*/", plain.into_iter().map(|p| p.1).collect::<Vec<_>>().join("|")) };
        let others = ok.iter().filter(|&i| !seen.contains(i));
        for (t, _) in others.flat_map(|&i| wants(i)) {
            let kind = match t {
                Ty::Array(..) | Ty::Ptr(_) => "ptr",
                Ty::Nullable(_) => "Nullable",
                Ty::Tuple(_) => "tuple",
                Ty::Named(id, _) => self.ix.decls[*id].name,
                _ => return None,
            };
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        (!kinds.is_empty() || told > 0).then(|| (one, format!("{plain}/*!{}*/", kinds.join(" "))))
    }

    /// The one of `ok` that is better than each other: none of its parameters
    /// is worse, and one is closer to the argument (its type goes into the
    /// other's, not the other way). Of two alike, the one that is not generic.
    fn best(&self, cands: &[Cand<'a>], ok: &[usize], vals: &[Val]) -> Option<usize> {
        let tys: Vec<Vec<Ty>> = ok
            .iter()
            .map(|&i| {
                let map = self.bind_targs(&cands[i], vals);
                let unnamed = |t: Ty| match t {
                    Ty::Tuple(e) => Ty::Tuple(e.iter().map(|(_, t)| (None, t.clone())).collect()),
                    t => t,
                };
                cands[i].tys.iter().map(|t| unnamed(t.subst(&map))).collect()
            })
            .collect();
        let plain = |i: usize| cands[i].tys.len() == vals.len() && !Self::variadic(&cands[i]);
        let open = |t: &Ty| matches!(t, Ty::Unknown | Ty::Param(_) | Ty::Fn { .. });
        // (`Math.Min(f, 3)` of a `float`.)
        let floats = vals.iter().any(|v| matches!(v.ty, Ty::Prim(Prim::F32 | Prim::F64)))
            && ok.iter().all(|&i| !self.ix.files[cands[i].mem.part.file].user);
        // (N45: and of the program's own.)
        // (A pointer that becomes an object is written here, too.)
        let own = ok.iter().all(|&i| self.ix.files[cands[i].mem.part.file].user) || vals.iter().any(|v| matches!(v.ty, Ty::Ptr(_)));
        if !ok.iter().all(|&i| plain(i)) || !own && !floats && !ok.iter().any(|&i| !cands[i].gps.is_empty()) {
            return None;
        }
        // N42: what becomes a span is added as one, as upstream.
        if let &[a, b] = ok
            && let ([x], [y], [v]) = (&cands[a].tys[..], &cands[b].tys[..], vals)
            && !self.ix.files[cands[a].mem.part.file].user
        {
            for (i, span, any) in [(a, x, y), (b, y, x)] {
                if self.ix.is_corlib(span, "Span") && matches!(any, Ty::Param(_)) && self.ix.converts(v, span, self.place.decl) == Tri::Yes {
                    return Some(i);
                }
            }
        }
        let better = |a: usize, b: usize| {
            let (mut yes, mut alike) = (false, true);
            for ((x, y), v) in tys[a].iter().zip(&tys[b]).zip(vals) {
                if x == y {
                    continue;
                }
                alike = false;
                if open(x) || open(y) || v.ty.is_unknown() {
                    return false;
                }
                let goes = |x: &Ty, y: &Ty| self.ix.converts(&Val::of(x.clone()), y, self.place.decl);
                match (goes(x, y), goes(y, x)) {
                    _ if *x == v.ty => yes = true,
                    _ if *y == v.ty => return false,
                    (Tri::Yes, Tri::No) => yes = true,
                    _ => return false,
                }
            }
            if !alike || yes {
                return yes;
            }
            let (x, y) = (&cands[ok[a]], &cands[ok[b]]);
            if x.gps.is_empty() != y.gps.is_empty() {
                return x.gps.is_empty();
            }
            // `F(List<T>)` before `F(T)`, then what asks for more.
            let wide = |c: &Cand<'a>| c.tys.iter().filter(|t| matches!(t, Ty::Param(_))).count();
            if wide(x) != wide(y) {
                return wide(x) < wide(y);
            }
            // (N42: `F(T[][])` before `F(T[])`.)
            fn deep(t: &Ty) -> usize {
                match t {
                    Ty::Array(t, _) | Ty::Ptr(t) | Ty::Nullable(t) | Ty::Sized(t, _) => 1 + deep(t),
                    Ty::Named(_, a) => a.iter().map(deep).sum::<usize>() + 1,
                    Ty::Tuple(e) => e.iter().map(|(_, t)| deep(t)).sum::<usize>() + 1,
                    _ => 0,
                }
            }
            let depth = |c: &Cand<'a>| c.tys.iter().map(deep).sum::<usize>();
            if depth(x) != depth(y) {
                return depth(x) > depth(y);
            }
            // (What a `T` is here may meet the other as well.)
            let sure = ok.iter().all(|&i| self.meets(&cands[i], vals) != Tri::Maybe);
            sure && (self.asks_more(x, y) || self.goes_over(x, y))
        };
        (0..ok.len()).find(|&a| (0..ok.len()).all(|b| a == b || better(a, b))).map(|a| ok[a])
    }

    /// Whether the type arguments found meet the method's `where` clauses.
    pub fn meets(&self, c: &Cand<'a>, vals: &[Val]) -> Tri {
        let (Member::Method { constraints, .. } | Member::Mixin { constraints, .. }) = c.mem.m else { return Tri::Yes };
        if constraints.is_empty() || c.gps.is_empty() {
            return Tri::Yes;
        }
        let map = self.bind_targs(c, vals);
        let src = self.ix.src(c.mem.part.file);
        let mut at = self.ix.place_in(c.mem.owner, c.mem.part);
        at.gps.extend(c.gps.iter().copied());
        let mut all = Tri::Yes;
        for w in constraints {
            let Some((_, t)) = map.iter().find(|(n, _)| *n == w.name.text(src)) else {
                all = Tri::Maybe;
                continue;
            };
            for k in &w.constraints {
                match self.meets_one(t, k, src, &at, &map) {
                    Tri::No => return Tri::No,
                    Tri::Maybe => all = Tri::Maybe,
                    Tri::Yes => {}
                }
            }
        }
        all
    }

    pub fn meets_one(&self, t: &Ty, k: &'a Type, src: &str, at: &super::ty::Place<'a>, map: &[(&'a str, Ty)]) -> Tri {
        if matches!(t, Ty::Unknown) {
            return Tri::Maybe;
        }
        if matches!(t, Ty::Param(_)) {
            return match self.ix.ty(k, at) {
                Ty::Named(b, _) => self.sequence_kind(b).map_or(Tri::Maybe, |of| self.sequence(t, of).0),
                _ => Tri::Maybe,
            };
        }
        let is = |b: bool| if b { Tri::Yes } else { Tri::No };
        let kind = |f: &dyn Fn(&super::ty::Decl<'a>) -> bool| match t {
            Ty::Named(i, _) => Some(f(&self.ix.decls[*i])),
            _ => None,
        };
        match k.span().text(src).trim() {
            "class" => return is(kind(&|d| d.is_ref()).unwrap_or(matches!(t, Ty::Array(..)))),
            "struct" => return is(kind(&|d| d.is_value()).unwrap_or(!matches!(t, Ty::Array(..) | Ty::Nullable(_)))),
            "struct*" => return is(matches!(t, Ty::Ptr(_))),
            "enum" | "Enum" => return is(kind(&|d| d.is(TypeKind::Enum)).unwrap_or(false)),
            "interface" => return is(kind(&|d| d.is(TypeKind::Interface)).unwrap_or(false)),
            "concrete" => return is(!kind(&|d| d.is(TypeKind::Interface)).unwrap_or(false)),
            "var" => return Tri::Yes,
            _ => {}
        }
        let named = self.ix.ty(k, at).subst(map);
        if !matches!(named, Ty::Named(..))
            && let Ty::Prim(p) = t
            && let Type::Path { segments, .. } = k
            && let Some(of) = segments.last()
            && let Some(b) = p.is_a(of.name.text(src))
        {
            return is(b);
        }
        let Ty::Named(b, named_args) = named else { return Tri::Maybe };
        // N43: what has to be thrown away says so.
        if self.ix.decls[b].name == "IDisposable" && !self.ix.files[self.ix.decls[b].file].user {
            return match t {
                Ty::Prim(_) | Ty::Array(..) | Ty::Tuple(_) | Ty::Sized(..) | Ty::Fn { .. } => Tri::No,
                Ty::Named(a, _) if self.ix.decls[*a].name == "String" => Tri::No,
                // (An attribute may give it more.)
                Ty::Named(a, _) if self.ix.files[self.ix.decls[*a].file].user
                    && self.ix.bases_deep(*a).iter().all(|&i| {
                        let d = &self.ix.decls[i];
                        matches!(d.name, "Object" | "ValueType" | "Enum")
                            || self.ix.files[d.file].user && d.parts.iter().all(|p| p.td.attributes.is_empty())
                    }) => self.ix.derives(*a, b),
                _ => Tri::Maybe,
            };
        }
        if let Some(of) = self.sequence_kind(b) {
            let (is, have) = self.sequence(t, of);
            // (`E<List<int>, String>()` where `A : IEnumerable<B>`.)
            return match (&named_args[..], have) {
                ([want], Some(have)) if is == Tri::Yes && !want.is_unknown() && !have.is_unknown() && *want != have
                    && !matches!((want, &have), (Ty::Param(_) | Ty::Const(_), _) | (_, Ty::Param(_) | Ty::Const(_))) => Tri::No,
                _ => is,
            };
        }
        if !self.ix.files[self.ix.decls[b].file].user {
            // (Our own corlib's types name fewer interfaces than upstream's.)
            return if self.ix.of_others(t, b, &named_args) { Tri::No } else { Tri::Maybe };
        }
        let a = match t {
            Ty::Named(a, _) => *a,
            Ty::Prim(p) => match self.ix.corlib_ty(p.struct_name()) {
                Ty::Named(a, _) => a,
                _ => return Tri::Maybe,
            },
            // (`T*` does what the `T` does.)
            Ty::Ptr(of) => match &**of {
                Ty::Named(a, _) => *a,
                _ => return Tri::No,
            },
            Ty::Array(..) | Ty::Tuple(_) => return Tri::No,
            _ => return Tri::Maybe,
        };
        match self.ix.derives(a, b) {
            Tri::Yes if self.ix.of_others(t, b, &named_args) => Tri::No,
            d => d,
        }
    }

    /// Whether `WriteLine` takes a `t` as an object, not as a text or a number.
    fn is_printed(&self, t: &Ty) -> bool {
        match t {
            Ty::Array(..) | Ty::Tuple(_) => true,
            Ty::Nullable(of) => matches!(**of, Ty::Prim(_)) || self.is_printed(of),
            // (A `char8*` is text.)
            Ty::Ptr(of) => **of != Ty::Prim(Prim::C8),
            // N41: a `Result<int>` or an `int?`, though it converts to its value.
            Ty::Named(_, of)
                if self.ix.is_corlib(t, "Result")
                    && of.first().is_some_and(|t| matches!(t, Ty::Prim(_)) || self.is_printed(t)) =>
            {
                true
            }
            Ty::Named(i, _) => {
                let d = &self.ix.decls[*i];
                let text = self.ix.corlib_ty("StringView");
                !d.is(TypeKind::Enum) && self.ix.converts(&Val::of(t.clone()), &text, None) == Tri::No
            }
            _ => false,
        }
    }

    /// The arguments that are printed, or boxed.
    fn name_printed(&mut self, cands: &[Cand<'a>], chosen: Option<usize>, args: &'a [Expr], vals: &[Val], at: Span) {
        let name = self.text(at);
        let prints = matches!(name, "Write" | "WriteLine" | "Append") && cands.iter().all(|c| !self.ix.files[c.mem.part.file].user);
        for (k, a) in args.iter().enumerate() {
            let t = &vals[k].ty;
            // `WriteLine(x)` of an object or a struct is `WriteLine("{}", x)`.
            if prints && args.len() == 1 && k == 0 && self.is_printed(t) {
                let console = cands.iter().all(|c| self.ix.decls[c.mem.owner].name == "Console");
                match t {
                    Ty::Ptr(of) => self.show_ptr(a, of),
                    t => self.name_it(a, t),
                }
                if !console && name == "Append" {
                    self.edit(at.hi, "F".into());
                }
                if console || name == "Append" {
                    self.wrap(a.span(), "\"{}\", (".into(), ")");
                }
                continue;
            }
            if !matches!(t, Ty::Named(..) | Ty::Prim(_) | Ty::Array(..) | Ty::Ptr(_) | Ty::Param(_) | Ty::Nullable(_) | Ty::Tuple(_)) {
                continue;
            }
            let boxes = |c: &Cand<'a>| {
                let at = self.placed(c, args, k).map_or(k, |p| p.0).min(c.tys.len().saturating_sub(1));
                let t = match c.tys.get(at) {
                    Some(Ty::Array(t, _)) if at + 1 == c.tys.len() && Self::variadic(c) => &**t,
                    Some(Ty::Named(_, a)) if at + 1 == c.tys.len() && Self::variadic(c) && !a.is_empty() => &a[0],
                    Some(t) => t,
                    None => return false,
                };
                self.ix.is_corlib(t, "FormatArg") || self.ix.is_corlib(t, "Object")
            };
            let named = match chosen {
                Some(i) if self.is_whole(&cands[i], args, vals) && k + 1 == args.len() => false,
                Some(i) => boxes(&cands[i]),
                None => cands.iter().any(|c| self.takes(c, args) && boxes(c)),
            };
            match t {
                // (What is boxed otherwise may be taken out again.)
                Ty::Ptr(of) if named && (prints || matches!(name, "AppendF" | "Format")) => self.show_ptr(a, of),
                Ty::Ptr(_) => {}
                t if named || prints => self.name_it(if let Expr::Named { value, .. } = a { value } else { a }, t),
                _ => {}
            }
        }
    }

    fn choose(&self, cands: &[Cand<'a>], vals: &[Val]) -> Option<usize> {
        let fits = |c: &Cand<'a>| {
            c.tys.iter().zip(vals).map(|(t, v)| self.ix.converts(v, t, None)).all(|t| t != Tri::No)
        };
        let mut ok: Vec<usize> = (0..cands.len()).filter(|&i| fits(&cands[i])).collect();
        // (`list[i]` of an `int32`: an `int`, before an `Index`.)
        if ok.len() > 1 {
            let plain = |t: &Ty, v: &Val| t == &v.ty || matches!((t, &v.ty), (Ty::Prim(a), Ty::Prim(b)) if a.is_int() && b.is_int());
            let near: Vec<usize> = ok.iter().copied().filter(|&i| cands[i].tys.iter().zip(vals).all(|(t, v)| plain(t, v))).collect();
            if !near.is_empty() {
                ok = near;
            }
        }
        let exact = |c: &Cand<'a>| c.tys.iter().zip(vals).all(|(t, v)| *t == v.ty);
        match ok[..] {
            [i] => Some(i),
            [..] if let Some(i) = ok.iter().copied().find(|&i| exact(&cands[i])) => Some(i),
            [i, ..] if ok.iter().all(|&j| cands[j].ret == cands[i].ret) => Some(i),
            _ => None,
        }
    }

    /// Whether `m` is what an interface of `t`, no interface itself, asks for.
    fn only_asked(&self, t: &Ty, m: &Mem<'a>) -> bool {
        let iface = |i: usize| self.ix.decls[i].is(TypeKind::Interface);
        iface(m.owner)
            && !matches!(t, Ty::Named(i, _) if iface(*i))
            && match m.m {
                Member::Method { body, .. } => matches!(body, MethodBody::None),
                Member::Property { accessors, .. } => accessors.iter().all(|a| matches!(a.body, MethodBody::None)),
                _ => false,
            }
    }

    /// What the method gives with its type parameters so bound.
    fn ret_with(&self, c: &Cand<'a>, map: &[(&'a str, Ty)]) -> Ty {
        if let Member::Method { return_ty, .. } = c.mem.m
            && self.ix.src(c.mem.part.file).get(return_ty.span().lo as usize..return_ty.span().hi as usize).is_some_and(|t| t.contains("decltype("))
        {
            let mut at = self.ix.place_in(c.mem.owner, c.mem.part);
            at.gps.extend(c.gps.iter().copied());
            let mut bound = map.to_vec();
            bound.extend(c.mem.map.iter().cloned());
            let before = self.ix.bound.replace(bound);
            let t = self.ix.ty(return_ty, &at).subst(&c.mem.map).subst(map);
            self.ix.bound.replace(before);
            return t;
        }
        c.ret.subst(map)
    }

    /// What a method gives of these arguments. (Of two numbers for one `T`,
    /// the wider.)
    fn gives_of(&self, c: &Cand<'a>, vals: &[Val]) -> Ty {
        let t = self.ret_with(c, &self.bind_targs(c, vals));
        let Ty::Param(p) = &c.ret else { return t };
        if !c.gps.iter().any(|g| **g == **p) {
            return t;
        }
        // (A constant is of the others' type; nothing but constants, of what
        // is wanted.)
        let fixed = |v: &Val| v.untyped || v.constant || v.k.is_some();
        let mut at = c.tys.iter().zip(vals).filter(|(t, v)| **t == c.ret && !fixed(v)).map(|(_, v)| v);
        let Some(first) = at.next() else {
            let told = !c.tys.iter().any(|t| *t == c.ret);
            return if told { t } else { Ty::Unknown };
        };
        let mut wide = first;
        for v in at {
            if self.ix.converts(v, &wide.ty, None) == Tri::Yes {
                continue;
            }
            if self.ix.converts(wide, &v.ty, None) != Tri::Yes {
                return Ty::Unknown;
            }
            wide = v;
        }
        wide.ty.clone()
    }

    /// What a method's own type parameters stand for, from its arguments.
    pub fn bind_targs(&self, c: &Cand<'a>, vals: &[Val]) -> Vec<(&'a str, Ty)> {
        let mut out: Vec<(&'a str, Ty)> = Vec::new();
        if c.gps.is_empty() {
            return out;
        }
        // (What a receiver told: `given_after`.)
        out.extend(c.mem.map.iter().filter(|(n, _)| c.gps.contains(n)).cloned());
        // (What a `params T[]` takes one by one.)
        let each = match c.tys.last() {
            Some(Ty::Array(e, 1)) => Some(&**e),
            Some(t @ Ty::Named(_, a)) if a.len() == 1 && self.ix.is_corlib(t, "Span") => Some(&a[0]),
            _ => None,
        };
        let last = c.tys.len().saturating_sub(1);
        let each = each.filter(|_| {
            Self::variadic(c) && !(vals.len() == last + 1 && matches!(vals[last].ty, Ty::Array(..) | Ty::Sized(..) | Ty::Named(..)))
        });
        let pairs = || {
            vals.iter().enumerate().filter_map(|(k, v)| match each {
                Some(e) if k >= last => Some((e, v)),
                _ => c.tys.get(k).map(|t| (t, v)),
            })
        };
        for (t, v) in pairs() {
            if !v.untyped {
                bind_to(t, &v.ty, &c.gps, &mut out);
            }
        }
        // A number written without a type takes the others', or is an `int`.
        for (t, v) in pairs() {
            if v.untyped
                && let Ty::Param(n) = t
                && let Some(g) = c.gps.iter().find(|g| ***g == **n)
                && !out.iter().any(|(m, _)| m == g)
            {
                out.push((g, v.ty.clone()));
            }
        }
        // `where TList : IEnumerable<T>`: `T` from what `TList` is.
        if out.len() < c.gps.len()
            && !out.is_empty()
            && let Member::Method { constraints, .. } = c.mem.m
            && !constraints.is_empty()
        {
            let src = self.ix.src(c.mem.part.file);
            let mut at = self.ix.place_in(c.mem.owner, c.mem.part);
            at.gps.extend(c.gps.iter().copied());
            // (N42: one may wait for what a later one tells.)
            for _ in 0..3 {
                let before = out.len();
                for w in constraints {
                    let Some(t) = out.iter().find(|(n, _)| *n == w.name.text(src)).map(|(_, t)| t.clone()) else { continue };
                    for k in &w.constraints {
                        let k = self.ix.ty(k, &at).subst(&c.mem.map);
                        if matches!(k, Ty::Fn { .. }) {
                            bind_to(&k, &t, &c.gps, &mut out);
                        }
                        let Ty::Named(b, a) = k else { continue };
                        if let Some(of) = self.sequence_kind(b) {
                            if let (Some(p), (_, Some(e))) = (a.first(), self.sequence(&t, of)) {
                                bind_to(p, &e, &c.gps, &mut out);
                            }
                        } else if let Some(Ty::Named(_, x)) = self.seen_as(&t, b, 0) {
                            a.iter().zip(x.iter()).for_each(|(a, b)| bind_to(a, b, &c.gps, &mut out));
                        } else if self.ix.is_corlib(&t, "StringView") && self.ix.decls[b].name == "Span" && a.len() == 1 {
                            // (Upstream's `StringView` is a `Span<char8>`.)
                            bind_to(&a[0], &Ty::Prim(Prim::C8), &c.gps, &mut out);
                        }
                    }
                }
                if out.len() == before || out.len() == c.gps.len() {
                    break;
                }
            }
        }
        // `F f` of `where F : delegate R(T)`, given a lambda: that delegate.
        for (k, g) in c.gps.iter().enumerate() {
            if !out.iter().any(|(n, _)| n == g)
                && (vals.iter().zip(&c.tys).any(|(v, t)| v.ty.is_unknown() && matches!(t, Ty::Param(n) if **n == **g))
                    // (Or nothing says it: upstream takes the delegate.)
                    || !c.tys.iter().any(|t| t.names(g)))
                && let Some(f) = self.delegate_of(c, g)
            {
                let f = f.subst(&out);
                if !c.gps.iter().enumerate().any(|(j, h)| j != k && f.names(h)) {
                    out.push((g, f));
                }
            }
        }
        // N45: `N` of `F<N>(int[N] a) where N : const int`, given an `int[3]`.
        if c.gps.len() > out.len() {
            let src = self.ix.src(c.mem.part.file);
            for (p, v) in c.params.iter().zip(vals) {
                if let (newbf_parser::Type::Sized { size, .. }, Ty::Sized(_, Some(n))) = (&p.ty, &v.ty)
                    && let Expr::Ident(s) = &**size
                    && let Some(g) = c.gps.iter().find(|g| **g == s.text(src))
                    && !out.iter().any(|(m, _)| m == g)
                {
                    out.push((g, Ty::Const(*n as i128)));
                }
            }
        }
        // N45: `V` of `F<V>(V n) where V : const int`, given 100, is that.
        for (k, g) in self.const_params(c) {
            if let Some(Val { ty: Ty::Prim(_), k: Some(n), .. }) = vals.get(k)
                && let Some(x) = out.iter_mut().find(|(m, _)| *m == g)
            {
                x.1 = Ty::Const(*n);
            }
        }
        out
    }

    /// N45: the parameters of `c` whose type is a `V` with `where V : const
    /// int`: what they are given is a constant.
    fn const_params(&self, c: &Cand<'a>) -> Vec<(usize, &'a str)> {
        let Member::Method { constraints, .. } = c.mem.m else { return Vec::new() };
        let src = self.ix.src(c.mem.part.file);
        let is = |g: &str| {
            constraints.iter().any(|w| {
                w.name.text(src) == g
                    && crate::const_type::is_const_where(w, src)
                    && w.constraints.first().is_some_and(|t| t.span().text(src).trim_start_matches('u').starts_with("int"))
            })
        };
        let all = c.params.iter().enumerate().filter(|(_, p)| p.modifier.is_none());
        all.filter_map(|(k, p)| c.gps.iter().find(|g| p.ty.span().text(src) == **g && is(g)).map(|g| (k, *g))).collect()
    }

    /// The `delegate R(A)` of `where P : delegate R(A)`.
    fn delegate_of(&self, c: &Cand<'a>, p: &str) -> Option<Ty> {
        let Member::Method { constraints, .. } = c.mem.m else { return None };
        let src = self.ix.src(c.mem.part.file);
        let mut at = self.ix.place_in(c.mem.owner, c.mem.part);
        at.gps.extend(c.gps.iter().copied());
        let of = constraints.iter().filter(|w| w.name.text(src) == p).flat_map(|w| &w.constraints);
        of.map(|k| self.ix.ty(k, &at).subst(&c.mem.map)).find(|t| matches!(t, Ty::Fn { .. }))
    }

    /// `t` as its base or interface `b`, with the type arguments it has there.
    fn seen_as(&self, t: &Ty, b: usize, deep: u32) -> Option<Ty> {
        let Ty::Named(id, args) = t else { return None };
        if *id == b {
            return Some(t.clone());
        }
        if deep > 20 {
            return None;
        }
        let map: Vec<(&str, Ty)> = self.ix.decls[*id].gps.iter().copied().zip(args.iter().cloned()).collect();
        self.ix.bases(*id).into_iter().flatten().find_map(|x| self.seen_as(&x.subst(&map), b, deep + 1))
    }

    /// Of `IEnumerator` true, of `IEnumerable` false.
    fn sequence_kind(&self, b: usize) -> Option<bool> {
        let d = &self.ix.decls[b];
        match d.name {
            "IEnumerator" if !self.ix.files[d.file].user => Some(true),
            "IEnumerable" if !self.ix.files[d.file].user => Some(false),
            _ => None,
        }
    }

    /// What a `for` over a value of the type `t` gives: what its enumerator's
    /// `GetNext` does, or its `Current`.
    fn gone_over(&self, t: &Ty) -> Ty {
        let ret = |m: &Mem<'a>| match m.m {
            Member::Method { params, return_ty, generic_params, .. } if params.is_empty() && generic_params.is_empty() => {
                self.ix.ty(return_ty, &self.ix.place_in(m.owner, m.part)).subst(&m.map)
            }
            _ => Ty::Unknown,
        };
        let mut t = t.clone();
        if let [m] = &self.ix.members(&t, "GetEnumerator").0[..] {
            t = ret(m);
        }
        if let [m] = &self.ix.members(&t, "GetNext").0[..]
            && let Ty::Named(_, a) = ret(m)
        {
            return a.first().cloned().unwrap_or(Ty::Unknown);
        }
        match &self.ix.members(&t, "Current").0[..] {
            [m] if matches!(m.m, Member::Property { .. }) => self.member_ty(m),
            _ => Ty::Unknown,
        }
    }

    /// Whether `t` is an enumerator, or has one, and what it goes over. (Our
    /// corlib's own types do not all name the interface.)
    fn sequence(&self, t: &Ty, enumerator: bool) -> (Tri, Option<Ty>) {
        let (id, args) = match t {
            Ty::Array(e, _) | Ty::Sized(e, _) => return if enumerator { (Tri::No, None) } else { (Tri::Yes, Some((**e).clone())) },
            Ty::Named(id, args) => (*id, args),
            Ty::Prim(_) | Ty::Ptr(_) | Ty::Tuple(_) => return (Tri::No, None),
            // (A type parameter is what its `where` says.)
            Ty::Param(p) => {
                let mut other = Tri::Maybe;
                for (k, file) in self.asked_of(p) {
                    let Ty::Named(b, a) = self.ix.ty(k, &super::ty::Place { file, ..self.place.clone() }) else { continue };
                    match self.sequence_kind(b) {
                        Some(e) if e == enumerator => return (Tri::Yes, a.first().cloned()),
                        Some(_) => other = Tri::No,
                        None => {}
                    }
                }
                return (other, None);
            }
            _ => return (Tri::Maybe, None),
        };
        let what = if enumerator { "IEnumerator" } else { "IEnumerable" };
        if let Some(b) = self.ix.corlib(what)
            && let Some(Ty::Named(_, a)) = self.seen_as(t, b, 0)
        {
            return (Tri::Yes, a.first().cloned());
        }
        if self.ix.files[self.ix.decls[id].file].user {
            return (if self.known_bases(t) { Tri::No } else { Tri::Maybe }, None);
        }
        let has = !self.ix.methods(t, if enumerator { "GetNext" } else { "GetEnumerator" }).is_empty();
        if !has {
            return (Tri::No, None);
        }
        let plain = ["List", "Span", "HashSet", "ListEnumerator", "SpanEnumerator"].contains(&self.ix.decls[id].name);
        (Tri::Yes, if plain { args.first().cloned() } else { None })
    }

    /// Which of the generic methods of one type that differ in nothing but
    /// their `where` clauses `m` is; `None` where there is only one. Lowering
    /// knows a method by its name and parameters, so each has
    /// a name of its own there.
    /// Or (N40) which of those that differ only in types lowering has as one:
    /// [`Index::same`]. With the type they are told apart in; `MAX` for all.
    fn twin(&self, m: &Mem<'a>) -> Option<(usize, usize)> {
        if let Member::Method { name, generic_params, .. } = m.m
            && generic_params.is_empty()
        {
            if !self.ix.files[m.part.file].user {
                return None;
            }
            let n = name.text(self.ix.src(m.part.file));
            if !self.ix.same_names.contains(n) {
                return None;
            }
            let shape = self.ix.shape(m.m, m.owner, m.part, true)?;
            let told = self.ix.shape(m.m, m.owner, m.part, false)?;
            let all = self.ix.same.get(&(n, shape))?;
            return Some((100 + all.iter().position(|x| *x == told)?, usize::MAX));
        }
        let shape = |m: &Mem<'a>| {
            let Member::Method { generic_params, params, modifiers, constraints, explicit_iface: None, return_ty, name, .. } = m.m else { return None };
            if generic_params.is_empty() || has(modifiers, Modifier::Virtual) || has(modifiers, Modifier::Override) {
                return None;
            }
            // (Without what a call has told of its type parameters.)
            let src = self.ix.src(m.part.file);
            let mut m = m.clone();
            m.map.retain(|(n, _)| !generic_params.iter().any(|g| g.name.text(src) == *n));
            let c = self.cand(m.clone(), params, Some(return_ty), &[]);
            let numbered: Vec<String> = (0..c.gps.len()).map(|i| format!("{i}")).collect();
            let map: Vec<(&str, Ty)> = c.gps.iter().copied().zip(numbered.iter().map(|n| Ty::Param(n.as_str().into()))).collect();
            let tys: Vec<Ty> = c.tys.iter().map(|t| t.subst(&map)).collect();
            let refs: Vec<bool> = params.iter().map(|p| p.modifier.is_some()).collect();
            Some((c.gps.len(), tys, refs, (m.part.file, name.lo), constraints.is_empty()))
        };
        let Member::Method { name, .. } = m.m else { return None };
        if !self.ix.files[m.part.file].user {
            return None;
        }
        let me = shape(m)?;
        // (One of them may ask for nothing: it takes what the others don't.)
        let mut asks = false;
        let mut all: Vec<(usize, u32)> = self
            .ix
            .own(m.owner, &[], name.text(self.ix.src(m.part.file)))
            .iter()
            .filter_map(shape)
            // (N42: or in the types, `F<T>(T a)` beside `F<T>(T[] a)`.)
            .filter(|s| (s.0, s.1.len(), &s.2) == (me.0, me.1.len(), &me.2))
            .map(|s| {
                asks |= !s.4 || s.1 != me.1;
                s.3
            })
            .collect();
        all.sort();
        if all.len() < 2 || !asks { None } else { Some((all.iter().position(|p| *p == me.3)?, m.owner)) }
    }

    /// Which of them is meant depends on a type parameter here.
    fn leave_twins(&mut self, cands: &[Cand<'a>], name: &'a str) {
        if self.quiet == 0 {
            let open: Vec<usize> = cands.iter().filter_map(|c| self.twin(&c.mem)).map(|t| t.1).collect();
            self.open_twins.extend(open.into_iter().map(|o| (o, name)));
        }
    }

    /// N42: whether `a` takes an `IEnumerable` where `b` takes an
    /// `IEnumerator`, and nowhere the other way: what is both is gone over
    /// from its start.
    fn goes_over(&self, a: &Cand<'a>, b: &Cand<'a>) -> bool {
        let kinds = |c: &Cand<'a>| -> Vec<Option<bool>> {
            let Member::Method { constraints, .. } = c.mem.m else { return Vec::new() };
            let mut place = self.ix.place_in(c.mem.owner, c.mem.part);
            place.gps.extend(c.gps.iter().copied());
            let src = self.ix.src(c.mem.part.file);
            let of = |t: &Ty| {
                let Ty::Param(p) = t else { return None };
                let asked = constraints.iter().filter(|w| w.name.text(src) == &**p).flat_map(|w| &w.constraints);
                asked.filter_map(|k| if let Ty::Named(b, _) = self.ix.ty(k, &place) { self.sequence_kind(b) } else { None }).next()
            };
            c.tys.iter().map(of).collect()
        };
        let (a, b) = (kinds(a), kinds(b));
        let over = |a: &[Option<bool>], b: &[Option<bool>]| a.iter().zip(b).any(|p| p == (&Some(false), &Some(true)));
        a.len() == b.len() && over(&a, &b) && !over(&b, &a)
    }

    /// Whether `a` asks for all that `b` does, and more.
    fn asks_more(&self, a: &Cand<'a>, b: &Cand<'a>) -> bool {
        let of = |c: &Cand<'a>| {
            let Member::Method { constraints, .. } = c.mem.m else { return Vec::new() };
            let mut place = self.ix.place_in(c.mem.owner, c.mem.part);
            place.gps.extend(c.gps.iter().copied());
            let src = self.ix.src(c.mem.part.file);
            let all = constraints.iter().flat_map(|w| {
                let at = c.gps.iter().position(|g| *g == w.name.text(src));
                let place = place.clone();
                w.constraints.iter().map(move |k| (at, k.span().text(src).trim(), self.ix.ty(k, &place)))
            });
            all.filter(|(_, k, _)| !matches!(*k, "var" | "concrete")).collect::<Vec<_>>()
        };
        let (a, b) = (of(a), of(b));
        // (An interface is asked for by one that has it, too.)
        let has = |l: &Ty, k: &Ty| matches!((l, k), (Ty::Named(l, _), Ty::Named(k, _)) if l != k && self.ix.derives(*l, *k) == Tri::Yes);
        type Asked<'a> = (Option<usize>, &'a str, Ty);
        let covers = |a: &[Asked<'a>], b: &[Asked<'a>]| {
            b.iter().all(|(i, k, t)| {
                a.iter().any(|(j, l, u)| i == j && (k == l || has(u, t) || *k == "struct" && matches!(*l, "enum" | "struct*")))
            })
        };
        covers(&a, &b) && !covers(&b, &a)
    }

    /// N40: an array given for a `T` whose `GetEnumerator()` the method calls,
    /// or that is to be an `IEnumerable<…>`, goes as a `Span` of it, which has one in our corlib.
    fn as_span(&mut self, cands: &[Cand<'a>], k: usize, v: &mut Val, e: &'a Expr) {
        let (Ty::Array(of, 1) | Ty::Sized(of, _)) = &v.ty else { return };
        let asks = cands.iter().any(|c| {
            matches!(c.tys.get(k), Some(Ty::Param(_))) && {
                let s = c.mem.m.span();
                let text = self.ix.src(c.mem.part.file).get(s.lo as usize..s.hi as usize).unwrap_or("");
                text.contains("GetEnumerator()") || text.split('{').next().is_some_and(|t| t.contains("IEnumerable<"))
            }
        });
        let Some(t) = self.written(of).filter(|_| asks) else { return };
        if let Some(span) = self.ix.generic_here(&["Span"], vec![(**of).clone()], &self.place) {
            self.wrap(e.span(), format!("((Span<{t}>)("), "))");
            *v = Val::of(span);
        }
    }

    /// N42: `l.Add(.. .(3))`: lowering makes it before it knows the method.
    fn made_given(&mut self, a: &'a Expr, t: &Ty) {
        // (N43: `.. scope .()`, where others are left out after it.)
        let (a, object) = match a {
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => (&**operand, true),
            a => (a, false),
        };
        if let Expr::Call { callee, .. } = a
            && let Expr::DotIdent { name, span } = &**callee
            && self.text(*name) == "."
            && matches!(t, Ty::Named(id, _) if if object { self.ix.decls[*id].is(TypeKind::Class) } else { self.ix.decls[*id].is_value() })
            && let Some(t) = self.written(t)
        {
            self.put(*span, t);
        }
    }

    /// What can never be called: a number, a text, a struct.
    fn no_call(&self, t: &Ty) -> bool {
        match t {
            Ty::Prim(_) | Ty::Array(..) | Ty::Sized(..) | Ty::Tuple(_) => true,
            Ty::Named(i, _) => self.ix.decls[*i].is_value(),
            _ => false,
        }
    }

    /// `x.F(a)` of an extension method that is generic, where lowering would
    /// not find it, or not its type arguments: `Type.F<…>(x, a)`.
    fn extension_call(
        &mut self,
        base: &'a Expr,
        name: Span,
        args: &'a [Expr],
        on: &Ty,
        targs: &[Ty],
        callee: &'a Expr,
    ) -> Option<Val> {
        let n = self.text(name);
        let mut cands: Vec<Cand<'a>> = Vec::new();
        for id in 0..self.ix.decls.len() {
            let d = &self.ix.decls[id];
            if !self.ix.files[d.file].user || d.td().is_none_or(|td| !has(&td.modifiers, Modifier::Static)) {
                continue;
            }
            for m in self.ix.own(id, &[], n) {
                if let Member::Method { params, return_ty, generic_params, .. } = m.m
                    && targs.len() <= generic_params.len()
                    && params.first().is_some_and(|p| match p.modifier {
                        Some((ParamModifier::This, _)) => true,
                        // (N43: one by `ref` where lowering would not find it.)
                        Some((ParamModifier::ThisRef, _)) => {
                            params.len() != args.len() + 1 || matches!(params.last(), Some(p) if matches!(p.modifier, Some((ParamModifier::Params, _))))
                        }
                        _ => false,
                    })
                    && self.can_use(&m, &Ty::Unknown)
                {
                    let mut c = self.cand(m.clone(), params, Some(return_ty), targs);
                    let told = c.gps.iter().copied().zip(targs.iter().cloned()).filter(|(_, t)| !left_open(t));
                    c.mem.map.extend(told);
                    cands.push(c);
                }
            }
        }
        if cands.is_empty() || args.iter().any(|a| matches!(a, Expr::Named { .. })) {
            return None;
        }
        if self.ix.log.is_some() {
            self.saw_cands(&cands, n, args, 1, None);
            self.saw_called(name, &cands[0], args, &[], cands.len() == 1);
        }
        let alone = cands.iter().all(|c| c.mem.owner == cands[0].mem.owner);
        // Where namespaces around, or `using`, have some, those of the others
        // are not meant.
        let seen = |c: &Cand<'a>| {
            let ns = &self.ix.decls[c.mem.owner].ns;
            self.place.ns.strip_prefix(&**ns).is_some_and(|r| ns.is_empty() || r.is_empty() || r.starts_with('.'))
                || self.ix.uses(self.place.file, &self.place.ns, ns)
        };
        if cands.iter().any(seen) && !cands.iter().all(seen) {
            let mut keep = cands.iter().map(seen).collect::<Vec<bool>>().into_iter();
            cands.retain(|_| keep.next() == Some(true));
        }
        let mut first = Val::of(on.clone());
        self.as_span(&cands, 0, &mut first, base);
        let alone = alone && first.ty == *on;
        let given = self.given_after(&cands, args, &first);
        let mut vals: Vec<Val> = std::iter::once(first).chain(given).collect();
        for (k, a) in args.iter().enumerate() {
            self.as_span(&cands, k + 1, &mut vals[k + 1], a);
        }
        let fits: Vec<usize> = (0..cands.len())
            .filter(|&i| {
                let c = &cands[i];
                c.tys.len() == vals.len()
                    && !Self::variadic(c)
                    && !args.iter().zip(&c.tys[1..]).any(|(a, t)| matches!(crate::lower::lambda_core(a), Expr::Lambda { .. }) && self.no_call(t))
                    && c.tys.iter().zip(&vals).all(|(t, v)| self.ix.converts(v, t, None) != Tri::No)
                    && self.meets(c, &vals) != Tri::No
            })
            .collect();
        // (Of two that take delegates, the one whose type it is.)
        let is = |i: &&usize| cands[**i].gps.is_empty() && cands[**i].tys.iter().zip(&vals).all(|(t, v)| *t == v.ty && !t.is_unknown());
        let mut same = fits.iter().filter(is);
        let fits = if let (Some(i), None) = (same.next(), same.next()) { vec![*i] } else { fits };
        // N43: with a default value left out, or `params` of any number:
        // called by the type's name, as lowering knows those.
        let loose = fits.is_empty();
        let fits = if loose { (0..cands.len()).filter(|&i| self.fits_loosely(&cands[i], args, &vals)).collect() } else { fits };
        let alone = alone && !loose;
        let i = match fits[..] {
            [i] => i,
            [] => return Some(Val::unknown()),
            _ => match self.best(&cands, &fits, &vals) {
                Some(i) => i,
                None => {
                    self.leave_twins(&cands, n);
                    return Some(Val::unknown());
                }
            },
        };
        let c = &cands[i];
        let map = self.bind_targs(c, &vals);
        self.saw_cands(&cands, n, args, 1, Some(i));
        self.saw_called(name, c, args, &map, true);
        let ret = self.ret_with(c, &map);
        let ret = if matches!(ret, Ty::Param(_)) { Val::unknown() } else { Val::of(ret) };
        if let Some(k) = args.iter().position(|a| self.before(a.span()).ends_with(".."))
            && let Some(t) = c.tys.get(k + 1)
        {
            let t = t.subst(&map);
            self.made_given(&args[k], &t);
            self.given_ty = Some(t);
        }
        self.enum_args(c, args, &vals[1..], 1);
        if loose && Self::variadic(c) && self.rest_is_whole(c, args, &vals) {
            self.say_params(&args[args.len() - 1]);
        }
        let twin = self.twin(&c.mem);
        let told = |g: &&str| c.tys.iter().any(|t| t.names(g));
        // (Lowering does not see through a lambda to the type arguments.)
        let lambda = args.iter().any(|a| matches!(crate::lower::lambda_core(a), Expr::Lambda { .. }));
        let alone = alone && !(lambda && !c.gps.is_empty()) && targs.is_empty();
        // N43: `"a".Is('a')` of `this StringView s`: what it is called on becomes
        // that type first, which lowering does of a written argument.
        let alone = alone && (vals[0].ty == c.tys[0] || vals[0].ty.is_unknown() || !c.gps.is_empty() || match &c.tys[0] {
                Ty::Prim(_) => false,
                Ty::Named(id, _) => !self.ix.decls[*id].is_value(),
                _ => true,
            });
        if self.quiet == 0 && self.ix.same_names.contains(n) {
            self.same_read.insert((self.place.file, name.lo));
        }
        if alone && twin.is_none() && (c.gps.is_empty() || c.gps.iter().all(told)) {
            return Some(ret);
        }
        let bound: Option<Vec<String>> =
            c.gps.iter().map(|g| map.iter().chain(&c.mem.map).find(|(n, _)| n == g).and_then(|(_, t)| self.written(t))).collect();
        // (`static { … }` of a namespace has no name.)
        let owner = if self.ix.decls[c.mem.owner].name.starts_with('{') {
            Some(String::new())
        } else {
            self.written(&self.ix.named(c.mem.owner, Vec::new())).map(|o| o + ".")
        };
        let end = if targs.is_empty() { name.hi } else { callee.span().hi };
        let after = self.src.get(end as usize..).unwrap_or("");
        let open = after.len() - after.trim_start().len();
        let from_edit = self.edits.len();
        let of = twin.map_or(cands[i].mem.owner, |t| t.1);
        if let (Some(bound), Some(owner), true) = (bound, owner, after[open..].starts_with('(')) {
            let (from, to) = (base.span().hi, end + open as u32 + 1);
            let lines = "\n".repeat(self.src[from as usize..to as usize].matches('\n').count());
            let mark = twin.map_or(String::new(), |(k, _)| format!("{}{k}", newbf_ir::TWIN_MARK));
            let of = if bound.is_empty() { String::new() } else { format!("<{}>", bound.join(", ")) };
            let by_ref = if matches!(cands[i].params[0].modifier, Some((ParamModifier::ThisRef, _))) { "ref " } else { "" };
            self.wrap(base.span(), format!("{owner}{n}{mark}{of}({by_ref}"), "");
            self.edit(from, format!("{lines}{}", if args.is_empty() { "" } else { ", " }));
            if self.quiet == 0
                && let Some(e) = self.edits.last_mut()
            {
                e.over = to - from;
            }
        }
        if twin.is_some() {
            self.twin_edits.push((from_edit..self.edits.len(), (of, n)));
        }
        Some(ret)
    }

    /// Whether the last of `args` is all of what `c` takes by `params`.
    fn is_whole(&self, c: &Cand<'a>, args: &[Expr], vals: &[Val]) -> bool {
        let fixed = c.params.len().wrapping_sub(1);
        Self::variadic(c)
            && args.len() == fixed + 1
            && !matches!(args[fixed], Expr::Prefix { kw: PrefixKw::Params | PrefixKw::Ref | PrefixKw::Out, .. })
            && c.tys.last().is_some_and(|last| self.same_array(&vals[fixed].ty, last))
    }

    /// Whether `t` is the array that `params of` is, or goes over.
    fn same_array(&self, t: &Ty, of: &Ty) -> bool {
        matches!((t, &self.gone_over_span(of)), (Ty::Array(a, 1), Ty::Array(b, 1)) if *a == *b && !a.is_unknown())
    }

    fn say_params(&mut self, a: &'a Expr) {
        match a {
            Expr::Ident(_) | Expr::Member { .. } => self.edit(a.span().lo, "params ".into()),
            _ => self.wrap(a.span(), "params (".into(), ")"),
        }
    }

    /// N43: whether the extension method `c` takes `vals` (the receiver first)
    /// of `args`, some left to their default values or gone over by `params`.
    fn fits_loosely(&self, c: &Cand<'a>, args: &'a [Expr], vals: &[Val]) -> bool {
        let Some((first, rest)) = c.tys.split_first() else { return false };
        let map = self.bind_targs(c, vals);
        let after = Cand {
            tys: rest.iter().map(|t| t.subst(&map)).collect(),
            ret: c.ret.clone(),
            params: &c.params[1..],
            gps: c.gps.clone(),
            mem: c.mem.clone(),
        };
        let fixed = after.params.len().saturating_sub(1);
        self.ix.converts(&vals[0], first, None) != Tri::No
            && self.takes(&after, args)
            && (!Self::variadic(c) || args.len() >= fixed)
            && self.fit(&after, args, &vals[1..]) != Tri::No
            && self.meets(c, vals) != Tri::No
    }

    /// As [`Self::is_whole`], of an extension method and what follows the
    /// receiver.
    fn rest_is_whole(&self, c: &Cand<'a>, args: &[Expr], vals: &[Val]) -> bool {
        c.params.len() == args.len() + 1
            && matches!(args.last(), Some(a) if !matches!(a, Expr::Prefix { .. }) || matches!(a, Expr::Prefix { kw: PrefixKw::Scope | PrefixKw::New, .. }))
            && c.tys.last().zip(vals.last()).is_some_and(|(last, v)| self.same_array(&v.ty, last))
    }

    /// N41: `F(1)` of `F(int a, int b = 5, params int[] c)`: lowering takes
    /// the arguments before the `params` as they are, so the 5 is written.
    fn left_before_params(&mut self, c: &Cand<'a>, args: &[Expr], span: Span) {
        let fixed = c.params.len().saturating_sub(1);
        if !Self::variadic(c) || args.len() >= fixed || args.iter().any(|a| matches!(a, Expr::Named { .. })) {
            return;
        }
        let src = self.ix.src(c.mem.part.file);
        let plain = |e: &Expr| match e {
            Expr::Unary { op: UnOp::Neg, operand, .. } => matches!(**operand, Expr::Int(_) | Expr::Float(_)),
            e => matches!(e, Expr::Int(_) | Expr::Float(_) | Expr::Char(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null(_)),
        };
        let given: Option<Vec<&str>> = c.params[args.len()..fixed]
            .iter()
            .map(|p| p.default.as_ref().filter(|d| plain(d)).map(|d| d.span().text(src)))
            .collect();
        if let Some(given) = given
            && self.text(span).ends_with(')')
        {
            self.edit(span.hi - 1, format!("{}{}", if args.is_empty() { "" } else { ", " }, given.join(", ")));
        }
    }

    /// `F(x)` of a generic `F`, where lowering would choose or infer
    /// otherwise: the type arguments are written behind the name.
    fn infer_targs(&mut self, cands: &[Cand<'a>], i: usize, name: Span, args: &[Expr], vals: &[Val], twins: bool) {
        let c = &cands[i];
        for (k, g) in self.const_params(c) {
            if let Some(Expr::Ident(s)) = args.get(k)
                && self.find_local(self.text(*s)).is_some_and(|l| !l.val.constant && l.val.k.is_none() && matches!(l.val.ty, Ty::Prim(_)))
            {
                self.refuse(*s, format!("`{}` wants a constant for `{g}`, and `{}` is none", self.text(name), self.text(*s)));
                return;
            }
        }
        let method = matches!(c.mem.m, Member::Method { .. });
        // (`x.F()` of an extension: `extension_call` has seen to it.)
        let extends = matches!(c.params.first(), Some(p) if matches!(p.modifier, Some((ParamModifier::This | ParamModifier::ThisRef, _))))
            && args.len() != c.params.len();
        // (`=> M` is bound by lowering, where it infers.)
        let arrow = args.iter().any(|a| {
            let t = self.text(a.span());
            let t = t.strip_prefix("scope").or(t.strip_prefix("new")).unwrap_or(t);
            t.trim_start().starts_with("=>") || self.before(a.span()).ends_with("=>")
        });
        // (The type `delegate void(String, params Span<Object>)` would lose
        // its `params`.)
        let src = self.ix.src(c.mem.part.file);
        let spread = matches!(c.mem.m, Member::Method { constraints, .. }
            if constraints.iter().any(|w| w.span.text(src).contains("params ")));
        if spread || c.gps.is_empty() || !method || extends || arrow || self.quiet > 0 {
            return;
        }
        let map = self.bind_targs(c, vals);
        let bound: Option<Vec<&Ty>> = c.gps.iter().map(|g| map.iter().find(|(n, _)| n == g).map(|(_, t)| t)).collect();
        let Some(bound) = bound else { return };
        let erased = |t: &Ty| match t {
            Ty::Named(i, _) => self.ix.decls[*i].is(TypeKind::Enum) && !self.ix.has_payload(*i),
            Ty::Prim(p) => p.is_char() || matches!(p, Prim::I64 | Prim::U64),
            // (What this code's own `T` is called, only its name says.)
            Ty::Param(_) | Ty::Const(_) | Ty::Array(..) | Ty::Ptr(_) | Ty::Nullable(_) | Ty::Tuple(_) => true,
            _ => false,
        };
        // (Lowering finds a `T` given as it is, or as a type's argument.)
        let by_lambda = c.tys.iter().any(|t| matches!(t, Ty::Fn { .. } | Ty::Array(..) | Ty::Ptr(_) | Ty::Nullable(_) | Ty::Tuple(_)));
        let beside = cands.iter().any(|c| c.gps.is_empty());
        // (A delegate type is written only where nothing else tells the rest.)
        let told = |g: &&str| c.tys.iter().any(|t| t.names(g));
        let lambda = c.tys.iter().zip(args).any(|(t, a)| {
            matches!((t, crate::lower::lambda_core(a)), (Ty::Param(_), Expr::Lambda { .. }))
        });
        if bound.iter().any(|t| matches!(t, Ty::Fn { .. })) && !twins && !lambda && c.gps.iter().all(told) {
            return;
        }
        let by_where = !c.gps.iter().all(told);
        // (Nor does it look into every argument: `F(Vec(1, 2))`.)
        // (N42: nor which of several locals of a name is meant.)
        let by_value = |s: &Span| {
            self.hidden.contains(self.text(*s))
                || self.find_local(self.text(*s)).is_some_and(|l| !l.declared && !l.made && l.kind != LocalKind::Param)
        };
        let made = args.iter().any(|a| match a {
            // (`let x`, which is to have the type.)
            Expr::Ident(s) if self.after_word(*s, "let") || self.after_word(*s, "var") => true,
            Expr::Call { .. } | Expr::Unary { .. } | Expr::Binary { .. } | Expr::Index { .. } | Expr::Initializer { .. } => true,
            Expr::Tuple { .. } | Expr::Ternary { .. } | Expr::Paren { .. } => true,
            // (A local that took its type from its value.)
            Expr::Ident(s) => by_value(s),
            // N42: `F(s.Length)`, `F(sizeof(int))`, `F(n = 3)`.
            Expr::Member { .. } | Expr::MixinCall { .. } | Expr::SizeOf { .. } | Expr::TypeOf { .. } | Expr::Interp { .. } => true,
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, .. } => true,
            Expr::Assign { .. } | Expr::PostInc { .. } | Expr::PostDec { .. } | Expr::OffsetOf { .. } => true,
            Expr::Prefix { kw: PrefixKw::Ref | PrefixKw::Out | PrefixKw::Mut, operand, .. } => match &**operand {
                Expr::Ident(s) => by_value(s),
                _ => true,
            },
            _ => false,
        });
        // (The type's own goes before an extension method for any type.)
        let own = self.ix.ext_methods.contains(self.text(name)) && !has(modifiers(c.mem.m), Modifier::Static);
        // (A local that a lambda captured has no type where instances are made.)
        if !(std::mem::take(&mut self.through_ptr) || twins || own || self.method.nested || by_where || by_lambda || lambda || beside || made || bound.iter().any(|t| erased(t))) {
            return;
        }
        if let Some(list) = bound.iter().map(|t| self.written(t)).collect::<Option<Vec<_>>>() {
            self.edit(name.hi, format!("<{}>", list.join(", ")));
        }
    }

    /// The arguments of a constructor of `t`.
    fn construct(&mut self, t: &Ty, args: &'a [Expr], span: Span) {
        let Ty::Named(id, targs) = t else { return self.args(args) };
        let d = &self.ix.decls[*id];
        // (What is looked up here has the type's own alone.)
        let root = std::mem::take(&mut self.own_only).then(|| self.ix.project(d.parts[0]));
        let was = root.map(|p| self.ix.from.replace(p));
        let mems = self.ix.own(*id, targs, "$ctor");
        was.map(|p| self.ix.from.set(p));
        let mems: Vec<Mem<'a>> =
            mems.into_iter().filter(|m| !has(modifiers(m.m), Modifier::Static) && !self.is_init_block(m)).collect();
        let user = self.ix.files[d.file].user;
        let cands: Vec<Cand<'a>> = mems
            .into_iter()
            .filter_map(|m| match m.m {
                Member::Constructor { params, .. } => Some(self.cand(m.clone(), params, None, &[])),
                _ => None,
            })
            .collect();
        let vals = self.given(&cands, args);
        let known = (user || self.ix.files[self.place.file].user) && !cands.is_empty();
        // N43: one that declares a constructor has none without arguments but
        // what it declares.
        if args.is_empty() && self.makes_only_with(*id, targs) {
            self.refuse(span, format!("`{}` has no constructor without arguments", d.name));
        }
        // N43: which one a `null` is for, upstream cannot tell either.
        if d.name == "String" && !user && args.len() == 1 && matches!(args[0], Expr::Null(_)) {
            self.refuse(args[0].span(), "`null` may be a `String` or a `char8*` here: write which, as `(String)null`".into());
        }
        let chosen = self.resolve_call(&cands, args, &vals, known, d.name, span);
        if self.ix.log.is_some() {
            self.saw_construct(t, &cands, chosen, args);
        }
        if let Some(i) = chosen {
            self.pin(&cands, i, &vals, args);
        }
        // `this(params T[] all)`: lowering is given the array.
        if let Some(i) = chosen
            && Self::variadic(&cands[i])
            && let Some(last) = cands[i].tys.last()
        {
            let fixed = cands[i].params.len() - 1;
            let elem = match last {
                Ty::Array(e, 1) => Some(e.clone()),
                Ty::Named(id, a) if self.ix.decls[*id].name == "Span" => a.first().map(|t| Rc::new(t.clone())),
                _ => None,
            };
            if let Some(Expr::Prefix { kw: PrefixKw::Params, operand, span, .. }) = args.get(fixed) {
                self.put(Span { hi: operand.span().lo, ..*span }, String::new());
            } else if !(args.len() == fixed + 1 && (vals[fixed].ty == *last || matches!(vals[fixed].ty, Ty::Array(..))))
                && let Some(t) = elem.and_then(|e| self.written(&e))
            {
                if args.len() > fixed {
                    // (N43: noted, for `this(StringView)` beside it takes one too.)
                    self.edit(args[fixed].span().lo, format!("{}{t}[]*/scope {t}[](", super::NOTE));
                    self.edit(args[args.len() - 1].span().hi, "))".into());
                } else {
                    let comma = if args.is_empty() { "" } else { ", " };
                    self.edit(span.hi - 1, format!("{comma}scope {t}[0]"));
                }
            }
        }
        if let Some(i) = chosen {
            // (Lowering does not tell `this(IEnumerator<T>)` from the others.)
            let iface = |t: &Ty| matches!(t, Ty::Named(i, _) if self.ix.decls[*i].is(TypeKind::Interface));
            self.name_texts(&cands, i, args, &vals);
            self.enum_args(&cands[i], args, &vals, 0);
            // N45: (`this(Object o)` given a `char8` had a number.)
            if !vals.iter().any(|v| matches!(v.ty, Ty::Array(..))) {
                self.name_printed(&cands, chosen, args, &vals, span);
            }
            if cands.iter().any(|c| c.tys.iter().any(iface)) {
                for (k, a) in args.iter().enumerate() {
                    let Some(to) = self.param_at(&cands[i], args, k) else { continue };
                    let from = &vals[k].ty;
                    if matches!(to, Ty::Named(..))
                        && (matches!(from, Ty::Array(..)) || iface(&to) && matches!(from, Ty::Named(i, _) if self.ix.decls[*i].is_value()))
                        && let Some(t) = self.written(&to)
                    {
                        self.wrap(a.span(), format!("(({t})("), "))");
                    }
                }
            }
        }
        if let Some(i) = chosen
            && user
        {
            let m = cands[i].mem.clone();
            self.accessible(&m, span, t);
            self.mark_ctor(&m, args, span);
            if let Some(last) = args.last()
                && let Some(mark) = self.ctor_twin(&m)
            {
                self.before_paren(last.span().hi, format!(", (char32{mark})null"));
            }
        }
    }

    /// `Result<StringView>`
    fn holds_view(&self, t: &Ty) -> bool {
        matches!(t, Ty::Named(_, a) if self.ix.is_corlib(t, "Result") && a.first().is_some_and(|t| self.ix.is_corlib(t, "StringView")))
    }

    /// N42: a text given to a `Span<char8>` is the `String` it is written as.
    /// Where another of `cands` takes a pointer, it is named as what the one
    /// chosen takes: for lowering a text is a `char8*` before all else.
    fn name_texts(&mut self, cands: &[Cand<'a>], i: usize, args: &'a [Expr], vals: &[Val]) {
        let c = &cands[i];
        for (k, v) in vals.iter().enumerate() {
            let Some((i, a)) = self.placed(c, args, k) else { continue };
            if c.tys.get(i).is_some_and(|t| self.ix.is_corlib(t, "Span"))
                && self.ix.is_corlib(&v.ty, "String")
                && gives_literal(a)
                && !matches!(a, Expr::Str(_))
            {
                self.wrap(a.span(), "(String)(".into(), ")");
            }
            if c.tys.get(i).is_some_and(|t| self.holds_view(t)) && self.ix.is_corlib(&v.ty, "String") {
                self.wrap(a.span(), "(StringView)(".into(), ")");
            }
            // (A text is a `char8*` there before it is anything else.)
            if c.tys.len() == vals.len()
                && gives_literal(a)
                && self.ix.is_corlib(&v.ty, "String")
                && let Some(t @ Ty::Named(..)) = c.tys.get(i)
                && (self.ix.is_corlib(t, "String") || self.ix.is_corlib(t, "StringView"))
                && vals.len() > 1
                && cands.iter().any(|o| o.tys.len() == c.tys.len() && matches!(o.tys[i], Ty::Ptr(_)))
                && let Some(t) = self.written(t)
            {
                self.wrap(a.span(), format!("({t})("), ")");
            }
        }
    }

    /// Constructors of a type that lowering has as one (`this(int)` beside
    /// `this(int64)`): all but the first get a parameter more, of a pointer
    /// type that tells which. The stars of it.
    fn ctor_twin(&self, m: &Mem<'a>) -> Option<String> {
        let Member::Constructor { params, .. } = m.m else { return None };
        if params.is_empty() || !self.ix.files[m.part.file].user {
            return None;
        }
        let shape = self.ix.shape(m.m, m.owner, m.part, true)?;
        let told = self.ix.shape(m.m, m.owner, m.part, false)?;
        let mut all: Vec<String> = self
            .ix
            .own(m.owner, &[], "$ctor")
            .iter()
            .filter(|o| self.ix.shape(o.m, o.owner, o.part, true).as_ref() == Some(&shape))
            .filter_map(|o| self.ix.shape(o.m, o.owner, o.part, false))
            .collect();
        all.sort();
        all.dedup();
        match all.iter().position(|x| *x == told)? {
            0 => None,
            k => Some("*".repeat(k + 1)),
        }
    }

    /// Put `text` before the `)` that follows the byte `at`.
    pub(super) fn before_paren(&mut self, at: u32, text: String) {
        let after = self.src.get(at as usize..).unwrap_or("");
        if let Some(i) = after.find(|c: char| !c.is_whitespace())
            && after[i..].starts_with(')')
        {
            self.edit(at + i as u32, text);
        }
    }

    /// N45: whether `t` is an enum that declares constructors.
    fn enum_ctors(&self, t: &Ty) -> bool {
        let Ty::Named(i, targs) = t else { return false };
        self.ix.decls[*i].is(TypeKind::Enum) && self.ix.own(*i, targs, "$ctor").iter().any(|m| !has(modifiers(m.m), Modifier::Static))
    }

    /// N45: the constructor `m` of an enum is a method that changes a value,
    /// and beside it one that makes a value and calls it.
    fn enum_ctor(&mut self, m: &'a Member, end: u32) {
        let Member::Constructor { span, params, chain, body, .. } = m else { return };
        let src = self.src;
        let from = params.first().map_or(span.hi, |p| p.ty.span().lo) as usize;
        let Some(this) = src[..from.max(span.lo as usize + 4)].rfind("this") else { return };
        let Some(open) = src[this..].find('(').map(|i| this + i) else { return };
        let mut deep = 0;
        let Some(close) = src[open..].bytes().position(|b| {
            deep += i32::from(b == b'(') - i32::from(b == b')');
            deep == 0
        }) else {
            return;
        };
        let (close, at) = (open + close, |lo: usize, hi: usize| Span { lo: lo as u32, hi: hi as u32, ..*span });
        self.put(at(this, this + 4), "void __init".into());
        self.edit(close as u32 + 1, " mut".into());
        if let (Some(c), MethodBody::Block(b)) = (chain, body)
            && let Expr::Call { callee, .. } = &**c
            && matches!(**callee, Expr::This(_))
        {
            self.put(at(close + 1, c.span().hi as usize), String::new());
            self.edit(b.span().lo + 1, format!(" __init{};", src.get(callee.span().hi as usize..c.span().hi as usize).unwrap_or("()")));
        }
        let names = params.iter().filter_map(|p| {
            let n = self.text(p.name?);
            Some(match p.modifier {
                Some((ParamModifier::Ref, _)) => format!("ref {n}"),
                Some((ParamModifier::Out, _)) => format!("out {n}"),
                Some((ParamModifier::Params, _)) => format!("params {n}"),
                _ => n.to_string(),
            })
        });
        let names: Vec<String> = names.collect();
        let given = src[open + 1..close].replace('\n', " ");
        self.edit(end, format!(" public static Self __make({given}) {{ Self __e = default; __e.__init({}); return __e; }} ", names.join(", ")));
    }

    /// `this { … }`, which every constructor runs first.
    pub(super) fn is_init_block(&self, m: &Mem<'a>) -> bool {
        let Member::Constructor { params, body: MethodBody::Block(b), .. } = m.m else { return false };
        params.is_empty() && self.ix.src(m.part.file).get(..b.span().lo as usize).is_some_and(|s| s.trim_end().ends_with("this") || s.trim_end().ends_with('='))
    }

    fn ctor_chain(&mut self, c: &'a Expr, id: usize) {
        let Expr::Call { callee, args, span } = c else { return };
        let t = match &**callee {
            Expr::This(_) => self.this().ty,
            Expr::Base(_) => self.ix.base_class(id).unwrap_or(Ty::Unknown),
            _ => Ty::Unknown,
        };
        // (A protected constructor is there for this.)
        let friend = matches!(t, Ty::Named(..));
        if !friend {
            return self.args(args);
        }
        self.chaining = true;
        self.own_only = matches!(**callee, Expr::This(_)) && self.before(*span).ends_with(']') && self.before(*span).rsplit('[').next().is_some_and(|a| a.contains("NoExtension"));
        self.construct(&t, args, *span);
        self.chaining = false;
    }
}

impl<'a> Index<'a> {
    pub fn named_here(&self, n: &str, at: &Place<'a>) -> Found {
        self.generic_here(&[n], Vec::new(), at).map_or(Found::Maybe, Found::Ty)
    }

    pub fn named_path(&self, path: &[&str], at: &Place<'a>) -> Option<Ty> {
        self.generic_here(path, Vec::new(), at)
    }
}

/// Whether `e` does nothing but give a value.
fn only_reads(e: &Expr) -> bool {
    match e {
        Expr::Ident(_) | Expr::This(_) | Expr::Int(_) | Expr::Float(_) | Expr::Char(_) | Expr::Bool(_) => true,
        Expr::Member { base, .. } => only_reads(base),
        Expr::Paren { inner, .. } => only_reads(inner),
        Expr::Binary { lhs, rhs, .. } => only_reads(lhs) && only_reads(rhs),
        _ => false,
    }
}

/// The parts of `a, (b, c)`, each with where it begins.
fn tuple_parts(inner: &str) -> Vec<(usize, &str)> {
    let (mut out, mut depth, mut lo) = (Vec::new(), 0, 0);
    for (i, c) in inner.char_indices() {
        depth += i32::from(c == '(') - i32::from(c == ')');
        if c == ',' && depth == 0 {
            out.push((lo, &inner[lo..i]));
            lo = i + 1;
        }
    }
    out.push((lo, &inner[lo..]));
    out
}
