//! Lazy `[Coroutine]` generators (docs/design/iterators-lazy.md, IL-T0..T2b).
//!
//! A `[Coroutine]` generator `static List<E> Gen(args) { … yield return …; }`
//! is rewritten, as source text, into a resumable value-struct enumerator
//! `__GenF_K` appended at the end of its file, and the method body + return
//! type are replaced so the method constructs and returns that enumerator. The
//! `foreach` enumerator branch drives it unchanged (`GetEnumerator` /
//! `MoveNext` / `Current` / `Dispose` by name on a concrete value struct).
//!
//! The synthesized `MoveNext` is a `while (true)` dispatcher over `mState`:
//! each state is one straight-line segment of the generator body that ends by
//! yielding (`mCurrent = e; mState = next; return true;`), jumping to another
//! state (`mState = s; continue;`), or finishing (`mState = -1; return false;`).
//! Every value live across a yield lives in a field of the enumerator
//! (captured args `mA_*`, loop induction `mL_*`/`mR_hi*`, cross-yield locals
//! `mL_*`), so no SSA value crosses a resume.
//!
//! Supported shapes: any nesting of blocks, `if`/`else` and loops (range `for
//! (var i in a...b)` / `a..<b`, `while`, C-style `for`) down to the `yield
//! return`s (N6: an `if` with a yield below becomes branch states that rejoin;
//! a nested yielding loop gets its own head/update/exit states, so the resume
//! state is every enclosing loop's counter, spilled). `yield break` may appear
//! anywhere. Everything else falls back to the eager path with a stderr
//! note. The enumerator is a non-generic struct, so generic generators and
//! generic owner types fall back as well (v1).

use crate::fxmap::{HashMap, HashSet};

use newbf_parser::{BinOp, Expr, InterpPart, Member, MethodBody, Modifier, Param, ParamModifier, Stmt, Type};

/// The loop form of a [`Shape::SingleLoop`] generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoopForm {
    /// `for (var i in lo...hi)` / `lo..<hi` (a `Stmt::ForEach` over a range).
    Range,
    /// `while (cond)`, incl. `while (true)`.
    While,
    /// C-style `for (init; cond; update)`, incl. `for (;;)`.
    CFor,
}

/// The feasibility class of a generator body (IL-T1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    StraightLine,
    SingleLoop(LoopForm),
    /// Yields under an `if`, in nested loops, or in more than one loop: the
    /// general structured lowering (each `if`/loop becomes states that rejoin).
    Structured,
    Unsupported(String),
}

/// The three disjoint sets of state the enumerator spills into fields
/// (iterators-lazy §3.1 step 3), by source name, in first-seen order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Partition {
    /// Parameters referenced by the body (`mA_<name>`).
    pub captured: Vec<String>,
    /// Synthesized range-loop state: the loop variable and the hidden bound
    /// (`cur:<name>`, `hi`).
    pub induction: Vec<String>,
    /// User locals live across a yield (`mL_<name>`).
    pub locals: Vec<String>,
}

fn is_yield_loop(s: &Stmt) -> bool {
    matches!(s, Stmt::While { .. } | Stmt::For { .. } | Stmt::ForEach { .. } | Stmt::DoWhile { .. })
        && contains_yield_return(s)
}

fn contains_yield_return(s: &Stmt) -> bool {
    let mut found = false;
    walk_stmts(s, &mut |st| {
        if matches!(st, Stmt::YieldReturn { .. }) {
            found = true;
        }
    });
    found
}

/// Pre-order walk over a statement tree (not into expressions).
fn walk_stmts(s: &Stmt, f: &mut dyn FnMut(&Stmt)) {
    f(s);
    match s {
        Stmt::Block { stmts, .. } | Stmt::Locals { decls: stmts, .. } => stmts.iter().for_each(|x| walk_stmts(x, f)),
        Stmt::If { then, els, .. } => {
            walk_stmts(then, f);
            if let Some(e) = els {
                walk_stmts(e, f);
            }
        }
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::ForEach { body, .. } | Stmt::Defer { body, .. } => {
            walk_stmts(body, f)
        }
        Stmt::For { init, init_extra, body, .. } => {
            if let Some(i) = init {
                walk_stmts(i, f);
            }
            init_extra.iter().for_each(|x| walk_stmts(x, f));
            walk_stmts(body, f);
        }
        Stmt::Switch { arms, .. } => arms.iter().for_each(|a| a.body.iter().for_each(|x| walk_stmts(x, f))),
        _ => {}
    }
}

fn body_stmts(s: &Stmt) -> Vec<&Stmt> {
    match s {
        Stmt::Block { stmts, .. } => stmts.iter().collect(),
        other => vec![other],
    }
}

