//! N37: `defer`: what is computed when the statement runs, and whose end the
//! deferred statement waits for.
//!
//! `defer F(a, b)` computes the receiver and the arguments at once and keeps
//! them; the call runs at the end of the scope. `defer delete p` keeps the
//! pointer. `defer { … }` reads its variables when it runs.
//!
//! `defer` (and `defer::` written straight in a method's body) runs at the end
//! of its block, so the lowering repeats it at each exit. A `defer::` in an
//! inner block, and a `defer:mixin` in an inner block of a mixin, may have run
//! never, once or many times, so each run adds a node to a list: the node
//! before, which `defer` it is, and the values it kept. Each exit of the scope
//! jumps to one block, the drain, which takes the nodes newest first and
//! comes back.
//!
//! N38: once a method has such a list, what its `scope::` and, after the first
//! node, its own block's `defer` and `scope` leave behind are nodes as well:
//! the list is then the one order.

use super::*;

/// A statement waiting for the end of its block: the statement, its source,
/// and its place among the block's `scope` allocations (frame, how many there
/// were) and the block's other `defer`s.
#[derive(Clone)]
pub(super) struct Deferred {
    pub st: Stmt,
    pub src: std::rc::Rc<str>,
    pub frame: usize,
    pub allocs: usize,
    pub nth: usize,
}

/// The list of one method's or mixin's scope.
pub(super) struct DeferList {
    /// The `scope_allocs` frame whose end it waits for, and how many name
    /// scopes there are in it.
    frame: usize,
    scopes: usize,
    head: Value,
    state: Value,
    drain: BlockId,
    back: Vec<BlockId>,
    sites: Vec<DeferSite>,
    /// Where the first registration stands among the frame's `scope`
    /// allocations and `defer`s: what came before waits for the list.
    at: (usize, usize),
    /// The block's own `scope` allocations among the nodes.
    cells: Vec<ScopeAlloc>,
}

pub(super) enum DeferSite {
    Run { st: Box<Stmt>, file: String, src: std::rc::Rc<str>, scopes: Vec<HashMap<String, Binding>>, kept: Vec<(Value, IrType)>, told: Box<Told> },
    /// An object of this class, or a closure's env, that the node keeps.
    Free(Option<StructId>),
    /// One of the block's own.
    Alloc(ScopeAlloc),
}

enum Target {
    Block,
    Braces,
    Method,
    Frame(usize),
}

/// The source with the names of kept values after it.
struct Kept {
    src: String,
    locals: Vec<String>,
}

