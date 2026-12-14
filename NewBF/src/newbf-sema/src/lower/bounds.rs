//! N38: index checks, as upstream's debug build has them.
//!
//! With [`set_bounds_checks`] on, `a[i]` in a program's own code (not in the
//! corlib) on a `T[]`, a fixed-size array, a `List`, a `Span`, a `String` or
//! a `StringView` first calls the corlib's `Runtime.CheckIndex`, which stops
//! the program with the index, the length, the file and the line. The check
//! is an ordinary call that LLVM inlines. A pointer is not checked: it has
//! no length.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

static CHECKS: AtomicBool = AtomicBool::new(false);

/// Whether the programs lowered from here on check their indices.
/// `NEWBF_CHECKS=1` and `=0` in the environment go before it. N49: to be said
/// before its files are read, too: `#if BF_RUNTIME_CHECKS` asks for it.
pub fn set_bounds_checks(on: bool) {
    let on = match std::env::var("NEWBF_CHECKS").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => on,
    };
    CHECKS.store(on, Ordering::Relaxed);
    newbf_parser::names::set_runtime_checks(on);
}

impl Lowerer<'_> {
    fn checks(&self, at: Span) -> bool {
        CHECKS.load(Ordering::Relaxed) && !(PRELUDE_FILE_BASE..GENERATOR_FILE_BASE).contains(&at.file.0)
    }

    fn place_text(&self, at: Span, src: &str) -> Value {
        let line = line_at(src, at.lo);
        let file = if self.file_name.is_empty() { file_of_src(src) } else { self.file_name.clone() };
        Value::Const(Const::Str(format!("{file}:{line}")))
    }

    fn check_call(&mut self, i: Value, n: Value, at: Span, src: &str) {
        if let (Value::Const(Const::Int(i, _)), Value::Const(Const::Int(n, _))) = (&i, &n)
            && *i >= 0
            && i < n
        {
            return;
        }
        let place = self.place_text(at, src);
        self.fb.call("Runtime.CheckIndex", vec![i, n, place], IrType::Void);
    }

    /// N41: the divisor of `a / r` and `a % r` in whole numbers: one machine
    /// stops at a zero and another gives a number.
    pub(super) fn check_div(&mut self, op: AstBin, r: &Value, rt: IrType, ct: IrType, at: Span, src: &str) {
        if !matches!(op, AstBin::Div | AstBin::Mod) || !ct.is_int() || !rt.is_int() {
            return;
        }
        match r {
            Value::Const(Const::Int(0, _)) => self.diag_at(at, src, "division by zero"),
            Value::Const(_) => {}
            _ if self.checks(at) => {
                let r = self.coerce(r.clone(), rt, IrType::I64);
                let place = self.place_text(at, src);
                self.fb.call("Runtime.CheckDivisor", vec![r, place], IrType::Void);
            }
            _ => {}
        }
    }

    /// The index `i` into the `T[]` whose first element is at `arr`.
    pub(super) fn check_array(&mut self, base: &Expr, arr: &Value, i: &Value, at: Span, src: &str) {
        if !self.checks(at) || !self.is_array_expr(base, src) {
            return;
        }
        let hdr = self.fb.elem_addr(arr.clone(), IrType::U8, Value::int(-8, IrType::I64));
        let n = self.fb.load(hdr, IrType::I64);
        self.check_call(i.clone(), n, at, src);
    }

    /// N40: one index of `a[i, j]`, whose dimension's length is at `len`.
    pub(super) fn check_dim(&mut self, len: &Value, i: &Value, at: Span, src: &str) {
        if self.checks(at) {
            let n = self.fb.load(len.clone(), IrType::I64);
            self.check_call(i.clone(), n, at, src);
        }
    }

    /// The last of `given` written elements, which stands at `at`, in a new
    /// array of `count`.
    pub(super) fn check_room(&mut self, given: usize, count: &Value, at: Span, src: &str) {
        if self.checks(at) {
            self.check_call(Value::int(given as i128 - 1, IrType::I64), count.clone(), at, src);
        }
    }

    /// The index `i` into a fixed-size array of `n`.
    pub(super) fn check_sized(&mut self, i: &Value, n: u64, at: Span, src: &str) {
        if let Value::Const(Const::Int(v, _)) = i
            && (*v < 0 || *v >= n as i128)
        {
            self.diag_at(at, src, &format!("index {v} is outside this array of {n}"));
        } else if self.checks(at) {
            self.check_call(i.clone(), Value::int(n as i128, IrType::I64), at, src);
        }
    }

    /// The index `arg` into the corlib's sequence at `body`.
    pub(super) fn check_seq(&mut self, owner: StructId, body: &Value, arg: &(Value, IrType), at: Span, src: &str) {
        if !self.checks(at) {
            return;
        }
        let Some((id, field)) = self.seq_len(owner) else { return };
        let len = |s: &mut Self| {
            let a = s.fb.field_addr(body.clone(), id, field);
            let t = s.structs.defs[id.0 as usize].fields[field as usize].ty;
            let n = s.fb.load(a, t);
            s.coerce(n, t, IrType::I64)
        };
        let (v, t) = arg;
        if t.is_int() {
            let n = len(self);
            let i = self.coerce(v.clone(), *t, IrType::I64);
            self.check_call(i, n, at, src);
        } else if let IrType::Struct(sid) = *t {
            let f = match self.structs.defs[sid.0 as usize].name.as_str() {
                "Index" => "Runtime.CheckIndexOf",
                "IndexRange" => "Runtime.CheckRange",
                _ => return,
            };
            let n = len(self);
            let place = self.place_text(at, src);
            self.fb.call(f, vec![v.clone(), n, place], IrType::Void);
        }
    }

    /// N39: `(Dog)animal`: the object must be a `Dog`, or null. Without the
    /// checks the cast is taken at its word, as in upstream's release build.
    pub(super) fn check_cast(&mut self, obj: &Value, from: IrType, to: IrType, at: Span, src: &str) {
        let (IrType::Ref(f), IrType::Ref(t)) = (from, to) else { return };
        if !self.checks(at)
            || f == t
            || matches!(obj, Value::Const(_))
            || self.is_subtype_of(f, t)
            || matches!(self.structs.kinds[t.0 as usize], StructKind::Value)
        {
            return;
        }
        let Some(is) = self.type_test(obj.clone(), t) else { return };
        let null = self.fb.cmp(CmpPred::Eq, obj.clone(), Value::Const(Const::Null));
        let ok = self.fb.bin(IrBin::Or, is, null, IrType::Bool);
        let good = self.fb.create_block("cast.ok");
        let bad = self.fb.create_block("cast.bad");
        self.fb.cond_br(ok, good, bad);
        self.fb.switch_to(bad);
        let place = self.place_text(at, src);
        let name = shown_name(self.structs, t.0 as usize);
        self.fb.call("Runtime.CastFail", vec![place, Value::str(name)], IrType::Void);
        self.fb.br(good);
        self.fb.switch_to(good);
    }

    /// The type and field that hold the length of a corlib sequence.
    fn seq_len(&self, owner: StructId) -> Option<(StructId, u32)> {
        let mut cur = Some(owner);
        while let Some(id) = cur {
            let name = &self.structs.defs[id.0 as usize].name;
            let field = match name.split('$').next().unwrap_or(name) {
                "List" => Some("mCount"),
                "Span" | "String" | "StringView" => Some("mLength"),
                _ => None,
            };
            if let Some(f) = field
                && let Some(i) = self.structs.defs[id.0 as usize].fields.iter().rposition(|d| d.name == f)
            {
                return Some((id, i as u32));
            }
            cur = self.structs.bases[id.0 as usize];
        }
        None
    }
}