/// Check one statement that contains a `yield return` (recursively): only
/// blocks, `if`s and the supported loop forms may carry yields down to the
/// `yield return` itself. `in_loop`: inside a yielding loop (a `switch` there
/// would hide `continue`s the transform must rewrite).
fn check_yielding(s: &Stmt, in_loop: bool) -> Result<(), String> {
    let loop_body = match s {
        Stmt::YieldReturn { .. } => return Ok(()),
        Stmt::Block { stmts, .. } => {
            for st in stmts {
                check_child(st, in_loop)?;
            }
            return Ok(());
        }
        Stmt::If { then, els, .. } => {
            check_child(then, in_loop)?;
            if let Some(e) = els {
                check_child(e, in_loop)?;
            }
            return Ok(());
        }
        Stmt::While { body, .. } | Stmt::For { body, .. } => body,
        Stmt::ForEach { iter: Expr::Binary { op: BinOp::Range | BinOp::ClosedRange, .. }, body, .. } => body,
        Stmt::ForEach { .. } => return Err("`foreach` over a collection contains a yield".into()),
        Stmt::DoWhile { .. } => return Err("a `do`-`while` loop contains a yield".into()),
        Stmt::Switch { .. } => return Err("a `yield return` inside a `switch`".into()),
        _ => return Err("a `yield return` nested in an unsupported statement".into()),
    };
    check_child(loop_body, true)
}

fn check_child(s: &Stmt, in_loop: bool) -> Result<(), String> {
    if contains_yield_return(s) {
        return check_yielding(s, in_loop);
    }
    if in_loop {
        let mut bad = false;
        walk_stmts(s, &mut |x| bad |= matches!(x, Stmt::Switch { .. }));
        if bad {
            return Err("a `switch` inside the yielding loop".into());
        }
    }
    Ok(())
}

/// Classify a generator body (the method's `{ … }` block).
pub(crate) fn classify_generator_shape(body: &Stmt) -> Shape {
    if let Err(why) = check_child(body, false) {
        return Shape::Unsupported(why);
    }
    // Statement kinds the transform does not rewrite.
    let mut bad = None;
    walk_stmts(body, &mut |x| match x {
        Stmt::Return { .. } => bad = Some("a `return` statement"),
        Stmt::Defer { .. } => bad = Some("a `defer`"),
        Stmt::Locals { .. } => bad = Some("a multi-declarator local"),
        Stmt::LocalFunction { .. } | Stmt::MixinDecl { .. } => bad = Some("a local function"),
        Stmt::Break { label: Some(_), .. } | Stmt::Continue { label: Some(_), .. } => bad = Some("a labelled jump"),
        _ => {}
    });
    if let Some(b) = bad {
        return Shape::Unsupported(b.into());
    }
    let top = body_stmts(body);
    let structured = top
        .iter()
        .any(|s| !matches!(s, Stmt::YieldReturn { .. }) && !is_yield_loop(s) && contains_yield_return(s));
    let loops: Vec<&&Stmt> = top.iter().filter(|s| is_yield_loop(s)).collect();
    if structured || loops.len() > 1 {
        return Shape::Structured;
    }
    let Some(s) = loops.first() else {
        return Shape::StraightLine;
    };
    let (f, lbody) = match s {
        Stmt::While { body, .. } => (LoopForm::While, body),
        Stmt::For { body, .. } => (LoopForm::CFor, body),
        Stmt::ForEach { body, .. } => (LoopForm::Range, body),
        _ => unreachable!(),
    };
    if body_stmts(lbody).iter().any(|st| !matches!(st, Stmt::YieldReturn { .. }) && contains_yield_return(st)) {
        return Shape::Structured;
    }
    Shape::SingleLoop(f)
}

/// The synthesized enumerator for one generator.
pub(crate) struct Lowered {
    /// Replaces the generator method's `{ … }` body.
    pub body: String,
    /// Replaces the `List<E>` return type.
    pub ret_ty: String,
    /// The top-level struct declaration, appended to the file.
    pub decl: String,
    #[cfg_attr(not(test), allow(dead_code))]
    pub partition: Partition,
}

/// Jump targets of the yielding loop, for `break` / `continue` in its body.
#[derive(Clone, Copy)]
struct LoopCtx {
    brk: usize,
    cont: usize,
}

struct Synth<'a> {
    src: &'a str,
    owner: String,
    owner_statics: HashSet<String>,
    /// Instance members of a class owner (instance generators): a bare
    /// reference becomes `this.mThis.name`.
    owner_instance: HashSet<String>,
    instance: bool,
    params: Vec<(String, String)>,
    /// Every local declared in the body: name → declared type text (None for
    /// `var` until inferred).
    local_tys: HashMap<String, Option<String>>,
    /// Range induction variable names (always spilled).
    induction: Vec<String>,
    spilled: HashSet<String>,
    // Pass-1 records: name → declaring state / states referencing it.
    decl_state: HashMap<String, usize>,
    ref_states: HashMap<String, HashSet<usize>>,
    used_params: Vec<String>,
    states: Vec<String>,
    cur: usize,
    hi_slots: usize,
    error: Option<String>,
}