impl Lowerer<'_> {
    /// A body that has a `defer::` needs its list from the start: a `return`
    /// in a loop may come before the `defer::` that has already run.
    pub(super) fn prepare_defers(&mut self, body: &Stmt, src: &str) {
        let text = body.span().text(src);
        if ["defer:", "defer :", "!::"].iter().any(|w| text.contains(w)) {
            self.defer_list(1, self.scopes.len() + 1);
        }
    }

    pub(super) fn defer_list(&mut self, frame: usize, scopes: usize) -> usize {
        if let Some(i) = self.defer_lists.iter().position(|l| l.frame == frame) {
            return i;
        }
        let head = self.fb.entry_null_slot();
        let state = self.fb.alloca(IrType::I64);
        let drain = self.fb.create_block("defer.drain");
        self.defer_lists.push(DeferList { frame, scopes, head, state, drain, back: Vec::new(), sites: Vec::new(), at: (0, 0), cells: Vec::new() });
        self.defer_lists.len() - 1
    }

    pub(super) fn lower_defer(&mut self, whole: Span, body: &Stmt, src: &str) {
        let q = whole.text(src).trim_start().strip_prefix("defer").unwrap_or("").trim_start();
        let target = match q.strip_prefix(':') {
            None => Target::Block,
            Some(r) if r.starts_with(':') => Target::Method,
            Some(r) => {
                let r = r.trim_start();
                let word = r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
                // N42: `defer:scope`: the braces around it.
                if word == "scope" {
                    return self.lower_defer_to(Target::Braces, whole, body, src);
                }
                match self.frame_named(word) {
                    Some(f) => Target::Frame(f),
                    None => {
                        let what = if word == "mixin" { "the scope that a mixin is called in, and this is no mixin".into() } else { format!("the end of what is labeled `{word}`, and nothing around it is") };
                        self.diag_at(whole, src, &format!("`defer:{word}` waits for {what}"));
                        return;
                    }
                }
            }
        };
        self.lower_defer_to(target, whole, body, src);
    }

    fn lower_defer_to(&mut self, target: Target, whole: Span, body: &Stmt, src: &str) {
        let here = self.scope_allocs.len().saturating_sub(1);
        let (frame, scopes) = match target {
            Target::Block => (here, 0),
            Target::Braces => (here - usize::from(self.no_braces == Some(here)), 0),
            Target::Method => (1.min(here), 0),
            Target::Frame(f) => (f, 0),
        };
        let wide = frame < here || self.defer_lists.iter().any(|l| l.frame == here && !l.sites.is_empty());
        let mut kept = Kept { src: String::new(), locals: Vec::new() };
        let st = self.keep_operands(body, wide, &mut kept, src);
        let text: std::rc::Rc<str> = if kept.locals.is_empty() { src.into() } else { std::mem::take(&mut kept.src).into() };
        if !wide {
            let allocs = self.scope_allocs.last().map_or(0, |f| f.1.len());
            if let Some(d) = self.defers.last_mut() {
                d.push(Deferred { st, src: text, frame: here, allocs, nth: d.len() });
            }
            return;
        }
        if self.defer_drain {
            self.diag_at(whole, src, "a `defer::` inside a deferred statement is not supported yet");
            return;
        }
        let known = self.defer_lists.iter().any(|l| l.frame == frame);
        if !known && !self.loops.is_empty() && self.left_early {
            self.diag_at(whole, src, "this `defer` is in a loop of a mixin that a `return` can leave first: NewBF cannot order them yet");
            return;
        }
        let li = self.defer_list(frame, scopes);
        if frame != here {
            self.adopt_frame(frame);
        }
        let kept: Vec<(Value, IrType)> = kept.locals.iter().filter_map(|n| self.lookup(n)).collect();
        // A block reads the variables of the scope it waits for; a call reads
        // what it kept. What is bound to an address computed here is not
        // there at the end.
        let depth = if matches!(target, Target::Frame(_)) { 0 } else { self.defer_lists[li].scopes };
        let is_block = matches!(body, Stmt::Block { .. });
        let mut names: Vec<HashMap<String, Binding>> = self.scopes.clone();
        if is_block && depth > 0 {
            names.truncate(depth);
        }
        for s in &mut names {
            s.retain(|_, b| !matches!(b.0, Value::Inst(_)) || self.fb.alloca_elem(&b.0).is_some());
        }
        let vals = kept.iter().map(|(slot, t)| (self.fb.load(slot.clone(), *t), *t)).collect();
        let file = if self.file_name.is_empty() { file_of_src(src) } else { self.file_name.clone() };
        let told = Box::new(self.locals_told());
        self.add_node(li, vals, DeferSite::Run { st: Box::new(st), file, src: text, scopes: names, kept, told });
    }

    /// What `scope::` in an inner block made joins the method's list, when it
    /// has one.
    pub(super) fn scope_node(&mut self, obj: &Value, id: Option<StructId>) -> bool {
        let Some(li) = self.defer_lists.iter().position(|l| l.frame == 1) else { return false };
        self.add_node(li, vec![(obj.clone(), IrType::Ptr)], DeferSite::Free(id));
        true
    }

    /// After a statement of the block that has the list: its `scope`
    /// allocations join the list too.
    pub(super) fn adopt_allocs(&mut self) {
        self.adopt_frame(self.scope_allocs.len() - 1);
    }

    pub(super) fn adopt_frame(&mut self, here: usize) {
        let Some(li) = self.defer_lists.iter().position(|l| l.frame == here && !l.sites.is_empty()) else { return };
        let from = self.defer_lists[li].at.0;
        let frame = &mut self.scope_allocs[here].1;
        if frame.len() <= from || self.terminated {
            return;
        }
        for a in frame.split_off(from) {
            let a = match a {
                ScopeAlloc::Direct { val, id, bind_slot } => {
                    let slot = self.fb.entry_null_slot();
                    self.fb.store(slot.clone(), val);
                    ScopeAlloc::Slot { slot, id, bind_slot }
                }
                a => a,
            };
            self.defer_lists[li].cells.push(a.clone());
            self.add_node(li, Vec::new(), DeferSite::Alloc(a));
        }
    }

    /// The cell of the local `bind_slot`'s object among the nodes.
    pub(super) fn node_cell(&self, bind_slot: &Value) -> Option<Value> {
        self.defer_lists.iter().flat_map(|l| &l.cells).find_map(|a| match a {
            ScopeAlloc::Slot { slot, bind_slot: Some(b), .. } | ScopeAlloc::RawSlot { slot, bind_slot: Some(b) }
                if b == bind_slot =>
            {
                Some(slot.clone())
            }
            _ => None,
        })
    }

    /// Add a node to the list: the one before, the site, the values.
    pub(super) fn add_node(&mut self, li: usize, vals: Vec<(Value, IrType)>, site: DeferSite) {
        let mut size = Value::int(16, IrType::I64);
        let mut at = Vec::new();
        for (_, t) in &vals {
            at.push(size.clone());
            let n = self.size_of_ty(*t);
            let n = self.fb.bin(IrBin::Add, n, Value::int(7, IrType::I64), IrType::I64);
            let n = self.fb.bin(IrBin::And, n, Value::int(-8, IrType::I64), IrType::I64);
            size = self.fb.bin(IrBin::Add, size, n, IrType::I64);
        }
        let saved = self.custom_alloc.take();
        let node = self.heap_alloc(size, AllocKind::Raw, IrType::Ptr, None);
        self.custom_alloc = saved;
        let head = self.defer_lists[li].head.clone();
        let before = self.fb.load(head.clone(), IrType::Ptr);
        self.fb.store(node.clone(), before);
        let nth = self.defer_lists[li].sites.len();
        let a = self.fb.elem_addr(node.clone(), IrType::I64, Value::int(1, IrType::I64));
        self.fb.store(a, Value::int(nth as i128, IrType::I64));
        for ((v, _), off) in vals.into_iter().zip(at) {
            let a = self.fb.elem_addr(node.clone(), IrType::U8, off);
            self.fb.store(a, v);
        }
        self.fb.store(head, node);
        let frame = self.defer_lists[li].frame;
        let at = (self.scope_allocs[frame].1.len(), self.defers.get(frame).map_or(0, |d| d.len()));
        let l = &mut self.defer_lists[li];
        if l.sites.is_empty() {
            l.at = at;
        }
        l.sites.push(site);
    }

    /// The deferred statement with its receiver, its arguments and the pointer
    /// it deletes computed now, each in a local of its own.
    fn keep_operands(&mut self, body: &Stmt, wide: bool, kept: &mut Kept, src: &str) -> Stmt {
        let Stmt::Expr { expr, span } = body else { return body.clone() };
        let expr = match expr {
            Expr::Call { span, callee, args } => {
                let callee = match &**callee {
                    Expr::Member { span, base, name, conditional } => Expr::Member {
                        span: *span,
                        base: Box::new(self.keep_receiver(base, wide, kept, src)),
                        name: *name,
                        conditional: *conditional,
                    },
                    Expr::Generic { span, base, args } if matches!(&**base, Expr::Member { .. }) => {
                        let Expr::Member { span: ms, base, name, conditional } = &**base else { unreachable!() };
                        let base = Box::new(self.keep_receiver(base, wide, kept, src));
                        let m = Expr::Member { span: *ms, base, name: *name, conditional: *conditional };
                        Expr::Generic { span: *span, base: Box::new(m), args: args.clone() }
                    }
                    Expr::Ident(n) if self.lookup(n.text(src)).is_some() && self.fn_sigs.contains_key(n.text(src)) => {
                        self.keep(callee, kept, src)
                    }
                    c => c.clone(),
                };
                let args = args.iter().map(|a| self.keep_arg(a, kept, src)).collect();
                Expr::Call { span: *span, callee: Box::new(callee), args }
            }
            Expr::Prefix { span, kw: PrefixKw::Delete, qualifier, operand } => Expr::Prefix {
                span: *span,
                kw: PrefixKw::Delete,
                qualifier: *qualifier,
                operand: Box::new(self.keep_arg(operand, kept, src)),
            },
            e => e.clone(),
        };
        Stmt::Expr { expr, span: *span }
    }

    fn ty_of(&self, e: &Expr, src: &str) -> Option<IrType> {
        let lookup = |n: &str| self.infer_name_ty(n);
        infer_arg_ty(e, src, self.structs, self.env, &lookup)
    }

    fn keep_receiver(&mut self, e: &Expr, wide: bool, kept: &mut Kept, src: &str) -> Expr {
        let e = strip_parens(e);
        if matches!(e, Expr::This(_) | Expr::Base(_)) {
            return e.clone();
        }
        // A type's name.
        if let Expr::Ident(n) = e
            && self.lookup(n.text(src)).is_none()
            && self.bare_member(n.text(src)).is_none()
        {
            return e.clone();
        }
        // (`f.Invoke()` of a function or a delegate: its value.)
        if matches!(e, Expr::Ident(n) if self.fn_sigs.contains_key(n.text(src))) {
            return self.keep(e, kept, src);
        }
        match self.ty_of(e, src) {
            Some(IrType::Ref(_) | IrType::Ptr) => self.keep(e, kept, src),
            Some(IrType::Struct(_)) => match e {
                // The struct itself, not a copy.
                Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. } if wide => {
                    let sp = e.span();
                    let addr = Expr::Unary { span: sp, op: UnOp::AddrOf, operand: Box::new(e.clone()) };
                    let p = self.keep(&addr, kept, src);
                    let d = Expr::Unary { span: sp, op: UnOp::Deref, operand: Box::new(p) };
                    Expr::Paren { span: sp, inner: Box::new(d) }
                }
                Expr::Member { span, base, name, conditional } => Expr::Member {
                    span: *span,
                    base: Box::new(self.keep_receiver(base, wide, kept, src)),
                    name: *name,
                    conditional: *conditional,
                },
                Expr::Ident(_) | Expr::Index { .. } => e.clone(),
                _ => self.keep(e, kept, src),
            },
            Some(_) => self.keep(e, kept, src),
            None if matches!(e, Expr::Call { .. }) => self.keep(e, kept, src),
            None => e.clone(),
        }
    }

    fn keep_arg(&mut self, e: &Expr, kept: &mut Kept, src: &str) -> Expr {
        match e {
            Expr::Paren { span, inner } => Expr::Paren { span: *span, inner: Box::new(self.keep_arg(inner, kept, src)) },
            Expr::Named { span, name, value } => {
                Expr::Named { span: *span, name: *name, value: Box::new(self.keep_arg(value, kept, src)) }
            }
            Expr::Ident(n) => {
                let n = n.text(src);
                let known = self.lookup(n).is_some() || self.bare_member(n).is_some();
                if known { self.keep(e, kept, src) } else { e.clone() }
            }
            Expr::Cast { ty: AstType::Var(_), span, operand } => {
                let operand = Box::new(self.keep_arg(operand, kept, src));
                Expr::Cast { ty: AstType::Var(*span), span: *span, operand }
            }
            Expr::Call { callee, .. } if matches!(&**callee, Expr::DotIdent { .. }) => e.clone(),
            Expr::Call { .. } | Expr::Index { .. } | Expr::PostInc { .. } | Expr::PostDec { .. } | Expr::This(_) => {
                self.keep(e, kept, src)
            }
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope | PrefixKw::Box, .. } | Expr::Interp { .. } => {
                if self.ty_of(e, src).is_some() { self.keep(e, kept, src) } else { e.clone() }
            }
            Expr::Cast { .. } | Expr::Member { .. } | Expr::Ternary { .. } | Expr::Binary { .. } => match self.ty_of(e, src) {
                Some(_) => self.keep(e, kept, src),
                None => e.clone(),
            },
            Expr::Unary { op, .. } if !matches!(op, UnOp::FromEnd) => match self.ty_of(e, src) {
                Some(_) => self.keep(e, kept, src),
                None => e.clone(),
            },
            _ => e.clone(),
        }
    }

    /// `var $deferN = e;`, and the name to read it by.
    fn keep(&mut self, e: &Expr, kept: &mut Kept, src: &str) -> Expr {
        if kept.locals.is_empty() {
            kept.src = format!("{src}\n");
        }
        let name = format!("$defer{}", self.next_defer);
        self.next_defer += 1;
        let lo = kept.src.len() as u32;
        kept.src.push_str(&name);
        let sp = Span::new(e.span().file, lo, lo + name.len() as u32);
        kept.src.push('\n');
        let st = Stmt::Local { span: e.span(), is_let: false, ty: None, name: sp, init: Some(e.clone()) };
        let text = std::mem::take(&mut kept.src);
        let named = self.enter_src(src);
        self.stmt(&st, &text);
        // (What the check pass says is a function's or a delegate's type.)
        if let Expr::Cast { ty, .. } = strip_parens(e)
            && let Some(sig) = local_fn_sig_ty(ty, src, self.structs, self.env)
        {
            self.fn_sigs.insert(name.clone(), sig);
        }
        self.leave_src(named);
        kept.src = text;
        kept.locals.push(name);
        Expr::Ident(sp)
    }

    /// A message about a copy of `src` names `src`'s file.
    fn enter_src(&mut self, src: &str) -> Option<String> {
        self.file_name.is_empty().then(|| std::mem::replace(&mut self.file_name, file_of_src(src)))
    }

    fn leave_src(&mut self, was: Option<String>) {
        if let Some(w) = was {
            self.file_name = w;
        }
    }

    /// Run a statement that waited.
    pub(super) fn run_deferred(&mut self, d: &Deferred, src: &str) {
        let named = self.enter_src(src);
        let was = std::mem::replace(&mut self.deferring, true);
        // (What was kept has a name that no file has.)
        let at = self.default_at;
        if at.is_none() && d.src.contains("\n$defer") {
            self.default_at = Some(d.st.span());
        }
        // (A `break` in it is none of the loop around it.)
        let loops = std::mem::take(&mut self.loops);
        self.stmt(&d.st, &d.src);
        self.loops = loops;
        self.default_at = at;
        self.deferring = was;
        self.leave_src(named);
    }

    /// The lists an exit that leaves the frames from `from` on has to drain,
    /// with their place: (list, frame, allocations, defers).
    pub(super) fn lists_from(&self, from: usize) -> Vec<(usize, usize, usize, usize)> {
        let lists = self.defer_lists.iter().enumerate();
        lists.filter(|(_, l)| l.frame >= from).map(|(i, l)| (i, l.frame, l.at.0, l.at.1)).collect()
    }

    /// Go to the list's drain and come back.
    pub(super) fn drain_defers(&mut self, list: usize) {
        let cont = self.fb.create_block("defer.back");
        let l = &mut self.defer_lists[list];
        let n = l.back.len();
        l.back.push(cont);
        let (state, drain) = (l.state.clone(), l.drain);
        self.fb.store(state, Value::int(n as i128, IrType::I64));
        self.fb.br(drain);
        self.fb.switch_to(cont);
    }

    /// Emit the drain of `frame`'s list: the scope is over.
    pub(super) fn end_defers(&mut self, frame: usize) {
        let Some(i) = self.defer_lists.iter().position(|l| l.frame == frame) else { return };
        let l = self.defer_lists.remove(i);
        let (here, over) = (self.fb.current_block(), self.terminated);
        self.terminated = false;
        self.fb.switch_to(l.drain);
        let node = self.fb.load(l.head.clone(), IrType::Ptr);
        let more = self.fb.cmp(CmpPred::Ne, node.clone(), Value::Const(Const::Null));
        let (take, done) = (self.fb.create_block("defer.take"), self.fb.create_block("defer.done"));
        self.fb.cond_br(more, take, done);
        self.fb.switch_to(take);
        let before = self.fb.load(node.clone(), IrType::Ptr);
        self.fb.store(l.head.clone(), before);
        let a = self.fb.elem_addr(node.clone(), IrType::I64, Value::int(1, IrType::I64));
        let which = self.fb.load(a, IrType::I64);
        for (k, s) in l.sites.into_iter().enumerate() {
            let next = self.fb.create_block("defer.next");
            let run = self.fb.create_block("defer.run");
            let mine = self.fb.cmp(CmpPred::Eq, which.clone(), Value::int(k as i128, IrType::I64));
            self.fb.cond_br(mine, run, next);
            self.fb.switch_to(run);
            let (st, file, src, scopes, kept, told) = match s {
                DeferSite::Run { st, file, src, scopes, kept, told } => (st, file, src, scopes, kept, told),
                DeferSite::Free(id) => {
                    let a = self.fb.elem_addr(node.clone(), IrType::U8, Value::int(16, IrType::I64));
                    let obj = self.fb.load(a, IrType::Ptr);
                    self.fb.call("newbf_free", vec![node.clone()], IrType::Void);
                    match id {
                        Some(id) => self.emit_destroy(obj, id),
                        None => free_env(&mut self.fb, self.structs, obj),
                    }
                    self.fb.br(l.drain);
                    self.fb.switch_to(next);
                    continue;
                }
                DeferSite::Alloc(a) => {
                    self.fb.call("newbf_free", vec![node.clone()], IrType::Void);
                    self.free_scope_alloc(&a);
                    self.fb.br(l.drain);
                    self.fb.switch_to(next);
                    continue;
                }
            };
            let mut off = Value::int(16, IrType::I64);
            for (slot, t) in &kept {
                let a = self.fb.elem_addr(node.clone(), IrType::U8, off.clone());
                let v = self.fb.load(a, *t);
                self.fb.store(slot.clone(), v);
                let n = self.size_of_ty(*t);
                let n = self.fb.bin(IrBin::Add, n, Value::int(7, IrType::I64), IrType::I64);
                let n = self.fb.bin(IrBin::And, n, Value::int(-8, IrType::I64), IrType::I64);
                off = self.fb.bin(IrBin::Add, off, n, IrType::I64);
            }
            self.fb.call("newbf_free", vec![node.clone()], IrType::Void);
            let scopes = std::mem::replace(&mut self.scopes, scopes);
            let told = self.tell(*told);
            let loops = std::mem::take(&mut self.loops);
            self.scopes.push(HashMap::default());
            let lists = std::mem::take(&mut self.defer_lists);
            let defers = std::mem::replace(&mut self.defers, vec![Vec::new(), Vec::new(), Vec::new()]);
            let b = self.fb.current_block();
            let frames = std::mem::replace(&mut self.scope_allocs, vec![(b, Vec::new()), (b, Vec::new()), (b, Vec::new())]);
            let inner = std::mem::replace(&mut self.defer_drain, true);
            let file = std::mem::replace(&mut self.file_name, file);
            let (at, was) = (self.default_at, std::mem::replace(&mut self.deferring, true));
            if at.is_none() && src.contains("\n$defer") {
                self.default_at = Some(st.span());
            }
            self.stmt(&st, &src);
            (self.default_at, self.deferring) = (at, was);
            self.file_name = file;
            self.defer_drain = inner;
            if !self.terminated {
                let defs = self.defers.iter().flatten().cloned().collect();
                self.run_cleanups(defs, 0, &src);
            }
            self.scope_allocs = frames;
            self.defers = defers;
            self.defer_lists = lists;
            self.loops = loops;
            self.scopes = scopes;
            self.tell(told);
            if !self.terminated {
                self.fb.br(l.drain);
            }
            self.terminated = false;
            self.fb.switch_to(next);
        }
        self.fb.br(done);
        self.fb.switch_to(done);
        let state = self.fb.load(l.state, IrType::I64);
        let last = l.back.len().saturating_sub(1);
        for (k, b) in l.back.iter().enumerate() {
            if k == last {
                self.fb.br(*b);
                break;
            }
            let next = self.fb.create_block("defer.which");
            let mine = self.fb.cmp(CmpPred::Eq, state.clone(), Value::int(k as i128, IrType::I64));
            self.fb.cond_br(mine, *b, next);
            self.fb.switch_to(next);
        }
        if l.back.is_empty() {
            // No exit: nothing comes here.
            self.fb.br(l.drain);
        }
        self.fb.switch_to(here);
        self.terminated = over;
    }
}