impl<'a> Synth<'a> {
    fn fail(&mut self, why: &str) {
        if self.error.is_none() {
            self.error = Some(why.to_string());
        }
    }

    fn new_state(&mut self) -> usize {
        self.states.push(String::new());
        self.states.len() - 1
    }

    fn emit(&mut self, text: &str) {
        let c = self.cur;
        self.states[c].push_str(text);
        self.states[c].push(' ');
    }

    fn local_field(name: &str) -> String {
        format!("this.mL_{name}")
    }

    /// Record/rewrite one identifier leaf. Returns its replacement, if any.
    fn ident(&mut self, name: &str) -> Option<String> {
        if self.local_tys.contains_key(name) || self.induction.iter().any(|n| n == name) {
            self.ref_states.entry(name.to_string()).or_default().insert(self.cur);
            if self.spilled.contains(name) {
                return Some(Self::local_field(name));
            }
            return None;
        }
        if self.params.iter().any(|(n, _)| n == name) {
            if !self.used_params.iter().any(|n| n == name) {
                self.used_params.push(name.to_string());
            }
            return Some(format!("this.mA_{name}"));
        }
        if self.owner_statics.contains(name) {
            return Some(format!("{}.{name}", self.owner));
        }
        if self.instance && self.owner_instance.contains(name) {
            return Some(format!("this.mThis.{name}"));
        }
        None
    }

    /// Collect identifier replacements inside `e`.
    fn expr_edits(&mut self, e: &Expr, out: &mut Vec<(usize, usize, String)>) {
        match e {
            Expr::Ident(s) => {
                if let Some(r) = self.ident(s.text(self.src)) {
                    out.push((s.lo as usize, s.hi as usize, r));
                }
            }
            Expr::Int(_)
            | Expr::Float(_)
            | Expr::Char(_)
            | Expr::Str(_)
            | Expr::Bool(_)
            | Expr::Null(_)
            | Expr::SizeOf { .. }
            | Expr::OffsetOf { .. }
            | Expr::TypeOf { .. }
            | Expr::DotIdent { .. } => {}
            Expr::This(s) if self.instance => out.push((s.lo as usize, s.hi as usize, "this.mThis".into())),
            Expr::This(_) | Expr::Base(_) => self.fail("`this`/`base` in a coroutine body"),
            Expr::CondDecl { .. } => self.fail("a declaration in a condition in a coroutine body"),
            Expr::Paren { inner: x, .. }
            | Expr::Unary { operand: x, .. }
            | Expr::PostInc { operand: x, .. }
            | Expr::PostDec { operand: x, .. }
            | Expr::Prefix { operand: x, .. }
            | Expr::Cast { operand: x, .. }
            | Expr::Generic { base: x, .. }
            | Expr::Member { base: x, .. }
            | Expr::Named { value: x, .. } => self.expr_edits(x, out),
            Expr::Binary { lhs, rhs, .. } => {
                self.expr_edits(lhs, out);
                self.expr_edits(rhs, out);
            }
            Expr::Assign { target, value, .. } => {
                self.expr_edits(target, out);
                self.expr_edits(value, out);
            }
            Expr::Ternary { cond, then, els, .. } => {
                self.expr_edits(cond, out);
                self.expr_edits(then, out);
                self.expr_edits(els, out);
            }
            Expr::Call { callee, args, .. } | Expr::MixinCall { callee, args, .. } => {
                self.expr_edits(callee, out);
                args.iter().for_each(|a| self.expr_edits(a, out));
            }
            Expr::Index { base, args, .. } => {
                self.expr_edits(base, out);
                args.iter().for_each(|a| self.expr_edits(a, out));
            }
            Expr::Tuple { elems, .. } => elems.iter().for_each(|a| self.expr_edits(a, out)),
            Expr::Interp { parts, .. } => {
                for p in parts {
                    if let InterpPart::Hole(h) = p {
                        self.expr_edits(h, out);
                    }
                }
            }
            Expr::Initializer { .. } => self.fail("an initializer expression"),
            Expr::Lambda { .. } => self.fail("a lambda"),
            Expr::Block { .. } => self.fail("a block expression"),
            Expr::Error(_) => self.fail("a malformed expression"),
        }
    }

    fn splice(&self, lo: usize, hi: usize, mut edits: Vec<(usize, usize, String)>) -> String {
        edits.sort_by_key(|e| (e.0, e.1));
        let mut out = String::new();
        let mut cursor = lo;
        for (a, b, t) in edits {
            if a >= cursor && b <= hi {
                out.push_str(&self.src[cursor..a]);
                out.push_str(&t);
                cursor = b;
            }
        }
        out.push_str(self.src.get(cursor..hi).unwrap_or(""));
        out
    }

    fn expr_text(&mut self, e: &Expr) -> String {
        let mut ed = Vec::new();
        self.expr_edits(e, &mut ed);
        let sp = e.span();
        self.splice(sp.lo as usize, sp.hi as usize, ed)
    }

    /// Collect replacements inside a plain (non-yielding-loop) statement.
    /// `lp` is the enclosing yielding loop (for `break`/`continue`), `None`
    /// inside a nested loop or outside any loop.
    fn stmt_edits(&mut self, s: &Stmt, lp: Option<LoopCtx>, out: &mut Vec<(usize, usize, String)>) {
        let span = s.span();
        let (lo, hi) = (span.lo as usize, span.hi as usize);
        match s {
            Stmt::Expr { expr, .. } => self.expr_edits(expr, out),
            Stmt::Local { name, init, .. } => {
                let n = name.text(self.src).to_string();
                self.decl_state.insert(n.clone(), self.cur);
                if self.spilled.contains(&n) {
                    let rhs = init.as_ref().map(|e| self.expr_text(e));
                    let text = match rhs {
                        Some(r) => format!("{} = {r};", Self::local_field(&n)),
                        None => ";".to_string(),
                    };
                    out.push((lo, hi, text));
                } else if let Some(e) = init {
                    self.expr_edits(e, out);
                }
            }
            Stmt::Block { stmts, .. } => stmts.iter().for_each(|x| self.stmt_edits(x, lp, out)),
            Stmt::If { cond, then, els, .. } => {
                self.expr_edits(cond, out);
                self.stmt_edits(then, lp, out);
                if let Some(e) = els {
                    self.stmt_edits(e, lp, out);
                }
            }
            Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                self.expr_edits(cond, out);
                self.stmt_edits(body, None, out);
            }
            Stmt::For { init, init_extra, cond, update, update_extra, body, .. } => {
                if let Some(i) = init {
                    self.stmt_edits(i, None, out);
                }
                init_extra.iter().for_each(|x| self.stmt_edits(x, None, out));
                if let Some(c) = cond {
                    self.expr_edits(c, out);
                }
                if let Some(u) = update {
                    self.expr_edits(u, out);
                }
                update_extra.iter().for_each(|x| self.expr_edits(x, out));
                self.stmt_edits(body, None, out);
            }
            Stmt::ForEach { iter, body, name, .. } => {
                let n = name.text(self.src);
                if self.local_tys.contains_key(n) || self.params.iter().any(|(p, _)| p == n) {
                    self.fail("a `foreach` variable shadows a local");
                }
                self.expr_edits(iter, out);
                self.stmt_edits(body, None, out);
            }
            Stmt::Switch { scrutinee, arms, .. } => {
                self.expr_edits(scrutinee, out);
                for a in arms {
                    for p in a.pattern.iter().chain(a.extra.iter()).chain(a.guard.iter()) {
                        self.expr_edits(p, out);
                    }
                    a.body.iter().for_each(|x| self.stmt_edits(x, None, out));
                }
            }
            Stmt::YieldBreak { .. } => out.push((lo, hi, "{ this.mState = -1; return false; }".into())),
            Stmt::Break { .. } => {
                if let Some(l) = lp {
                    out.push((lo, hi, format!("{{ this.mState = {}; continue; }}", l.brk)));
                }
            }
            Stmt::Continue { .. } => {
                if let Some(l) = lp {
                    out.push((lo, hi, format!("{{ this.mState = {}; continue; }}", l.cont)));
                }
            }
            Stmt::Empty(_) => {}
            Stmt::YieldReturn { .. } => self.fail("a nested `yield return`"),
            _ => self.fail("an unsupported statement"),
        }
    }

    fn plain(&mut self, s: &Stmt, lp: Option<LoopCtx>) {
        let mut ed = Vec::new();
        self.stmt_edits(s, lp, &mut ed);
        let sp = s.span();
        let t = self.splice(sp.lo as usize, sp.hi as usize, ed);
        self.emit(&t);
    }

    fn goto(&mut self, st: usize) {
        self.emit(&format!("this.mState = {st}; continue;"));
    }

    /// Compile a statement list into states starting at `self.cur`.
    fn seq(&mut self, stmts: &[&Stmt], lp: Option<LoopCtx>) {
        for s in stmts {
            match s {
                Stmt::YieldReturn { value, .. } => {
                    let v = self.expr_text(value);
                    let next = self.new_state();
                    self.emit(&format!("this.mCurrent = {v}; this.mState = {next}; return true;"));
                    self.cur = next;
                }
                s if is_yield_loop(s) => self.lp(s),
                Stmt::Block { stmts, .. } if contains_yield_return(s) => {
                    let v: Vec<&Stmt> = stmts.iter().collect();
                    self.seq(&v, lp)
                }
                Stmt::If { cond, then, els, .. } if contains_yield_return(s) => {
                    // `if (c) A else B` with a yield below: A and B become
                    // their own states that rejoin at `join`.
                    let c = self.expr_text(cond);
                    let t = self.new_state();
                    let e = els.as_ref().map(|_| self.new_state());
                    let join = self.new_state();
                    self.emit(&format!(
                        "if ({c}) {{ this.mState = {t}; continue; }} this.mState = {}; continue;",
                        e.unwrap_or(join)
                    ));
                    self.cur = t;
                    self.seq(&body_stmts(then), lp);
                    self.goto(join);
                    if let (Some(e), Some(eb)) = (e, els) {
                        self.cur = e;
                        self.seq(&body_stmts(eb), lp);
                        self.goto(join);
                    }
                    self.cur = join;
                }
                s => self.plain(s, lp),
            }
        }
    }

    /// Compile the yielding loop.
    fn lp(&mut self, s: &Stmt) {
        match s {
            Stmt::While { cond, body, .. } => {
                let head = self.new_state();
                let exit = self.new_state();
                self.goto(head);
                self.cur = head;
                let c = self.expr_text(cond);
                self.emit(&format!("if (!({c})) {{ this.mState = {exit}; continue; }}"));
                self.seq(&body_stmts(body), Some(LoopCtx { brk: exit, cont: head }));
                self.goto(head);
                self.cur = exit;
            }
            Stmt::For { init, init_extra, cond, update, update_extra, body, .. } => {
                if let Some(i) = init {
                    self.plain(i, None);
                }
                for i in init_extra {
                    self.plain(i, None);
                }
                let head = self.new_state();
                let upd = self.new_state();
                let exit = self.new_state();
                self.goto(head);
                self.cur = head;
                if let Some(c) = cond {
                    let c = self.expr_text(c);
                    self.emit(&format!("if (!({c})) {{ this.mState = {exit}; continue; }}"));
                }
                self.seq(&body_stmts(body), Some(LoopCtx { brk: exit, cont: upd }));
                self.goto(upd);
                self.cur = upd;
                for u in update.iter().chain(update_extra.iter()) {
                    let t = self.expr_text(u);
                    self.emit(&format!("{t};"));
                }
                self.goto(head);
                self.cur = exit;
            }
            Stmt::ForEach { name, iter: Expr::Binary { op, lhs, rhs, .. }, body, .. } => {
                let n = name.text(self.src).to_string();
                self.ref_states.entry(n.clone()).or_default().insert(self.cur);
                let hi_slot = self.hi_slots;
                self.hi_slots += 1;
                let lo_t = self.expr_text(lhs);
                let hi_t = self.expr_text(rhs);
                let var = Self::local_field(&n);
                self.emit(&format!("{var} = {lo_t}; this.mR_hi{hi_slot} = {hi_t};"));
                let head = self.new_state();
                let upd = self.new_state();
                let exit = self.new_state();
                self.goto(head);
                self.cur = head;
                let pred = if *op == BinOp::ClosedRange { "<=" } else { "<" };
                self.emit(&format!("if (!({var} {pred} this.mR_hi{hi_slot})) {{ this.mState = {exit}; continue; }}"));
                self.seq(&body_stmts(body), Some(LoopCtx { brk: exit, cont: upd }));
                self.goto(upd);
                self.cur = upd;
                self.emit(&format!("{var} = {var} + 1;"));
                self.goto(head);
                self.cur = exit;
            }
            _ => self.fail("an unsupported loop"),
        }
    }

    fn run(&mut self, body: &Stmt) {
        self.states.clear();
        self.cur = self.new_state();
        self.hi_slots = 0;
        self.decl_state.clear();
        self.ref_states.clear();
        self.used_params.clear();
        self.seq(&body_stmts(body), None);
        self.emit("this.mState = -1; return false;");
    }

    /// Infer a field type for local `name` (declared type, else from its init).
    fn type_of_init(&self, e: &Expr) -> Option<String> {
        match e {
            Expr::Int(s) => {
                let t = s.text(self.src);
                Some(if t.ends_with('L') || t.ends_with('l') { "int64" } else { "int" }.to_string())
            }
            Expr::Float(s) => Some(if s.text(self.src).ends_with(['f', 'F']) { "float" } else { "double" }.into()),
            Expr::Bool(_) => Some("bool".into()),
            Expr::Char(_) => Some("char8".into()),
            Expr::Str(_) => Some("StringView".into()),
            Expr::Paren { inner, .. } => self.type_of_init(inner),
            Expr::Cast { ty, .. } => Some(ty.span().text(self.src).to_string()),
            Expr::Ident(s) => self.type_of_name(s.text(self.src)),
            Expr::Binary { op, lhs, rhs, .. } => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::And | BinOp::Or => {
                    Some("bool".into())
                }
                _ => self.type_of_init(lhs).or_else(|| self.type_of_init(rhs)),
            },
            _ => None,
        }
    }

    fn type_of_name(&self, n: &str) -> Option<String> {
        if let Some((_, t)) = self.params.iter().find(|(p, _)| p == n) {
            return Some(t.clone());
        }
        self.local_tys.get(n).cloned().flatten()
    }
}

/// Whether `ty` is a usable explicit field type (not `var`/`let`).
fn explicit_ty(ty: &Option<Type>, src: &str) -> Option<String> {
    match ty {
        Some(Type::Var(_)) | None => None,
        Some(t) => Some(t.span().text(src).to_string()),
    }
}

/// The generator's owner type, as the enumerator sees it.
pub(crate) struct GenOwner<'a> {
    /// The owner type as source text, with its generic args (`Outer.Box<T>`).
    pub name: String,
    pub is_class: bool,
    pub members: &'a [Member],
    /// Generic params of the enumerator: the owner's, then the method's.
    pub generic: Vec<String>,
    /// Their `where` clauses as source text (` where T : IFoo …`).
    pub wheres: String,
}

/// Plan the lazy lowering of one `[Coroutine]` generator method. `struct_name`
/// is the enumerator's (bare) name, `elem` the `E` of the `List<E>` return
/// type. A generic generator / generic owner gets a generic enumerator
/// `struct_name<T…>`; an instance generator of a class captures `this` as
/// `mThis`.
pub(crate) fn lower_coroutine(
    src: &str,
    owner: &GenOwner<'_>,
    struct_name: &str,
    elem: &str,
    params: &[Param],
    is_static: bool,
    body: &MethodBody,
) -> Result<Lowered, String> {
    let MethodBody::Block(block) = body else {
        return Err("not a block body".into());
    };
    if !is_static && !owner.is_class {
        return Err("an instance generator of a struct (the enumerator would capture a copy of `this`)".into());
    }
    let owner_members = owner.members;
    if let Shape::Unsupported(why) = classify_generator_shape(block) {
        return Err(why);
    }
    let mut ps = Vec::new();
    for p in params {
        if p.modifier.is_some_and(|(m, _)| m != ParamModifier::Mut) {
            return Err("a `ref`/`out`/`params` parameter".into());
        }
        let Some(n) = p.name else {
            return Err("an unnamed parameter".into());
        };
        ps.push((n.text(src).to_string(), p.ty.span().text(src).to_string()));
    }
    let mut owner_statics = HashSet::default();
    let mut owner_instance = HashSet::default();
    for m in owner_members {
        let (name, mods) = match m {
            Member::Method { name, modifiers, .. } => (name, modifiers),
            Member::Field { name, modifiers, .. } => (name, modifiers),
            Member::Property { name, modifiers, .. } => (name, modifiers),
            _ => continue,
        };
        if mods.iter().any(|(m, _)| *m == Modifier::Static || *m == Modifier::Const) {
            owner_statics.insert(name.text(src).to_string());
        } else {
            owner_instance.insert(name.text(src).to_string());
        }
    }
    // Every local the body declares (names must be unique, v1) + range vars.
    let mut local_tys: HashMap<String, Option<String>> = HashMap::default();
    let mut induction = Vec::new();
    let mut dup = None;
    walk_stmts(block, &mut |s| match s {
        Stmt::Local { name, ty, .. } => {
            let n = name.text(src).to_string();
            if local_tys.insert(n.clone(), explicit_ty(ty, src)).is_some() {
                dup = Some(n);
            }
        }
        Stmt::ForEach { name, iter: Expr::Binary { op: BinOp::Range | BinOp::ClosedRange, .. }, body, .. }
            if contains_yield_return(body) =>
        {
            induction.push(name.text(src).to_string());
        }
        _ => {}
    });
    if let Some(n) = dup {
        return Err(format!("the local name `{n}` is declared twice"));
    }
    for n in local_tys.keys().chain(induction.iter()) {
        if n.starts_with('(') {
            return Err("a destructuring local".into());
        }
        if ps.iter().any(|(p, _)| p == n) || induction.iter().filter(|i| *i == n).count() > 1 {
            return Err(format!("`{n}` shadows another name"));
        }
    }
    let mut sy = Synth {
        src,
        owner: owner.name.clone(),
        owner_statics,
        owner_instance,
        instance: !is_static,
        params: ps,
        local_tys,
        induction: induction.clone(),
        spilled: induction.iter().cloned().collect(),
        decl_state: HashMap::default(),
        ref_states: HashMap::default(),
        used_params: Vec::new(),
        states: Vec::new(),
        cur: 0,
        hi_slots: 0,
        error: None,
    };
    // Pass 1: segment the body and record, per local, the state that declares
    // it and every state that references it.
    sy.run(block);
    if let Some(e) = sy.error.take() {
        return Err(e);
    }
    let mut locals: Vec<String> = Vec::new();
    let mut names: Vec<&String> = sy.decl_state.keys().collect();
    names.sort_by_key(|n| (sy.decl_state[*n], (*n).clone()));
    for n in names {
        let d = sy.decl_state[n];
        if sy.ref_states.get(n).is_some_and(|r| r.iter().any(|s| *s != d)) {
            locals.push(n.clone());
        }
    }
    // Infer the type of every local in declaration order (a `var` local may
    // be typed by an earlier one).
    let mut order: Vec<(usize, String)> = sy.decl_state.iter().map(|(n, s)| (*s, n.clone())).collect();
    order.sort();
    let mut init_of: HashMap<String, Expr> = HashMap::default();
    walk_stmts(block, &mut |s| {
        if let Stmt::Local { name, init: Some(e), .. } = s {
            init_of.insert(name.text(src).to_string(), e.clone());
        }
    });
    for (_, n) in &order {
        if sy.local_tys.get(n).is_some_and(|t| t.is_none()) {
            let t = init_of.get(n).and_then(|e| sy.type_of_init(e));
            sy.local_tys.insert(n.clone(), t);
        }
    }
    // Range induction variables: typed from a bound.
    let mut ind_tys = Vec::new();
    walk_stmts(block, &mut |s| {
        if let Stmt::ForEach { name, iter: Expr::Binary { op: BinOp::Range | BinOp::ClosedRange, lhs, rhs, .. }, body, .. } = s
            && contains_yield_return(body)
        {
            let t = sy.type_of_init(lhs).filter(|t| t != "int").or_else(|| sy.type_of_init(rhs)).unwrap_or_else(|| "int".into());
            ind_tys.push((name.text(src).to_string(), t));
        }
    });
    sy.spilled.extend(locals.iter().cloned());
    // Pass 2: emit with the spill set.
    sy.run(block);
    if let Some(e) = sy.error.take() {
        return Err(e);
    }
    let mut fields = String::new();
    fields.push_str(&format!("\tpublic int32 mState;\n\tpublic {elem} mCurrent;\n"));
    if !is_static {
        fields.push_str(&format!("\tpublic {} mThis;\n", owner.name));
    }
    for p in &sy.used_params {
        let t = &sy.params.iter().find(|(n, _)| n == p).unwrap().1;
        fields.push_str(&format!("\tpublic {t} mA_{p};\n"));
    }
    for (n, t) in &ind_tys {
        fields.push_str(&format!("\tpublic {t} mL_{n};\n"));
    }
    for (i, (_, t)) in ind_tys.iter().enumerate() {
        fields.push_str(&format!("\tpublic {t} mR_hi{i};\n"));
    }
    for n in &locals {
        let Some(t) = sy.local_tys.get(n).cloned().flatten() else {
            return Err(format!("cannot infer the type of the cross-yield local `{n}` (declare it with a type)"));
        };
        fields.push_str(&format!("\tpublic {t} mL_{n};\n"));
    }
    let mut mn = String::from("\tpublic bool MoveNext() {\n\t\twhile (true) {\n");
    for (i, st) in sy.states.iter().enumerate() {
        mn.push_str(&format!("\t\t\tif (this.mState == {i}) {{ {st}}}\n"));
    }
    mn.push_str("\t\t\treturn false;\n\t\t}\n\t}\n");
    let owner_name = &owner.name;
    let sty = if owner.generic.is_empty() {
        struct_name.to_string()
    } else {
        format!("{struct_name}<{}>", owner.generic.join(", "))
    };
    let wheres = &owner.wheres;
    let decl = format!(
        "\n// Synthesized by the lazy [Coroutine] transform for `{owner_name}`.\nstruct {sty}{wheres} {{\n{fields}{mn}\
         \tpublic {elem} Current {{ get {{ return this.mCurrent; }} }}\n\
         \tpublic void Dispose() {{ }}\n\
         \tpublic {sty} GetEnumerator() {{ return this; }}\n}}\n"
    );
    let mut b = format!("{{ {sty} __g = .(); __g.mState = 0; ");
    if !is_static {
        b.push_str("__g.mThis = this; ");
    }
    for p in &sy.used_params {
        b.push_str(&format!("__g.mA_{p} = {p}; "));
    }
    b.push_str("return __g; }");
    let mut partition = Partition { captured: sy.used_params.clone(), induction: Vec::new(), locals };
    for (i, (n, _)) in ind_tys.iter().enumerate() {
        partition.induction.push(format!("cur:{n}"));
        partition.induction.push(format!("hi{i}"));
    }
    Ok(Lowered { body: b, ret_ty: sty, decl, partition })
}

#[cfg(test)]
mod tests {
    use super::*;
    use newbf_lexer::FileId;
    use newbf_parser::{Item, parse_file};

    fn plan(src: &str) -> (Shape, Result<Lowered, String>) {
        let (unit, _) = parse_file(src, FileId(0));
        let Item::Type(td) = &unit.items[0] else { panic!("no type") };
        let Member::Method { params, body, modifiers, .. } = &td.members[0] else { panic!("no method") };
        let MethodBody::Block(b) = body else { panic!() };
        let shape = classify_generator_shape(b);
        let st = modifiers.iter().any(|(m, _)| *m == Modifier::Static);
        let owner = GenOwner { name: "P".into(), is_class: true, members: &td.members, generic: Vec::new(), wheres: String::new() };
        (shape, lower_coroutine(src, &owner, "__Gen", "int32", params, st, body))
    }

    #[test]
    fn straight_line_has_empty_partition() {
        let (s, l) = plan("class P { static List<int32> G() { yield return 1; yield return 2; yield return 3; } }");
        assert_eq!(s, Shape::StraightLine);
        assert_eq!(l.unwrap().partition, Partition::default());
    }

    #[test]
    fn range_loop_partition_does_not_double_count_the_arg() {
        let (s, l) = plan("class P { static List<int32> G(int32 n) { for (var i in 1...n) yield return i; } }");
        assert_eq!(s, Shape::SingleLoop(LoopForm::Range));
        let p = l.unwrap().partition;
        assert_eq!(p.captured, vec!["n"]);
        assert_eq!(p.induction, vec!["cur:i", "hi0"]);
        assert!(p.locals.is_empty());
    }

    #[test]
    fn pre_loop_local_is_cross_yield() {
        let (s, l) =
            plan("class P { static List<int32> G() { var i = 0; while (true) { i = i + 1; yield return i; } } }");
        assert_eq!(s, Shape::SingleLoop(LoopForm::While));
        let l = l.unwrap();
        assert_eq!(l.partition.locals, vec!["i"]);
        assert!(l.decl.contains("public int mL_i;"), "{}", l.decl);
    }

    #[test]
    fn same_segment_local_is_not_spilled() {
        let (_, l) = plan(
            "class P { static List<int32> G(int32 n) { for (int32 k = 0; k < n; k++) { int32 t = k * 2; yield return t; } } }",
        );
        let p = l.unwrap().partition;
        assert_eq!(p.locals, vec!["k"]);
        assert_eq!(p.captured, vec!["n"]);
    }

    #[test]
    fn nested_yield_loops_spill_both_counters() {
        let (s, l) = plan(
            "class P { static List<int32> G() { for (int32 a = 0; a < 2; a++) { for (int32 b = 0; b < 2; b++) { yield return b; } } } }",
        );
        assert_eq!(s, Shape::Structured);
        assert_eq!(l.unwrap().partition.locals, vec!["a", "b"]);
    }

    #[test]
    fn yield_under_if_is_structured() {
        let (s, l) = plan(
            "class P { static List<int32> G() { int32 i = 0; while (true) { i++; if (i % 2 == 0) yield return i; } } }",
        );
        assert_eq!(s, Shape::Structured);
        assert_eq!(l.unwrap().partition.locals, vec!["i"]);
    }

    #[test]
    fn yield_in_do_while_is_unsupported() {
        let (s, l) = plan("class P { static List<int32> G() { int32 i = 0; do { yield return i; } while (i < 3); } }");
        assert!(matches!(s, Shape::Unsupported(_)));
        assert!(l.is_err());
    }

    #[test]
    fn synthesized_struct_reparses_as_a_top_level_type() {
        let (_, l) = plan("class P { static List<int32> G(int32 n) { for (var i in 1...n) yield return i; } }");
        let d = l.unwrap().decl;
        let (unit, diags) = parse_file(&d, FileId(1));
        assert!(diags.is_empty(), "{diags:?}\n{d}");
        assert!(matches!(&unit.items[0], Item::Type(td) if td.name.text(&d) == "__Gen"));
    }
}
