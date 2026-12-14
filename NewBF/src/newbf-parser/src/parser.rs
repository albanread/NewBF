//! The NewBF parser: a recursive-descent statement parser with a Pratt
//! (precedence-climbing) expression parser using Beef's exact operator
//! precedence. It never panics: malformed input produces `Error` nodes
//! plus diagnostics, and every loop is guaranteed to make progress.
//!
//! Scope (Sprint 03): expressions in full, and the statement core
//! (block/expr/if/while/do/for/return/break/continue/defer/`var`+`let`
//! locals). Deferred to Sprint 04 (they need the type grammar / patterns):
//! `switch`, typed locals (`int x = …`), and generic-argument
//! disambiguation in expressions (`Foo<T>(x)` — `<`/`>` parse as
//! comparisons for now).

use newbf_lexer::{FileId, Keyword, Span, Token, TokenKind, lex};

use crate::ast::*;

/// A parser diagnostic (an error or note at a source span).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

/// Parse a single expression from `src`.
pub fn parse_expr(src: &str, file: FileId) -> (Expr, Vec<Diagnostic>) {
    let mut p = Parser::new(src, file);
    let e = p.expr();
    if !p.at(TokenKind::Eof) {
        p.error("trailing tokens after expression");
    }
    (e, p.diagnostics)
}

/// N40: what begins the parentheses around an expression whose type the
/// checks tell lowering: `(/*:int[]*/l[0])`. Never a cast.
pub const NOTE: &str = "(/*:";

/// N40: the expression written at `at` in `src` (of a `new:(…)`).
pub fn parse_expr_at(src: &str, at: Span) -> Expr {
    parser_at(src, at).expr()
}

/// N40: the type written there.
pub fn parse_type_at(src: &str, at: Span) -> Type {
    parser_at(src, at).ty()
}

fn parser_at(src: &str, at: Span) -> Parser<'_> {
    let mut p = Parser::new("", at.file);
    p.src = src;
    p.toks = lex(at.text(src), at.file)
        .into_iter()
        .filter(|t| !t.kind.is_trivia())
        .map(|mut t| {
            t.span.lo += at.lo;
            t.span.hi += at.lo;
            t
        })
        .collect();
    p
}

/// Parse a statement-sequence fragment (a method body without braces)
/// until end of input. Used by `dump-parse` on snippet files; whole-file
/// parsing waits for declarations (Sprint 04).
pub fn parse_fragment(src: &str, file: FileId) -> (Vec<Stmt>, Vec<Diagnostic>) {
    let mut p = Parser::new(src, file);
    let mut stmts = Vec::new();
    while !p.at(TokenKind::Eof) {
        let before = p.pos;
        stmts.push(p.stmt());
        debug_assert!(p.pos > before, "stmt loop made no progress");
    }
    (stmts, p.diagnostics)
}

struct Parser<'a> {
    src: &'a str,
    toks: Vec<Token>,
    file: FileId,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
    /// History of `>>`→`>` mutations made by [`Parser::close_gt`], so
    /// speculative parses (generic-arg disambiguation) can roll them back.
    splits: Vec<(usize, Token)>,
    /// When set, a trailing `{ … }` after an expression is *not* treated as
    /// an object initializer (it belongs to an enclosing construct — e.g. a
    /// constructor chain `: base(args) { body }`, where the `{` opens the
    /// ctor body, not an initializer of `base(args)`). Reset inside `()`/`[]`
    /// so initializers in arguments still parse.
    suppress_init: bool,
    /// The post-preprocess trivia tokens (whitespace, comments, surviving
    /// preprocessor directive lines), in source order, that were filtered
    /// out of `toks`. Retained for the IDE source formatter (see
    /// [`parse_file_with_trivia`]); empty/ignored on the normal parse path.
    trivia: Vec<Token>,
    /// N6: the extra declarators of a multi-declarator field (`int a, b = 2;`),
    /// each a full `Member::Field` (same type/modifiers/attributes), drained
    /// by the member loop right after the first declarator.
    extra_members: Vec<Member>,
    /// N14: delegate types declared inside a type, hoisted to the end of
    /// their namespace (generic over the enclosing types' generic params, outermost
    /// first), so `Outer<int8>.Dlg` names the generic delegate `Dlg<int8>`.
    hoisted_items: Vec<Item>,
    /// N14: the generic params of each enclosing type being parsed.
    generic_stack: Vec<Vec<GenericParam>>,
    /// N40: and their names.
    owner_stack: Vec<Span>,
    /// N15: the params of a primary constructor `: this(int a)`, taken by
    /// `base_list` for `type_decl`.
    primary_params: Option<Vec<Param>>,
    /// N12: parsing a field initializer, whose `new T() ~ …` is the
    /// FIELD's destructor, not an allocation destructor.
    in_field_init: bool,
    /// N39: reading the type after `is` or `as`.
    /// N44: in `<const 8>`, where `>>` is no shift.
    in_const_arg: bool,
    after_is: bool,
    /// N12: a trailing `mut` was seen after the last method's signature.
    saw_trailing_mut: Option<Span>,
    /// Inside the list of one `case A, B(int b);`.
    in_cases: bool,
}

/// Snapshot of parser state used by speculative parses.
#[derive(Clone, Copy)]
struct Save {
    pos: usize,
    diag_len: usize,
    splits_len: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, file: FileId) -> Self {
        Self::new_inner(src, file, false)
    }

    /// Like [`Parser::new`], but retains the post-preprocess trivia stream
    /// (whitespace, comments, surviving directive lines) in `self.trivia`
    /// for the source formatter.
    fn new_with_trivia(src: &'a str, file: FileId) -> Self {
        Self::new_inner(src, file, true)
    }

    fn new_inner(src: &'a str, file: FileId, keep_trivia: bool) -> Self {
        let lexed = lex(src, file);
        let (pre, said) = crate::preprocess::preprocess(src, lexed, || crate::names::names_of(file), |_| {});
        let trivia: Vec<Token> = if keep_trivia {
            pre.iter().filter(|t| t.kind.is_trivia()).copied().collect()
        } else {
            Vec::new()
        };
        let toks: Vec<Token> = pre.into_iter().filter(|t| !t.kind.is_trivia()).collect();
        Self {
            src,
            toks,
            file,
            pos: 0,
            diagnostics: said.errors,
            splits: Vec::new(),
            suppress_init: false,
            extra_members: Vec::new(),
            hoisted_items: Vec::new(),
            generic_stack: Vec::new(),
            owner_stack: Vec::new(),
            primary_params: None,
            in_field_init: false,
            after_is: false,
            in_const_arg: false,
            saw_trailing_mut: None,
            in_cases: false,
            trivia,
        }
    }

    /// Compare the current token's text to a literal. Useful for the few
    /// places where contextual keywords (`get`, `set`) aren't lexer
    /// keywords proper.
    fn at_ident_text(&self, text: &str) -> bool {
        self.at(TokenKind::Ident) && self.cur().span.text(self.src) == text
    }

    fn eat_ident_text(&mut self, text: &str) -> bool {
        if self.at_ident_text(text) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn save(&self) -> Save {
        Save {
            pos: self.pos,
            diag_len: self.diagnostics.len(),
            splits_len: self.splits.len(),
        }
    }

    fn restore(&mut self, s: Save) {
        while self.splits.len() > s.splits_len {
            let (idx, original) = self.splits.pop().unwrap();
            self.toks[idx] = original;
        }
        self.pos = s.pos;
        self.diagnostics.truncate(s.diag_len);
    }

    // ── cursor ──────────────────────────────────────────────────────────

    fn cur(&self) -> Token {
        // `toks` always ends in Eof, and we never advance past it.
        self.toks[self.pos]
    }

    fn kind(&self) -> TokenKind {
        self.cur().kind
    }

    fn nth_kind(&self, n: usize) -> TokenKind {
        self.toks
            .get(self.pos + n)
            .map_or(TokenKind::Eof, |t| t.kind)
    }

    fn at(&self, k: TokenKind) -> bool {
        self.kind() == k
    }

    fn at_kw(&self, k: Keyword) -> bool {
        self.kind() == TokenKind::Keyword(k)
    }

    fn bump(&mut self) -> Token {
        let t = self.cur();
        if t.kind != TokenKind::Eof {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, k: TokenKind) -> bool {
        if self.at(k) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, k: Keyword) -> bool {
        if self.at_kw(k) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, k: TokenKind, what: &str) -> bool {
        if self.eat(k) {
            true
        } else {
            self.error(&format!("expected {what}"));
            false
        }
    }

    fn error(&mut self, message: &str) {
        self.diagnostics.push(Diagnostic {
            span: self.cur().span,
            message: message.to_owned(),
        });
    }

    /// Start offset of the current token (for building a node span).
    fn start(&self) -> u32 {
        self.cur().span.lo
    }

    /// Build a span from `lo` to the end of the most-recently consumed
    /// token.
    fn finish(&self, lo: u32) -> Span {
        let hi = if self.pos > 0 {
            self.toks[self.pos - 1].span.hi
        } else {
            lo
        };
        Span::new(self.file, lo, hi.max(lo))
    }

    // ── expressions ─────────────────────────────────────────────────────

    fn expr(&mut self) -> Expr {
        self.assignment()
    }

    /// Assignment is right-associative and lower than everything else.
    fn assignment(&mut self) -> Expr {
        let lo = self.start();
        let target = self.ternary();
        if let Some(op) = self.peek_assign_op() {
            self.bump();
            let value = self.assignment();
            return Expr::Assign {
                span: self.finish(lo),
                op,
                target: Box::new(target),
                value: Box::new(value),
            };
        }
        target
    }

    fn ternary(&mut self) -> Expr {
        let lo = self.start();
        let cond = self.binary(1);
        if self.at(TokenKind::Question) {
            self.bump();
            let then = self.assignment();
            self.expect(TokenKind::Colon, "`:` in conditional expression");
            let els = self.assignment();
            return Expr::Ternary {
                span: self.finish(lo),
                cond: Box::new(cond),
                then: Box::new(then),
                els: Box::new(els),
            };
        }
        cond
    }

    /// Precedence-climbing over binary operators. `min_bp` is the minimum
    /// binding power this call will accept.
    fn binary(&mut self, min_bp: u8) -> Expr {
        let lo = self.start();
        let mut lhs = self.unary();
        loop {
            // `not case` — Beef's negated case-test operator. `not` lexes as
            // an identifier; parse the pair as a `case` operator and wrap the
            // result in a logical `!` below. Same precedence as `case`.
            let not_case =
                self.at_ident_text("not") && self.nth_kind(1) == TokenKind::Keyword(Keyword::Case);
            let Some(op) = (if not_case {
                Some(BinOp::Case)
            } else {
                self.peek_binop()
            }) else {
                break;
            };
            let bp = op.precedence();
            if bp < min_bp || (op == BinOp::Shr && self.in_const_arg) {
                break;
            }
            if not_case {
                self.bump(); // not
                self.bump(); // case
            } else {
                self.bump();
            }
            // `is`/`as`/`case` take a type or pattern on the right; we
            // parse it as a unary expression (a type/pattern stand-in).
            let tuple_pat = if op == BinOp::Case && self.at(TokenKind::LParen) { self.try_tuple_pattern() } else { None };
            let rhs = if let Some(p) = tuple_pat {
                p
            } else if matches!(op, BinOp::Is | BinOp::As | BinOp::Case) {
                // N36: `obj is delegate int(int)`.
                let r = if op != BinOp::Case
                    && matches!(self.kind(), TokenKind::Keyword(Keyword::Delegate | Keyword::Function))
                {
                    let from = self.start();
                    let ty = self.ty();
                    Expr::TypeOf { span: self.finish(from), ty }
                } else if let Some(of) = if op == BinOp::Is { self.try_pointer_type() } else { None } {
                    of
                } else {
                    let was = std::mem::replace(&mut self.after_is, op != BinOp::Case);
                    let binds = matches!(self.kind(), TokenKind::Keyword(Keyword::Let | Keyword::Var));
                    let r = self.unary();
                    self.after_is = was;
                    // N39: `x case 0...5`
                    match self.kind() {
                        TokenKind::DotDotDot | TokenKind::DotDotLess if op == BinOp::Case => {
                            let op = if self.at(TokenKind::DotDotLess) { BinOp::Range } else { BinOp::ClosedRange };
                            let from = r.span().lo;
                            self.bump();
                            let to = self.unary();
                            Expr::Binary { span: self.finish(from), op, lhs: Box::new(r), rhs: Box::new(to) }
                        }
                        // N40: `o case let i as int` would test for `let i`
                        // and then cast the answer.
                        TokenKind::Keyword(Keyword::As)
                            if op == BinOp::Case && binds =>
                        {
                            self.pattern_as();
                            r
                        }
                        _ => r,
                    }
                };
                // Nullable type suffix on the `is`/`as` right-hand type:
                // `x as ClosedRange?` — consume the `?` when it terminates a
                // type (followed by `)`/`,`/`;`/`]`/`}`), not a ternary.
                if matches!(op, BinOp::Is | BinOp::As)
                    && self.at(TokenKind::Question)
                    && matches!(
                        self.nth_kind(1),
                        TokenKind::RParen
                            | TokenKind::Comma
                            | TokenKind::Semicolon
                            | TokenKind::RBracket
                            | TokenKind::RBrace
                            | TokenKind::Eof
                    )
                {
                    self.bump(); // ?
                }
                r
            } else if matches!(op, BinOp::Range | BinOp::ClosedRange)
                && !Self::can_start_unary(self.kind())
                && !self.at(TokenKind::Caret)
            {
                // Open-ended range: `1...`, `a..<` with no upper bound (e.g.
                // the index `iList[1...]`). Placeholder empty-span operand.
                let hi = self.toks[self.pos - 1].span.hi;
                Expr::Ident(Span::new(self.file, hi, hi))
            } else {
                self.binary(bp + 1) // left-associative
            };
            let span = self.finish(lo);
            lhs = Expr::Binary {
                span,
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
            // `x not case P` is `!(x case P)` — negate the case-test result.
            if not_case {
                lhs = Expr::Unary {
                    span,
                    op: UnOp::Not,
                    operand: Box::new(lhs),
                };
            }
        }
        lhs
    }

    /// N46: `o is int*`: a type that ends in a `*` before what no factor can
    /// begin with.
    fn try_pointer_type(&mut self) -> Option<Expr> {
        if !self.at(TokenKind::Ident) && !matches!(self.kind(), TokenKind::Keyword(_)) {
            return None;
        }
        let save = self.save();
        let lo = self.start();
        let ty = self.ty();
        let ends = matches!(
            self.kind(),
            TokenKind::RParen | TokenKind::Comma | TokenKind::Semicolon | TokenKind::RBracket | TokenKind::RBrace | TokenKind::AmpAmp | TokenKind::PipePipe | TokenKind::Question | TokenKind::Eof
        );
        if matches!(ty, Type::Pointer { .. }) && ends && self.diagnostics.len() == save.diag_len {
            return Some(Expr::TypeOf { span: self.finish(lo), ty });
        }
        self.restore(save);
        None
    }

    /// N28: a tuple case pattern with a declaration, `x case (int64 p, int64?
    /// q)`: an `Expr::Tuple` whose declared elements are `CondDecl`s (with an
    /// empty `Error` init) and whose other elements are values. `None`
    /// (nothing consumed) when no element declares a name.
    fn try_tuple_pattern(&mut self) -> Option<Expr> {
        // N44: without a comma it is none, and reading what is in the
        // parentheses twice, at each depth, takes for ever at sixteen.
        if !self.has_comma_inside() {
            return None;
        }
        let save = self.save();
        let lo = self.start();
        self.bump(); // (
        let mut elems = Vec::new();
        let mut any_decl = false;
        loop {
            let elo = self.start();
            let esave = self.save();
            let ty = self.ty();
            if self.diagnostics.len() == esave.diag_len
                && self.at(TokenKind::Ident)
                && matches!(self.nth_kind(1), TokenKind::Comma | TokenKind::RParen)
            {
                let name = self.bump().span;
                let at = Span::new(self.file, name.hi, name.hi);
                elems.push(Expr::CondDecl { span: self.finish(elo), ty: Some(ty), name, init: Box::new(Expr::Error(at)) });
                any_decl = true;
            } else {
                self.restore(esave);
                elems.push(self.expr());
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        // (N43: one is no tuple: `*((int*)p) = 5`.)
        if !any_decl || elems.len() < 2 || !self.eat(TokenKind::RParen) || self.diagnostics.len() != save.diag_len {
            self.restore(save);
            return None;
        }
        Some(Expr::Tuple { span: self.finish(lo), elems })
    }

    /// Whether a comma stands right in the parentheses that begin here.
    fn has_comma_inside(&self) -> bool {
        let mut depth = 0usize;
        for t in &self.toks[self.pos..] {
            match t.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace if depth <= 1 => return false,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => depth -= 1,
                TokenKind::Comma if depth == 1 => return true,
                _ => {}
            }
        }
        false
    }

    fn unary(&mut self) -> Expr {
        let lo = self.start();
        // Leading range / spread prefix: `..expr` (spread/append, e.g.
        // `f(.. new T())`), `..<n` / `...n` (from-start range, e.g.
        // `a[..<n]`). Consume the operator; the operand carries the bound.
        // A bare operator (`a[...]`) yields a placeholder.
        if matches!(
            self.kind(),
            TokenKind::DotDot | TokenKind::DotDotLess | TokenKind::DotDotDot
        ) {
            let kind = self.kind();
            let op_span = self.bump().span;
            // N32: `..<n` / `...n` / a bare `...` is a range with an open
            // start: a `Binary` whose missing operand is an empty-span
            // placeholder (as `1...`'s is), so sema builds an `IndexRange`.
            if kind != TokenKind::DotDot {
                let op = if kind == TokenKind::DotDotLess { BinOp::Range } else { BinOp::ClosedRange };
                let lhs = Expr::Ident(Span::new(self.file, op_span.lo, op_span.lo));
                let rhs = if Self::can_start_unary(self.kind()) || self.at(TokenKind::Caret) {
                    self.binary(op.precedence() + 1)
                } else {
                    Expr::Ident(Span::new(self.file, op_span.hi, op_span.hi))
                };
                return Expr::Binary { span: self.finish(lo), op, lhs: Box::new(lhs), rhs: Box::new(rhs) };
            }
            if Self::can_start_unary(self.kind()) || self.at(TokenKind::Dot) {
                return self.unary();
            }
            let hi = self.toks[self.pos - 1].span.hi;
            return Expr::Ident(Span::new(self.file, hi, hi));
        }
        // Paramless / inferred-param lambda: `=> expr` / `=> { … }`
        // (also the operand of `scope => …`).
        if self.at(TokenKind::FatArrow) {
            // N9: `=> Add` / `=> Math.Sqrt` (no parameters, a bare name or a
            // dotted path, not under `scope`/`new`) is a method reference: it
            // means the method group itself, target-typed by the `function`
            // it is assigned or passed to.
            let after_alloc = self.pos > 0
                && matches!(
                    self.toks[self.pos - 1].kind,
                    TokenKind::Keyword(Keyword::Scope | Keyword::New)
                );
            let lam = self.lambda_body(lo, Vec::new());
            if !after_alloc
                && let Expr::Lambda { body, .. } = &lam
                && let Stmt::Expr { expr, .. } = &**body
                // N35: `=> obj.M<float>` too.
                && is_name_path(match expr {
                    Expr::Generic { base, .. } => base,
                    e => e,
                })
            {
                return expr.clone();
            }
            return lam;
        }
        if let Some(op) = self.peek_unary_op() {
            self.bump();
            let olo = self.start();
            let mut operand = self.unary();
            // N39: `!x is T` is `!(x is T)`: `is` holds tighter than `!`.
            if op == UnOp::Not && self.at_kw(Keyword::Is) && !matches!(self.nth_kind(1), TokenKind::Keyword(Keyword::Delegate | Keyword::Function)) {
                self.bump();
                let was = std::mem::replace(&mut self.after_is, true);
                let rhs = self.unary();
                self.after_is = was;
                operand = Expr::Binary { span: self.finish(olo), op: BinOp::Is, lhs: Box::new(operand), rhs: Box::new(rhs) };
            }
            return Expr::Unary {
                span: self.finish(lo),
                op,
                operand: Box::new(operand),
            };
        }
        if let Some(kw) = self.peek_prefix_kw() {
            self.bump();
            // optional qualifier: `new:alloc`, `delete:null`, `scope:mixin`,
            // or `scope::` (outer/enclosing-scope marker).
            let qualifier = if self.eat(TokenKind::ColonColon) {
                None // `scope::` — enclosing scope; no named qualifier
            } else if self.eat(TokenKind::Colon) {
                let q = self.cur().span;
                // N40: `new:(mList.mAlloc) T()`: any expression.
                if self.at(TokenKind::LParen) {
                    self.skip_balanced(TokenKind::LParen, TokenKind::RParen);
                    Some(self.finish(q.lo))
                } else
                if matches!(self.kind(), TokenKind::Ident | TokenKind::Keyword(_)) {
                    self.bump();
                    // (N42: `new:ScopedAlloc! T()`, with its `!`.)
                    if matches!(kw, PrefixKw::New) && self.eat(TokenKind::Bang) { Some(self.finish(q.lo)) } else { Some(q) }
                } else {
                    self.error("expected qualifier after `:`");
                    None
                }
            } else {
                None
            };
            let mut operand = if matches!(kw, PrefixKw::New | PrefixKw::Scope | PrefixKw::Append)
                && let Some(elem) = self.try_elem_type()
            {
                self.postfix(elem)
            } else {
                self.unary()
            };
            // Allocation types can carry trailing pointer suffix that the
            // expression grammar doesn't see: `new uint8[size]*`.
            if matches!(
                kw,
                PrefixKw::New | PrefixKw::Scope | PrefixKw::Append | PrefixKw::Box
            ) {
                // (N40: not the `*` of `scope C().Count() * 2`.)
                while self.at(TokenKind::Star) && !calls(&operand) {
                    self.bump();
                }
                // Constructor args after a pointer-suffixed allocation
                // type: `append uint8[size]*(?)`.
                // N42: elements are kept: a call of the `T[n]*`, whose span
                // has the star.
                if self.at(TokenKind::LParen) {
                    let star = self.finish(lo);
                    self.bump();
                    let args = self.arg_list(TokenKind::RParen);
                    self.expect(TokenKind::RParen, "`)` to close allocation args");
                    if !matches!(&args[..], [] | [Expr::Ident(_)]) || matches!(&args[..], [Expr::Ident(s)] if s.text(self.src) != "?") {
                        if let Expr::Index { span, .. } = &mut operand {
                            span.hi = star.hi;
                            let span = Span { hi: self.finish(lo).hi, ..*span };
                            operand = Expr::Call { span, callee: Box::new(operand), args };
                        }
                    }
                }
                // Object/collection initializer: `new T() { a = 1, b }`.
                if self.at(TokenKind::LBrace) {
                    self.consume_initializer();
                }
                // Allocation destructor: `scope T() ~ delete _;`,
                // `scope [&]() => {…} ~ { b++ };` — runs on scope exit. Block
                // or expression form.
                // N38: the lowering finds it in the span, and refuses it.
                // N42: that of a lambda is kept: `~` called with the lambda and
                // one of what follows, which the check pass writes out.
                let lambda = matches!(kw, PrefixKw::New | PrefixKw::Scope) && matches!(operand, Expr::Lambda { .. });
                if lambda && !self.in_field_init && self.at(TokenKind::Tilde) {
                    let made = Expr::Prefix { span: self.finish(lo), kw, qualifier, operand: Box::new(operand) };
                    let tilde = self.bump().span;
                    let dlo = self.start();
                    let body = if self.at(TokenKind::LBrace) {
                        self.block()
                    } else {
                        let expr = self.expr();
                        Stmt::Expr { span: self.finish(dlo), expr }
                    };
                    let after = Expr::Lambda { span: self.finish(dlo), params: Vec::new(), body: Box::new(body) };
                    return Expr::Call { span: self.finish(lo), callee: Box::new(Expr::Ident(tilde)), args: vec![made, after] };
                }
                if !self.in_field_init && self.eat(TokenKind::Tilde) {
                    if self.at(TokenKind::LBrace) {
                        self.skip_balanced(TokenKind::LBrace, TokenKind::RBrace);
                    } else {
                        let _ = self.expr();
                    }
                }
            }
            let span = self.finish(lo);
            if matches!(kw, PrefixKw::New | PrefixKw::Scope) && self.made_first(&operand) {
                return made(operand, span, kw, qualifier);
            }
            return Expr::Prefix {
                span,
                kw,
                qualifier,
                operand: Box::new(operand),
            };
        }
        let primary = self.primary();
        self.postfix(primary)
    }

    /// N40: whether `new C().F()` is what follows a `new`: the object is made,
    /// and then asked. (`new C()..F()` stays whole: it is the object.)
    fn made_first(&self, e: &Expr) -> bool {
        match e {
            Expr::Call { callee, .. } => self.made_first(callee),
            Expr::Generic { base, .. } => self.made_first(base),
            Expr::Member { base, name, .. } => {
                calls(base) && !self.src[..name.lo as usize].trim_end().ends_with("..") && (self.made_first(base) || !asked(base))
            }
            Expr::Index { base, .. } => calls(base) && (self.made_first(base) || !asked(base)),
            _ => false,
        }
    }

    /// N40: the element type of `new char8*[n]`, `new Rect?[n]`,
    /// `new (int, int)[n]`, `new function void()[n]`, which the expression
    /// grammar does not read: kept as the `TypeOf` that is then indexed.
    fn try_elem_type(&mut self) -> Option<Expr> {
        if !matches!(self.kind(), TokenKind::Ident | TokenKind::LParen | TokenKind::Keyword(Keyword::Function | Keyword::Delegate)) {
            return None;
        }
        let lo = self.start();
        let save = self.save();
        let mut ty = match self.kind() {
            TokenKind::LParen => self.tuple_type(lo),
            TokenKind::Ident => self.path_type(lo),
            _ => {
                let is_delegate = self.at_kw(Keyword::Delegate);
                self.bump();
                let return_ty = Box::new(self.ty());
                if !self.at(TokenKind::LParen) {
                    self.restore(save);
                    return None;
                }
                let params = self.params().into_iter().map(|p| p.ty).collect();
                Type::Function { span: self.finish(lo), is_delegate, return_ty, params }
            }
        };
        let plain = matches!(ty, Type::Path { .. });
        let mut suffixed = false;
        while matches!(self.kind(), TokenKind::Star | TokenKind::Question) {
            let star = self.bump().kind == TokenKind::Star;
            let (span, inner) = (self.finish(lo), Box::new(ty));
            ty = if star { Type::Pointer { span, inner } } else { Type::Nullable { span, inner } };
            suffixed = true;
        }
        let more = if self.at(TokenKind::LBracket) { self.array_ranks_after_first() } else { Vec::new() };
        if self.diagnostics.len() > save.diag_len || plain && !suffixed && more.is_empty() || !self.at(TokenKind::LBracket) {
            self.restore(save);
            return None;
        }
        if more.is_empty() {
            return Some(Expr::TypeOf { span: self.finish(lo), ty });
        }
        // `new int[2][]`, `new int[][](a, b)`: an array of `int[]`.
        let elem = self.finish(lo);
        for &rank in &more {
            ty = Type::Array { span: elem, inner: Box::new(ty), rank };
        }
        self.bump(); // [
        let args = self.arg_list(TokenKind::RBracket);
        self.expect(TokenKind::RBracket, "`]` to close the array's size");
        for rank in more {
            for _ in 0..rank + 1 {
                self.bump();
            }
        }
        Some(Expr::Index { span: self.finish(lo), base: Box::new(Expr::TypeOf { span: elem, ty }), args })
    }

    /// At the `as` of `case let i as int`, which is not Beef.
    fn pattern_as(&mut self) {
        self.error("a pattern has no `as`: write `if (let i = o as int?)`, or `if (let s = o as String)` for a class");
        self.bump();
        let _ = self.ty();
        self.eat(TokenKind::Question);
    }

    /// At the `[` of `[n][][,]`: the ranks of the brackets after the first,
    /// where they are all empty.
    fn array_ranks_after_first(&self) -> Vec<u32> {
        let (mut i, mut depth) = (0, 0);
        loop {
            match self.nth_kind(i) {
                TokenKind::LBracket => depth += 1,
                TokenKind::RBracket => depth -= 1,
                TokenKind::Eof => return Vec::new(),
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
        let mut ranks = Vec::new();
        while self.nth_kind(i) == TokenKind::LBracket {
            let commas = (1..).take_while(|k| self.nth_kind(i + k) == TokenKind::Comma).count();
            if self.nth_kind(i + 1 + commas) != TokenKind::RBracket {
                return Vec::new();
            }
            ranks.push(commas as u32 + 1);
            i += commas + 2;
        }
        ranks
    }

    fn postfix(&mut self, mut e: Expr) -> Expr {
        let lo = e.span().lo;
        loop {
            match self.kind() {
                // `.` member access, and `->` pointer-member access
                // (`rcStr->Length`) — treated identically here.
                TokenKind::Dot | TokenKind::Arrow => {
                    self.bump();
                    // Beef friend-access list `.[Friend]Name` — consume
                    // and discard the bracketed attribute set for now.
                    if self.eat(TokenKind::LBracket) {
                        while !self.at(TokenKind::RBracket) && !self.at(TokenKind::Eof) {
                            self.bump();
                        }
                        self.eat(TokenKind::RBracket);
                    }
                    // `a.0` / `a.1` — tuple field access (numeric member).
                    // `inst.this(…)` — explicit constructor call; `.base`
                    // member — accept the `this`/`base` keywords as names.
                    let name = if self.at(TokenKind::Int)
                        || self.at_kw(Keyword::This)
                        || self.at_kw(Keyword::Base)
                    {
                        self.bump().span
                    } else {
                        self.expect_ident_span("member name")
                    };
                    e = Expr::Member {
                        span: self.finish(lo),
                        base: Box::new(e),
                        name,
                        conditional: false,
                    };
                }
                TokenKind::QuestionDot => {
                    self.bump();
                    let name = self.expect_ident_span("member name");
                    e = Expr::Member {
                        span: self.finish(lo),
                        base: Box::new(e),
                        name,
                        conditional: true,
                    };
                }
                // N41: `a?[i]` (written together, as upstream's `?[` is): the
                // index of a member `?` of `a`, which only an index follows.
                TokenKind::Question if self.nth_kind(1) == TokenKind::LBracket && self.toks[self.pos + 1].span.lo == self.toks[self.pos].span.hi => {
                    let name = self.bump().span;
                    e = Expr::Member {
                        span: self.finish(lo),
                        base: Box::new(e),
                        name,
                        conditional: true,
                    };
                }
                // `global::Foo` / `A::B` — `::` namespace qualifier,
                // treated like `.` for parsing.
                TokenKind::ColonColon => {
                    self.bump();
                    let name = self.expect_ident_span("name after `::`");
                    e = Expr::Member {
                        span: self.finish(lo),
                        base: Box::new(e),
                        name,
                        conditional: false,
                    };
                }
                // `obj..Method()` — Beef cascade operator; parses like a
                // member access (cascade semantics resolved in sema).
                TokenKind::DotDot if matches!(self.nth_kind(1), TokenKind::Ident) => {
                    self.bump();
                    let name = self.bump().span;
                    e = Expr::Member {
                        span: self.finish(lo),
                        base: Box::new(e),
                        name,
                        conditional: false,
                    };
                }
                TokenKind::LParen => {
                    // An inferred-ctor `.()` may carry an object
                    // initializer (`.() { mA = 1 }`); a plain call never
                    // does, so we only look for `{` in the dot-ctor case.
                    let is_dot_ctor = matches!(&e, Expr::DotIdent { .. });
                    self.bump();
                    let args = self.arg_list(TokenKind::RParen);
                    self.expect(TokenKind::RParen, "`)` to close call");
                    e = Expr::Call {
                        span: self.finish(lo),
                        callee: Box::new(e),
                        args,
                    };
                    // N9: keep it (it used to be consumed and dropped).
                    if is_dot_ctor && self.at(TokenKind::LBrace) && !self.suppress_init {
                        let entries = self.consume_initializer();
                        e = Expr::Initializer {
                            span: self.finish(lo),
                            base: Box::new(e),
                            entries,
                        };
                    }
                }
                TokenKind::LBracket => {
                    self.bump();
                    let args = self.arg_list(TokenKind::RBracket);
                    self.expect(TokenKind::RBracket, "`]` to close index");
                    e = Expr::Index {
                        span: self.finish(lo),
                        base: Box::new(e),
                        args,
                    };
                }
                TokenKind::PlusPlus => {
                    self.bump();
                    e = Expr::PostInc {
                        span: self.finish(lo),
                        operand: Box::new(e),
                    };
                }
                // `name!(args)` — Beef mixin invocation, now an explicit
                // `Expr::MixinCall` (mixins.md §3.1) so sema can see the `!`.
                // `name!::(…)` carries a `::` scope qualifier on the mixin.
                TokenKind::Bang
                    if matches!(self.nth_kind(1), TokenKind::LParen | TokenKind::ColonColon) =>
                {
                    self.bump(); // !
                    let scope_qualifier = self.eat(TokenKind::ColonColon); // optional `::`
                    self.expect(TokenKind::LParen, "`(` for mixin call");
                    let args = self.arg_list(TokenKind::RParen);
                    self.expect(TokenKind::RParen, "`)` to close mixin call");
                    e = Expr::MixinCall {
                        span: self.finish(lo),
                        callee: Box::new(e),
                        scope_qualifier,
                        type_args: Vec::new(),
                        args,
                    };
                }
                // `name!<T>(args)` — generic mixin call (`Get!<int>()`). The `!`
                // disambiguates, so the `<…>` is unambiguously a generic-arg
                // list; the following `(args)` is the mixin's call args. This is
                // the FOURTH emit site (mixins.md §3.1): it now produces an
                // `Expr::MixinCall` with `type_args` populated (and consumes the
                // `(args)` itself) so a generic mixin call routes to the same
                // variant — instead of the old `Expr::Generic` that left the
                // trailing `(args)` to a separate `Expr::Call` wrap.
                // N40: `name!:label(args)`: `scope:label` in it.
                TokenKind::Bang
                    if self.nth_kind(1) == TokenKind::Colon
                        && matches!(self.nth_kind(2), TokenKind::Ident | TokenKind::Keyword(Keyword::Mixin))
                        && self.nth_kind(3) == TokenKind::LParen =>
                {
                    self.bump(); // !
                    self.bump(); // :
                    self.bump(); // the label
                    self.bump(); // (
                    let args = self.arg_list(TokenKind::RParen);
                    self.expect(TokenKind::RParen, "`)` to close mixin call");
                    e = Expr::MixinCall {
                        span: self.finish(lo),
                        callee: Box::new(e),
                        scope_qualifier: true,
                        type_args: Vec::new(),
                        args,
                    };
                }
                TokenKind::Bang if matches!(self.nth_kind(1), TokenKind::Lt) => {
                    self.bump(); // !
                    let type_args = self.type_args();
                    // The mixin's call args. A generic mixin call always has a
                    // `(args)`; guard the `(` so a stray `name!<T>` (none in the
                    // corpus) still yields a `MixinCall` rather than a spurious
                    // diagnostic — behavior-preserving against the old `Generic`.
                    let args = if self.at(TokenKind::LParen) {
                        self.bump(); // (
                        let args = self.arg_list(TokenKind::RParen);
                        self.expect(TokenKind::RParen, "`)` to close generic mixin call");
                        args
                    } else {
                        Vec::new()
                    };
                    e = Expr::MixinCall {
                        span: self.finish(lo),
                        callee: Box::new(e),
                        scope_qualifier: false,
                        type_args,
                        args,
                    };
                }
                TokenKind::MinusMinus => {
                    self.bump();
                    e = Expr::PostDec {
                        span: self.finish(lo),
                        operand: Box::new(e),
                    };
                }
                TokenKind::Lt if Self::can_be_generic_base(&e) => {
                    if let Some(generic) = self.try_generic(&e, lo) {
                        e = generic;
                    } else {
                        break; // not a generic — let the binary loop handle `<`
                    }
                }
                // Object / collection initializer: `StructB { mA = 2 }`,
                // `new T() { 1, 2, 3 }`. Only after a constructible base; the
                // initializer is consumed and dropped for now (a later sprint
                // records it). Control-flow bodies never reach here — their
                // conditions are parenthesised, so the `{` follows the `)`.
                TokenKind::LBrace if !self.suppress_init && self.initializer_follows(&e) => {
                    // Wrap even an *empty* initializer (`.{}`, `new T() {}`): it
                    // still constructs (running field defaults / the ctor) and the
                    // braces would otherwise be silently dropped.
                    let entries = self.consume_initializer();
                    e = Expr::Initializer {
                        span: self.finish(lo),
                        base: Box::new(e),
                        entries,
                    };
                }
                _ => break,
            }
        }
        e
    }

    /// Whether a `{ … }` immediately after expr `e` (current token is `{`)
    /// is an object/collection initializer rather than an unrelated block.
    ///
    /// Allocations and call/generic/dot-ctor results take an initializer
    /// unconditionally (`new T() { … }`, `T<G> { … }`, `.() { … }`). A bare
    /// `Ident`/`Member` is the ambiguous case (`StructB { mA = 2 }` vs. a
    /// following block), so it only counts when the brace *looks* like an
    /// initializer: empty `{}`, or it opens with `ident =`.
    fn initializer_follows(&self, e: &Expr) -> bool {
        match e {
            Expr::Generic { .. }
            | Expr::Call { .. }
            // A mixin call mirrors the old `Call`/`Generic` it replaced: an
            // initializer may follow unconditionally (none in the corpus, but
            // behavior-preserving against the pre-MX-T1 shapes).
            | Expr::MixinCall { .. }
            | Expr::Index { .. }
            | Expr::DotIdent { .. }
            | Expr::Prefix { .. } => true,
            Expr::Ident(_) | Expr::Member { .. } => {
                self.nth_kind(1) == TokenKind::RBrace
                    || (self.nth_kind(1) == TokenKind::Ident
                        && self.nth_kind(2) == TokenKind::Assign)
            }
            _ => false,
        }
    }

    /// Only `Ident`, `Member`, and `Generic` (chained) can sensibly be
    /// the base of a generic-arg instantiation.
    fn can_be_generic_base(e: &Expr) -> bool {
        matches!(
            e,
            Expr::Ident(_) | Expr::DotIdent { .. } | Expr::Member { .. } | Expr::Generic { .. }
        )
    }

    /// Speculatively parse `<typelist>`; commit only if the token after
    /// `>` is in the generic-follow set. On failure, restore parser
    /// state (including any `>>`-splits).
    fn try_generic(&mut self, base: &Expr, lo: u32) -> Option<Expr> {
        let save = self.save();
        let args = self.type_args();
        // N39: `o is List<int> && ready`
        let more = self.after_is && matches!(self.kind(), TokenKind::AmpAmp | TokenKind::PipePipe | TokenKind::QuestionQuestion);
        if self.diagnostics.len() > save.diag_len || !(more || Self::is_generic_follow(self.kind())) {
            self.restore(save);
            return None;
        }
        Some(Expr::Generic {
            span: self.finish(lo),
            base: Box::new(base.clone()),
            args,
        })
    }

    /// The token kinds that can legitimately follow a generic-arg list in
    /// expression position. Anything else means the `<…>` was actually a
    /// pair of comparisons. (Standard Roslyn-style heuristic, trimmed.)
    fn is_generic_follow(k: TokenKind) -> bool {
        matches!(
            k,
            TokenKind::LParen
                | TokenKind::RParen
                | TokenKind::LBracket
                | TokenKind::RBracket
                | TokenKind::LBrace
                | TokenKind::RBrace
                | TokenKind::Dot
                | TokenKind::QuestionDot
                | TokenKind::Comma
                | TokenKind::Semicolon
                | TokenKind::Colon
                | TokenKind::Question
                | TokenKind::Assign
                | TokenKind::EqEq
                | TokenKind::NotEq
                | TokenKind::FatArrow
                | TokenKind::Eof
        )
    }

    /// Parse a lambda body after `=>` (current token is `=>`). `lo` is the
    /// lambda's start offset (covering any params already consumed); `params`
    /// are the captured parameter-name spans (empty if none / uncapturable).
    fn lambda_body(&mut self, lo: u32, params: Vec<Span>) -> Expr {
        self.bump(); // =>
        let body = if self.at(TokenKind::LBrace) {
            self.block()
        } else {
            let blo = self.start();
            let e = self.expr();
            Stmt::Expr {
                span: self.finish(blo),
                expr: e,
            }
        };
        Expr::Lambda {
            span: self.finish(lo),
            params,
            body: Box::new(body),
        }
    }

    /// Capture lambda parameter names from the already-parsed parenthesized
    /// elements: each must be a plain identifier (`(x)`, `(x, y)`). If any
    /// element isn't a bare ident (a typed/complex param), capture nothing — the
    /// lambda then has no recorded params and lowering degrades it.
    fn lambda_param_names(elems: &[Expr]) -> Vec<Span> {
        let mut names = Vec::with_capacity(elems.len());
        for e in elems {
            match e {
                Expr::Ident(s) => names.push(*s),
                _ => return Vec::new(),
            }
        }
        names
    }

    /// N43: `(int x) => x`: upstream's lambdas have names only.
    fn lambda_params_are_names(&mut self, lo: u32, elems: &[Expr]) {
        let from = self.toks[..self.pos].iter().rposition(|t| t.span.lo == lo).unwrap_or(self.pos);
        let names = self.toks[from..self.pos].windows(2).all(|w| w[0].kind != TokenKind::Ident || w[1].kind != TokenKind::Ident);
        if names && elems.iter().all(|e| matches!(e, Expr::Ident(_))) {
            return;
        }
        self.error("the parameters of a lambda are names without types, as `(x, y) => x + y`");
    }

    /// Consume an object/collection initializer `{ a = 1, b, … }`, returning each
    /// captured element expression (a field set `a = 1` is an [`Expr::Assign`]).
    /// A complex member-declaration body (`{ public int mB = 5; }`) captures no
    /// entries (it's skipped). Assumes the current token is `{`.
    fn consume_initializer(&mut self) -> Vec<Expr> {
        let mut entries: Vec<Expr> = Vec::new();
        self.bump(); // {
        while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
            let before = self.pos;
            // Anonymous-extension content (N34): member declarations come
            // first, then blocks and entries. The declarations are one
            // `Expr::Error` entry spanning them all; sema's source pre-pass
            // moves them into an anonymous subtype, and where it cannot the
            // error entry is a diagnostic at the initializer's lowering.
            if entries.is_empty() && self.at_init_member() {
                let lo = self.start();
                while self.at_init_member() && self.init_member() {}
                if self.pos != before {
                    entries.push(Expr::Error(self.finish(lo)));
                    continue;
                }
            }
            // A block entry: `{ _.mB += 1000; }`.
            if self.at(TokenKind::LBrace) {
                let lo = self.start();
                entries.push(self.block_expr(lo));
                if !self.eat(TokenKind::Comma) && !self.at(TokenKind::RBrace) {
                    self.error("expected `,` or `}` after an initializer entry");
                    self.skip_to_init_close();
                    break;
                }
                continue;
            }
            // Indexed collection-initializer entry: `[key] = value`.
            // N33: kept as `Assign { target: Index { base: Ident(<empty>),
            // args }, value }` (the empty-span base stands for the object).
            if self.at(TokenKind::LBracket) {
                let lo = self.start();
                let open = self.cur().span;
                self.bump();
                let args = self.arg_list(TokenKind::RBracket);
                self.expect(TokenKind::RBracket, "`]` to close an indexed initializer entry");
                let index = Expr::Index {
                    span: self.finish(lo),
                    base: Box::new(Expr::Ident(Span { lo: open.lo, hi: open.lo, ..open })),
                    args,
                };
                if self.eat(TokenKind::Assign) {
                    let value = self.expr();
                    entries.push(Expr::Assign {
                        span: self.finish(lo),
                        op: AssignOp::Assign,
                        target: Box::new(index),
                        value: Box::new(value),
                    });
                } else {
                    entries.push(Expr::Error(open));
                }
            } else {
                entries.push(self.expr());
            }
            if !self.eat(TokenKind::Comma) {
                // Entries are comma-separated and end at `}`. Anything else
                // is kept as an error entry, never silently dropped.
                if !self.at(TokenKind::RBrace) {
                    entries.push(Expr::Error(self.cur().span));
                    self.skip_to_init_close();
                }
                break;
            }
            if self.pos == before {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "`}` to close initializer");
        entries
    }

    /// Skip to the `}` that closes the current initializer (not consumed).
    fn skip_to_init_close(&mut self) {
        let mut depth = 1i32;
        while !self.at(TokenKind::Eof) {
            match self.kind() {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            self.bump();
        }
    }

    /// N34: whether an initializer's next item can be a member declaration:
    /// it starts with a member modifier, or a `;` ends it before any `,` or
    /// the closing `}` (an entry never holds a `;` outside its own braces),
    /// or it reads `Type name (`.
    fn at_init_member(&self) -> bool {
        match self.kind() {
            TokenKind::LBrace | TokenKind::RBrace | TokenKind::Eof => return false,
            TokenKind::Keyword(
                Keyword::Public
                | Keyword::Private
                | Keyword::Protected
                | Keyword::Internal
                | Keyword::Static
                | Keyword::Const
                | Keyword::ReadOnly
                | Keyword::Volatile
                | Keyword::Override
                | Keyword::Virtual,
            ) => return true,
            TokenKind::Ident
                if self.nth_kind(1) == TokenKind::Ident && self.nth_kind(2) == TokenKind::LParen =>
            {
                return true;
            }
            _ => {}
        }
        let mut depth = 0i32;
        for t in &self.toks[self.pos..] {
            match t.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                TokenKind::Semicolon if depth == 0 => return true,
                TokenKind::Comma if depth == 0 => return false,
                TokenKind::Eof => return false,
                _ => {}
            }
        }
        false
    }

    /// N34: parse one member declaration of an initializer and drop its tree
    /// (its text is what the pre-pass uses). `false`, with nothing consumed,
    /// when it is not one.
    fn init_member(&mut self) -> bool {
        let save = self.save();
        let (extra, hoisted) = (self.extra_members.len(), self.hoisted_items.len());
        let before = self.pos;
        let prev = std::mem::replace(&mut self.suppress_init, false);
        let diags = self.diagnostics.len();
        let m = self.member(TypeKind::Class);
        self.suppress_init = prev;
        self.extra_members.truncate(extra);
        self.hoisted_items.truncate(hoisted);
        self.primary_params = None;
        self.saw_trailing_mut = None;
        if self.pos == before || matches!(m, Member::Error(_)) || self.diagnostics.len() != diags {
            self.restore(save);
            return false;
        }
        true
    }

    fn arg_list(&mut self, close: TokenKind) -> Vec<Expr> {
        // Inside `()`/`[]`, a trailing `{` is an initializer again, even if
        // we entered while suppressing one for an enclosing construct.
        let prev_suppress = self.suppress_init;
        self.suppress_init = false;
        let mut args = Vec::new();
        while !self.at(close) && !self.at(TokenKind::Eof) {
            let before = self.pos;
            // Empty slot (a multidim array index `arr[,]` / `.[,]`): a bare
            // comma with no expression. Stand a placeholder in for it.
            if self.at(TokenKind::Comma) {
                args.push(Expr::Ident(self.cur().span));
            } else {
                args.push(self.arg());
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                break; // safety: guarantee progress
            }
        }
        self.suppress_init = prev_suppress;
        args
    }

    /// One argument: a plain expression, or a named argument `name: value`
    /// (Beef call syntax). A leading `Ident :` at argument start is always a
    /// named argument — a ternary would carry a `?`, and `::` is one token.
    fn arg(&mut self) -> Expr {
        if self.at(TokenKind::Ident) && self.nth_kind(1) == TokenKind::Colon {
            let name = self.bump().span; // name
            self.bump(); // :
            let value = self.expr();
            let span = Span::new(self.file, name.lo, value.span().hi);
            return Expr::Named {
                span,
                name,
                value: Box::new(value),
            };
        }
        let value = self.expr();
        // Typed binding pattern in argument position: `Type name`, used in
        // `case` patterns (`case .Range(let lo, int hi):`). After an argument
        // expression a bare identifier can only be such a binding name (args
        // are comma-separated, so a valid arg is otherwise followed by `,`
        // or `)`); consume it (dropped for now).
        if self.at(TokenKind::Ident) {
            self.bump();
        }
        value
    }

    fn primary(&mut self) -> Expr {
        let span = self.cur().span;
        match self.kind() {
            TokenKind::Int => {
                self.bump();
                Expr::Int(span)
            }
            TokenKind::Float => {
                self.bump();
                Expr::Float(span)
            }
            TokenKind::Char => {
                self.bump();
                Expr::Char(span)
            }
            TokenKind::Str | TokenKind::VerbatimStr => {
                self.bump();
                Expr::Str(span)
            }
            TokenKind::InterpStr => {
                self.bump();
                self.parse_interp(span)
            }
            // N28: `global::A.B` names `A.B` from the root: NewBF resolves
            // names from the root already, so the qualifier is dropped.
            TokenKind::Ident
                if self.nth_kind(1) == TokenKind::ColonColon && span.text(self.src) == "global" =>
            {
                self.bump();
                self.bump();
                self.primary()
            }
            TokenKind::Ident => {
                self.bump();
                // Single-parameter lambda: `x => body`.
                if self.at(TokenKind::FatArrow) {
                    return self.lambda_body(span.lo, vec![span]);
                }
                Expr::Ident(span)
            }
            TokenKind::Keyword(k) => self.primary_keyword(k, span),
            TokenKind::LParen => {
                let was = std::mem::take(&mut self.in_const_arg);
                let e = self.paren_or_cast();
                self.in_const_arg = was;
                e
            }
            // Lambda capture clause: `[&] (a,b) => …`, `[=] => …`,
            // `[x, &y] z => …`; or an attributed block `[IgnoreErrors] { … }`.
            // The bracket clause is consumed and dropped; what follows is a
            // block expression or a lambda.
            TokenKind::LBracket => {
                self.skip_capture_clause();
                if self.at(TokenKind::LBrace) {
                    self.block_expr(span.lo)
                } else if matches!(self.kind(), TokenKind::Semicolon | TokenKind::RParen | TokenKind::Comma) {
                    self.error("an array's values are written `scope .(1, 2)`, `new .(1, 2)`, or `.(1, 2)` for an `int[2]`");
                    Expr::Error(span)
                } else {
                    self.unary()
                }
            }
            // Block expression: `{ stmts; result }` used in expression
            // position (an `if` condition, an argument, an assignment RHS).
            // Consumed and dropped for now; placeholder primary stands in.
            TokenKind::LBrace if self.lists_values() => {
                self.error("an array's values are written `scope .(1, 2)`, `new .(1, 2)`, or `.(1, 2)` for an `int[2]`");
                self.skip_block();
                Expr::Error(span)
            }
            TokenKind::LBrace => self.block_expr(span.lo),
            // `?` — Beef "uninitialized" placeholder (e.g. `int x = ?;`).
            TokenKind::Question => {
                self.bump();
                Expr::Ident(span)
            }
            // Leading-`.` shorthand: `.Variant` (enum case), `.(args)`
            // (inferred-type ctor), `.[i]` (inferred-type indexer). The
            // postfix loop handles the call/index after we emit the
            // leading-dot primary.
            TokenKind::Dot => {
                let lo = span.lo;
                self.bump(); // .
                if self.at(TokenKind::Ident) {
                    let name = self.bump().span;
                    Expr::DotIdent {
                        span: self.finish(lo),
                        name,
                    }
                } else {
                    Expr::DotIdent {
                        span: self.finish(lo),
                        name: span,
                    }
                }
            }
            _ => {
                self.error("expected an expression");
                // Recovery: consume one token so callers make progress.
                self.bump();
                Expr::Error(span)
            }
        }
    }

    /// Consume a balanced `[ … ]` lambda capture clause (current token is
    /// `[`). Nested brackets are tracked so a capture like `[obj[0]]`
    /// closes correctly.
    fn skip_capture_clause(&mut self) {
        self.skip_balanced(TokenKind::LBracket, TokenKind::RBracket);
    }

    /// A block used in expression position: `{ stmts; result }` (an `if`
    /// condition, argument, or RHS). The statements are parsed (so inner
    /// errors are still reported); the block's value is a placeholder.
    fn block_expr(&mut self, lo: u32) -> Expr {
        let Stmt::Block { mut stmts, .. } = self.block() else { unreachable!() };
        // N30: the last expression statement, written with no `;` before
        // the `}`, is the block's value.
        let close = self.pos.checked_sub(2).and_then(|i| self.toks.get(i)).map(|t| t.kind);
        let value = match stmts.last() {
            Some(Stmt::Expr { .. }) if close != Some(TokenKind::Semicolon) => match stmts.pop() {
                Some(Stmt::Expr { expr, .. }) => Some(Box::new(expr)),
                _ => None,
            },
            _ => None,
        };
        Expr::Block {
            span: self.finish(lo),
            stmts,
            value,
        }
    }

    /// Consume a balanced `open … close` run (current token is `open`).
    fn skip_balanced(&mut self, open: TokenKind, close: TokenKind) {
        let mut depth = 0u32;
        loop {
            let k = self.kind();
            if k == open {
                depth += 1;
                self.bump();
            } else if k == close {
                self.bump();
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else if k == TokenKind::Eof {
                break;
            } else {
                self.bump();
            }
        }
    }

    /// `(Type)expr` C-style cast vs. `(expr)` parenthesised. We
    /// speculatively try to parse a type followed by `)` and a
    /// unary-startable token; if that fails we backtrack to a paren.
    fn paren_or_cast(&mut self) -> Expr {
        let save = self.save();
        let lo = self.start();
        if self.src[lo as usize..].starts_with(NOTE) {
            self.bump(); // (
            let inner = Box::new(self.expr());
            self.expect(TokenKind::RParen, "`)` to close parenthesized expression");
            return Expr::Paren { span: self.finish(lo), inner };
        }
        // N29: `(var a, obj.P, int b) = t;` — a tuple assignment target with
        // declarations (`try_tuple_pattern`'s shape).
        if let Some(t) = self.try_tuple_pattern() {
            if self.at(TokenKind::Assign) {
                return t;
            }
            self.restore(save);
        }
        self.bump(); // (
        let ty = self.ty();
        let could_be_cast = self.diagnostics.len() == save.diag_len && self.at(TokenKind::RParen);
        if could_be_cast {
            self.bump(); // )
            // N35: `(.)=> C.M` and `(function …)=> C.M`: the method
            // reference after the arrow is the operand.
            if self.at(TokenKind::FatArrow) && matches!(ty, Type::Function { .. } | Type::Var(_)) {
                self.bump();
                let operand = self.unary();
                return Expr::Cast { span: self.finish(lo), ty, operand: Box::new(operand) };
            }
            // A bare-identifier "type" only commits to a cast before an
            // unambiguous unary start. A *definite* type (pointer / generic
            // / array / tuple) also commits before `& * - + ~ ! ++ --`
            // (e.g. `(char8*)&mVal`, `(int)-1`).
            // N28: a primitive type name is a type, never a value:
            // `(int32)*z` is a cast of `*z`, not `int32 * z`.
            let definite = Self::is_definite_type(&ty)
                || matches!(&ty, Type::Path { segments, .. } if segments.len() == 1
                    && segments[0].args.is_empty()
                    && matches!(segments[0].name.text(self.src),
                        "int" | "uint" | "int8" | "int16" | "int32" | "int64" | "uint8" | "uint16"
                        | "uint32" | "uint64" | "float" | "double" | "bool" | "char8" | "char16"
                        | "char32" | "void"));
            // (N42: `(f[1])()` is a call; nothing is cast.)
            let called = self.at(TokenKind::LParen) && self.nth_kind(1) == TokenKind::RParen && self.nth_kind(2) != TokenKind::FatArrow;
            let commit = !called && Self::can_start_unary(self.kind())
                || (definite
                    && matches!(
                        self.kind(),
                        TokenKind::Star
                            | TokenKind::Amp
                            | TokenKind::Minus
                            | TokenKind::Plus
                            | TokenKind::PlusPlus
                            | TokenKind::MinusMinus
                            // `(void*)[Friend]x` — a definite type can't be
                            // indexed as a value, so `[` means a cast operand
                            // (an attributed/capture expression).
                            | TokenKind::LBracket
                    ));
            if commit {
                let operand = self.unary();
                return Expr::Cast {
                    span: self.finish(lo),
                    ty,
                    operand: Box::new(operand),
                };
            }
        }
        self.restore(save);
        if matches!(ty, Type::Path { .. }) && could_be_cast {
            // N42: `(f)()` calls `f`.
            self.bump(); // (
            let inner = self.expr();
            if matches!(inner, Expr::Ident(_) | Expr::Member { .. })
                && self.eat(TokenKind::RParen)
                && self.at(TokenKind::LParen)
                && self.nth_kind(1) == TokenKind::RParen
            {
                return inner;
            }
            self.restore(save);
        }
        // N29: `(int32 a, float b)(2, 3.0f)` — a tuple type (names allowed)
        // applied to a tuple of values: a cast that builds the tuple.
        {
            let ty = self.ty();
            if self.diagnostics.len() == save.diag_len
                && matches!(&ty, Type::Tuple { elems, .. } if elems.len() >= 2)
                && self.at(TokenKind::LParen)
            {
                let operand = self.paren_or_cast();
                if self.diagnostics.len() == save.diag_len && matches!(operand, Expr::Tuple { .. }) {
                    return Expr::Cast { span: self.finish(lo), ty, operand: Box::new(operand) };
                }
            }
            self.restore(save);
        }
        self.bump(); // (
        // Empty `()` — unit, or a zero-param lambda `() => …`.
        if self.at(TokenKind::RParen) {
            self.bump();
            if self.at(TokenKind::FatArrow) {
                return self.lambda_body(lo, Vec::new());
            }
            return Expr::Tuple {
                span: self.finish(lo),
                elems: Vec::new(),
            };
        }
        // N38: `a && (let v = maybe)`, `(V v = e)`: as `if (let v = maybe)`.
        {
            let esave = self.save();
            if let Some(inner @ Expr::CondDecl { .. }) = self.try_cond_decl()
                && self.at(TokenKind::RParen)
                && self.diagnostics.len() == esave.diag_len
            {
                self.bump();
                return Expr::Paren { span: self.finish(lo), inner: Box::new(inner) };
            }
            self.restore(esave);
        }
        // Use `arg` so tuple elements can be named (`(x: 3, y: 4)`).
        let inner = self.arg();
        // Tuple literal `(a, b, …)` or lambda params `(a, b) => …`.
        if self.at(TokenKind::Comma) {
            let mut elems = vec![inner];
            while self.eat(TokenKind::Comma) {
                if self.at(TokenKind::RParen) {
                    break;
                }
                let before = self.pos;
                elems.push(self.arg());
                if self.pos == before {
                    break;
                }
            }
            self.expect(TokenKind::RParen, "`)` to close tuple literal");
            if self.at(TokenKind::FatArrow) {
                self.lambda_params_are_names(lo, &elems);
                return self.lambda_body(lo, Self::lambda_param_names(&elems));
            }
            return Expr::Tuple {
                span: self.finish(lo),
                elems,
            };
        }
        self.expect(TokenKind::RParen, "`)` to close parenthesized expression");
        // `(x) => …` — single-param lambda.
        if self.at(TokenKind::FatArrow) {
            self.lambda_params_are_names(lo, std::slice::from_ref(&inner));
            return self.lambda_body(lo, Self::lambda_param_names(std::slice::from_ref(&inner)));
        }
        // (N42: `((f))()`, which the check pass may make of `(f)()`.)
        if self.at(TokenKind::LParen) && matches!(inner, Expr::Paren { .. }) {
            return inner;
        }
        Expr::Paren {
            span: self.finish(lo),
            inner: Box::new(inner),
        }
    }

    /// A "definite" type — one whose syntax can't be a plain expression
    /// (pointer/nullable/array/sized/tuple, or a generic-instantiated
    /// path). Used to widen the C-style-cast follow set.
    fn is_definite_type(t: &Type) -> bool {
        match t {
            Type::Pointer { .. }
            | Type::Nullable { .. }
            | Type::Array { .. }
            | Type::Sized { .. }
            | Type::Tuple { .. }
            | Type::Function { .. }
            | Type::Computed { .. }
            | Type::Anonymous(_)
            | Type::Var(_) => true,
            Type::Path { segments, .. } => segments.iter().any(|s| !s.args.is_empty()),
            Type::ConstArg { .. } | Type::Error(_) => false,
        }
    }

    /// Token kinds that commit `(X) …` to a C-style cast. Deliberately
    /// excludes tokens that are also binary/postfix operators (dot, star,
    /// amp, plus, minus, increment, decrement): `(a).b`, `(a)*b`, `(a)-b`
    /// are member-access / arithmetic, not casts. Only unambiguous unary
    /// starts qualify.
    fn can_start_unary(k: TokenKind) -> bool {
        // (N44: `(a) as T`, `(a) is T`, `(a) case .B`.)
        if let TokenKind::Keyword(Keyword::As | Keyword::Is | Keyword::Case | Keyword::In | Keyword::Else | Keyword::When) = k {
            return false;
        }
        matches!(
            k,
            TokenKind::Int
                | TokenKind::Float
                | TokenKind::Char
                | TokenKind::Str
                | TokenKind::VerbatimStr
                | TokenKind::InterpStr
                | TokenKind::Ident
                | TokenKind::LParen
                | TokenKind::Bang
                | TokenKind::Tilde
                | TokenKind::Keyword(_)
        )
    }

    fn primary_keyword(&mut self, k: Keyword, span: Span) -> Expr {
        match k {
            Keyword::True | Keyword::False => {
                self.bump();
                Expr::Bool(span)
            }
            Keyword::Null => {
                self.bump();
                Expr::Null(span)
            }
            Keyword::This => {
                self.bump();
                Expr::This(span)
            }
            Keyword::Base => {
                self.bump();
                Expr::Base(span)
            }
            // `sizeof`/`typeof`/`alignof`/`strideof` take a *type* argument,
            // which can use type-only syntax an expression can't (`char8*`,
            // `int[]`, `List<T>`). `sizeof` and `typeof` keep their type
            // (`sizeof` lowers to a compile-time byte size; `typeof` retains
            // it for reflection — RF-T4); `alignof`/`strideof` still drop it
            // (placeholder primary; recovered later).
            Keyword::SizeOf => {
                self.bump();
                if self.eat(TokenKind::LParen) {
                    let ty = self.ty();
                    self.expect(TokenKind::RParen, "`)` after type argument");
                    Expr::SizeOf { span: self.finish(span.lo), ty, kw: PrefixKw::Sizeof }
                } else {
                    Expr::Ident(span)
                }
            }
            Keyword::TypeOf => {
                self.bump();
                if self.eat(TokenKind::LParen) {
                    let ty = self.ty();
                    self.expect(TokenKind::RParen, "`)` after type argument");
                    // N31: the span covers `typeof(T)` (re-used as text).
                    Expr::TypeOf { span: self.finish(span.lo), ty }
                } else {
                    Expr::Ident(span)
                }
            }
            Keyword::OffsetOf => {
                self.bump();
                if self.eat(TokenKind::LParen) {
                    let ty = self.ty();
                    self.expect(TokenKind::Comma, "`,` after the type in `offsetof`");
                    let field = self.expect_ident_span("a field name in `offsetof`");
                    self.expect(TokenKind::RParen, "`)` after `offsetof`'s field");
                    Expr::OffsetOf { span: self.finish(span.lo), ty, field }
                } else {
                    Expr::Ident(span)
                }
            }
            Keyword::AlignOf | Keyword::StrideOf => {
                let kw = if self.at(TokenKind::Keyword(Keyword::AlignOf)) { PrefixKw::Alignof } else { PrefixKw::Strideof };
                self.bump();
                if self.eat(TokenKind::LParen) {
                    let ty = self.ty();
                    self.expect(TokenKind::RParen, "`)` after type argument");
                    Expr::SizeOf { span: self.finish(span.lo), ty, kw }
                } else {
                    Expr::Ident(span)
                }
            }
            // These take an *expression* (or optional) argument, so the
            // postfix `(…)` Call handles them: `nameof(x)`, `default(T)`,
            // `comptype(e)`. Treated as a primary. `var`/`let` below cover
            // pattern bindings (e.g. `case .Ok(var val):`). `fallthrough` is
            // a bare control-flow primary used as a statement in `switch`.
            // N40: of a type no expression can be (`default(int*)`,
            // `default((int, int))`): `(int*)default`, which is the same.
            Keyword::Default if self.nth_kind(1) == TokenKind::LParen => {
                self.bump();
                let save = self.save();
                self.bump(); // (
                let ty = self.ty();
                if self.diagnostics.len() == save.diag_len && !matches!(ty, Type::Path { .. }) && self.eat(TokenKind::RParen) {
                    return Expr::Cast { span: self.finish(span.lo), ty, operand: Box::new(Expr::Ident(span)) };
                }
                self.restore(save);
                Expr::Ident(span)
            }
            Keyword::NameOf
            | Keyword::Comptype
            | Keyword::Decltype
            | Keyword::RetType
            | Keyword::Default
            | Keyword::Fallthrough => {
                self.bump();
                Expr::Ident(span)
            }
            // `function`/`delegate` type in expression position — the RHS of
            // `is`/`as` (`obj is delegate int(int a, int b)`). Parse the
            // function type and drop it; placeholder primary stands in.
            Keyword::Function | Keyword::Delegate => {
                let _ty = self.ty();
                Expr::Ident(span)
            }
            // `var x` / `let val` — binding patterns (used in `case`
            // patterns and `if (var x = …)`); also `var ref val` / `let mut x`
            // with a binding modifier. Consume the modifier and bound name.
            Keyword::Var | Keyword::Let => {
                self.bump();
                let _ = self.eat_kw(Keyword::Ref)
                    || self.eat_kw(Keyword::Mut)
                    || self.eat_kw(Keyword::Out);
                // Keep the *bound name*'s span (the `v` in `let v`), not the
                // `let`/`var` keyword's — so a pattern like `case .Some(let v)`
                // carries the binding name for the match lowering to bind. Fall
                // back to the keyword span if no name follows.
                let name = if self.at(TokenKind::Ident) {
                    self.bump().span
                } else {
                    span
                };
                Expr::Ident(name)
            }
            _ => {
                self.error("expected an expression");
                self.bump();
                Expr::Error(span)
            }
        }
    }

    /// N8: a reserved keyword where a name belongs (`bool append`, `int32
    /// scope;`). Beef reserves every keyword (upstream's corlib writes
    /// `doAppend`), so this is an error — but one that names the keyword and
    /// consumes it as the name when a name-terminator (`follow`) comes next,
    /// so the rest of the declaration and of the type still parses rather than
    /// cascading into "expected `)`" and dropped members. `None` (nothing
    /// consumed, no error) when the current token isn't such a keyword.
    fn keyword_as_name(&mut self, what: &str, follow: &[TokenKind]) -> Option<Span> {
        let TokenKind::Keyword(k) = self.kind() else {
            return None;
        };
        if !follow.contains(&self.nth_kind(1)) {
            return None;
        }
        self.error(&format!(
            "`{}` is a keyword and cannot be used as {what}; rename it",
            k.as_str()
        ));
        Some(self.bump().span)
    }

    fn expect_ident_span(&mut self, what: &str) -> Span {
        let span = self.cur().span;
        // Accept a verbatim/ordinary identifier; also tolerate a keyword
        // used as a member name in recovery.
        if matches!(self.kind(), TokenKind::Ident) {
            self.bump();
            span
        } else if let Some(s) = self.keyword_as_name(
            what,
            &[
                TokenKind::Semicolon,
                TokenKind::Assign,
                TokenKind::Comma,
                TokenKind::RParen,
                TokenKind::LParen,
                TokenKind::LBrace,
            ],
        ) {
            s
        } else {
            self.error(&format!("expected {what}"));
            span
        }
    }

    // ── operator tables ─────────────────────────────────────────────────

    fn peek_unary_op(&self) -> Option<UnOp> {
        Some(match self.kind() {
            TokenKind::Minus => UnOp::Neg,
            TokenKind::Plus => UnOp::Pos,
            TokenKind::Bang => UnOp::Not,
            TokenKind::Tilde => UnOp::BitNot,
            TokenKind::PlusPlus => UnOp::PreInc,
            TokenKind::MinusMinus => UnOp::PreDec,
            TokenKind::Star => UnOp::Deref,
            TokenKind::Amp => UnOp::AddrOf,
            TokenKind::Caret => UnOp::FromEnd,
            _ => return None,
        })
    }

    fn peek_prefix_kw(&self) -> Option<PrefixKw> {
        let TokenKind::Keyword(k) = self.kind() else {
            return None;
        };
        Some(match k {
            Keyword::New => PrefixKw::New,
            Keyword::Scope => PrefixKw::Scope,
            Keyword::Append => PrefixKw::Append,
            Keyword::Delete => PrefixKw::Delete,
            Keyword::Box => PrefixKw::Box,
            Keyword::Ref => PrefixKw::Ref,
            Keyword::Out => PrefixKw::Out,
            Keyword::Mut => PrefixKw::Mut,
            Keyword::In => PrefixKw::In,
            Keyword::Params => PrefixKw::Params,
            _ => return None,
        })
    }

    fn peek_binop(&self) -> Option<BinOp> {
        Some(match self.kind() {
            TokenKind::Star | TokenKind::AmpStar => BinOp::Mul,
            TokenKind::Slash => BinOp::Div,
            TokenKind::Percent => BinOp::Mod,
            TokenKind::Plus | TokenKind::AmpPlus => BinOp::Add,
            TokenKind::Minus | TokenKind::AmpMinus => BinOp::Sub,
            TokenKind::Shl => BinOp::Shl,
            TokenKind::Shr => BinOp::Shr,
            TokenKind::Amp => BinOp::BitAnd,
            TokenKind::Caret => BinOp::BitXor,
            TokenKind::Pipe => BinOp::BitOr,
            TokenKind::DotDotLess => BinOp::Range,
            TokenKind::DotDotDot => BinOp::ClosedRange,
            TokenKind::Spaceship => BinOp::Compare,
            TokenKind::Lt => BinOp::Lt,
            TokenKind::Gt => BinOp::Gt,
            TokenKind::Le => BinOp::Le,
            TokenKind::Ge => BinOp::Ge,
            TokenKind::EqEq | TokenKind::StrictEq => BinOp::Eq,
            TokenKind::NotEq | TokenKind::StrictNeq => BinOp::Ne,
            TokenKind::AmpAmp => BinOp::And,
            TokenKind::PipePipe => BinOp::Or,
            TokenKind::QuestionQuestion => BinOp::NullCoalesce,
            TokenKind::Keyword(Keyword::Is) => BinOp::Is,
            TokenKind::Keyword(Keyword::As) => BinOp::As,
            TokenKind::Keyword(Keyword::Case) => BinOp::Case,
            _ => return None,
        })
    }

    fn peek_assign_op(&self) -> Option<AssignOp> {
        Some(match self.kind() {
            TokenKind::Assign => AssignOp::Assign,
            TokenKind::PlusEq | TokenKind::AmpPlusEq => AssignOp::Add,
            TokenKind::MinusEq | TokenKind::AmpMinusEq => AssignOp::Sub,
            TokenKind::StarEq | TokenKind::AmpStarEq => AssignOp::Mul,
            TokenKind::SlashEq => AssignOp::Div,
            TokenKind::PercentEq => AssignOp::Mod,
            TokenKind::AmpEq => AssignOp::And,
            TokenKind::PipeEq => AssignOp::Or,
            TokenKind::CaretEq => AssignOp::Xor,
            TokenKind::ShlEq => AssignOp::Shl,
            TokenKind::ShrEq => AssignOp::Shr,
            TokenKind::QuestionQuestionEq => AssignOp::NullCoalesce,
            _ => return None,
        })
    }

    // ── statements ──────────────────────────────────────────────────────

    fn stmt(&mut self) -> Stmt {
        // Attributes on a statement: `[Inline] { … }`, `[IgnoreErrors] …`.
        if self.at(TokenKind::LBracket) {
            let _ = self.attributes();
            return self.stmt();
        }
        // N28: `(int64 x, int64? y) = (a, 3);`
        if self.at(TokenKind::LParen)
            && let Some(s) = self.try_tuple_decl()
        {
            return s;
        }
        // Labeled statement: `label: stmt` (e.g. `outer: for (…)`).
        if self.at(TokenKind::Ident) && self.nth_kind(1) == TokenKind::Colon {
            self.bump(); // label
            self.bump(); // :
            return self.stmt();
        }
        match self.kind() {
            TokenKind::LBrace => self.block(),
            TokenKind::Semicolon => {
                let s = self.cur().span;
                self.bump();
                Stmt::Empty(s)
            }
            TokenKind::Keyword(Keyword::Throw | Keyword::Try | Keyword::Goto) => self.not_beef(),
            TokenKind::Ident if self.nth_kind(1) == TokenKind::LParen && self.of_another_language() => self.not_beef(),
            TokenKind::Keyword(Keyword::If) => self.if_stmt(),
            TokenKind::Keyword(Keyword::While) => self.while_stmt(),
            TokenKind::Keyword(Keyword::Do) | TokenKind::Keyword(Keyword::Repeat) => {
                self.do_while_stmt()
            }
            TokenKind::Keyword(Keyword::For) => self.for_stmt(),
            TokenKind::Keyword(Keyword::Return) => self.return_stmt(),
            TokenKind::Keyword(Keyword::Yield) => self.yield_stmt(),
            TokenKind::Keyword(Keyword::Break) => self.break_continue(true),
            TokenKind::Keyword(Keyword::Continue) => self.break_continue(false),
            TokenKind::Keyword(Keyword::Defer) => self.defer_stmt(),
            TokenKind::Keyword(Keyword::Var) | TokenKind::Keyword(Keyword::Let) => self.local(true),
            TokenKind::Keyword(Keyword::Switch) => self.switch_stmt(),
            // `using (resource) stmt` — RAII scope (modeled as a block).
            TokenKind::Keyword(Keyword::Using) if self.nth_kind(1) == TokenKind::LParen => {
                let lo = self.start();
                self.bump(); // using
                self.bump(); // (
                // (N40: kept for the checks; lowering reads what
                // `using_stmt.rs` writes instead.)
                let resource = if self.at_kw(Keyword::Var) || self.at_kw(Keyword::Let) {
                    self.local(false)
                } else if let Some(s) = self.try_typed_local_init(false) {
                    s
                } else {
                    let at = self.start();
                    let expr = self.expr();
                    Stmt::Expr { span: self.finish(at), expr }
                };
                self.expect(TokenKind::RParen, "`)` after using-resource");
                let body = self.stmt();
                Stmt::Block {
                    span: self.finish(lo),
                    stmts: vec![resource, body],
                }
            }
            // Local `mixin Name(params) body` inside a method.
            TokenKind::Keyword(Keyword::Mixin) => {
                let lo = self.start();
                self.bump(); // mixin
                let name = if self.at(TokenKind::Ident) {
                    self.bump().span
                } else {
                    self.error("expected mixin name");
                    self.cur().span
                };
                let generic_params = if self.at(TokenKind::Lt) {
                    self.generic_params()
                } else {
                    Vec::new()
                };
                let params = if self.at(TokenKind::LParen) {
                    self.params()
                } else {
                    Vec::new()
                };
                let _ = self.where_clauses();
                let body = if self.at(TokenKind::LBrace) {
                    self.block()
                } else if self.eat(TokenKind::FatArrow) {
                    let blo = self.start();
                    let e = self.expr();
                    self.expect(TokenKind::Semicolon, "`;` after `=> expr` body");
                    Stmt::Expr {
                        span: self.finish(blo),
                        expr: e,
                    }
                } else {
                    self.expect(TokenKind::Semicolon, "mixin body");
                    Stmt::Empty(self.cur().span)
                };
                Stmt::MixinDecl {
                    span: self.finish(lo),
                    name,
                    generic_params,
                    params,
                    body: Box::new(body),
                }
            }
            // `const`/`readonly`/`static` local: consume the modifier(s)
            // then parse `Type name = init;` (or `var`/`let`).
            TokenKind::Keyword(Keyword::Const)
            | TokenKind::Keyword(Keyword::ReadOnly)
            | TokenKind::Keyword(Keyword::Static)
                if matches!(
                    self.nth_kind(1),
                    TokenKind::Ident
                        | TokenKind::LParen
                        | TokenKind::Keyword(
                            Keyword::Var
                                | Keyword::Let
                                | Keyword::Const
                                | Keyword::ReadOnly
                                | Keyword::Static
                                | Keyword::Function
                                | Keyword::Delegate
                        )
                ) =>
            {
                let lo = self.start();
                while matches!(
                    self.kind(),
                    TokenKind::Keyword(Keyword::Const)
                        | TokenKind::Keyword(Keyword::ReadOnly)
                        | TokenKind::Keyword(Keyword::Static)
                ) {
                    self.bump();
                }
                if self.at_kw(Keyword::Var) || self.at_kw(Keyword::Let) {
                    self.local(true)
                } else {
                    let at = self.save();
                    let ty = self.ty();
                    let name = self.expect_ident_span("variable name");
                    let init = if self.eat(TokenKind::Assign) {
                        Some(self.expr())
                    } else {
                        None
                    };
                    // N40: `const int A = 1, B = 2;`
                    if self.at(TokenKind::Comma) {
                        self.restore(at);
                        if let Some(s) = self.try_typed_local() {
                            return s;
                        }
                    }
                    self.expect(TokenKind::Semicolon, "`;` after local variable");
                    Stmt::Local {
                        span: self.finish(lo),
                        is_let: false,
                        ty: Some(ty),
                        name,
                        init,
                    }
                }
            }
            _ => {
                // `ref Type name = …` — a ref-typed local. Speculatively
                // consume `ref` and try a typed local; otherwise it's a
                // `ref expr;` statement.
                if self.at_kw(Keyword::Ref) {
                    let save = self.save();
                    self.bump(); // ref
                    if let Some(s) = self.try_typed_local() {
                        return s;
                    }
                    self.restore(save);
                }
                if let Some(s) = self.try_local_function() {
                    s
                } else if let Some(s) = self.try_typed_local() {
                    s
                } else {
                    self.expr_stmt()
                }
            }
        }
    }

    /// Speculatively parse a local function declaration nested in a
    /// method body: `Type Name [<G…>] (params) { body }` (or `=> expr;` /
    /// `;`).
    fn try_local_function(&mut self) -> Option<Stmt> {
        if !matches!(
            self.kind(),
            TokenKind::Ident
                | TokenKind::LParen
                | TokenKind::Keyword(
                    Keyword::Var
                        | Keyword::Delegate
                        | Keyword::Function
                        | Keyword::Comptype
                        | Keyword::Decltype
                        | Keyword::RetType
                        | Keyword::AllocType
                )
        ) {
            return None;
        }
        let lo = self.start();
        let save = self.save();
        let return_ty = self.ty();
        // (N42: `(void)F();` is a call: there is no tuple of one.)
        let cast = matches!(&return_ty, Type::Tuple { elems, .. } if elems.len() == 1);
        if cast || self.diagnostics.len() > save.diag_len || !self.at(TokenKind::Ident) {
            self.restore(save);
            return None;
        }
        // Local-fn signature: `Ident [<G…>] (` — we require `(` after the
        // name (with optional generic params in between).
        let after_name = self.nth_kind(1);
        let looks_like_fn = match after_name {
            TokenKind::LParen => true,
            TokenKind::Lt => {
                // Could be a generic-param list, but we don't speculate
                // that hard — accept it as a local-fn candidate.
                true
            }
            _ => false,
        };
        if !looks_like_fn {
            self.restore(save);
            return None;
        }
        let name = self.bump().span;
        let generic_params = if self.at(TokenKind::Lt) {
            self.generic_params()
        } else {
            Vec::new()
        };
        if !self.at(TokenKind::LParen) {
            self.restore(save);
            return None;
        }
        let params = self.params();
        // Optional `where` clauses on local fns.
        let _ = self.where_clauses();
        let body: Stmt = if self.at(TokenKind::LBrace) {
            self.block()
        } else if self.eat(TokenKind::FatArrow) {
            let body_lo = self.start();
            let e = self.expr();
            self.expect(TokenKind::Semicolon, "`;` after `=> expr` body");
            Stmt::Expr {
                span: self.finish(body_lo),
                expr: e,
            }
        } else {
            self.expect(
                TokenKind::Semicolon,
                "`;`, `{ … }`, or `=> expr;` for function body",
            );
            Stmt::Empty(self.cur().span)
        };
        Some(Stmt::LocalFunction {
            span: self.finish(lo),
            return_ty,
            name,
            generic_params,
            params,
            body: Box::new(body),
        })
    }

    /// Speculatively parse a typed local declaration `Type name [= init];`.
    /// Returns `None` (restoring state) if the lookahead doesn't fit.
    fn try_typed_local(&mut self) -> Option<Stmt> {
        self.try_typed_local_init(true)
    }

    fn try_typed_local_init(&mut self, consume_semi: bool) -> Option<Stmt> {
        // Only attempt if the current token could plausibly start a type.
        if !matches!(
            self.kind(),
            TokenKind::Ident
                | TokenKind::LParen
                | TokenKind::Keyword(
                    Keyword::Var
                        | Keyword::Delegate
                        | Keyword::Function
                        | Keyword::Comptype
                        | Keyword::Decltype
                        | Keyword::RetType
                        | Keyword::AllocType
                )
        ) {
            return None;
        }
        let lo = self.start();
        let save = self.save();
        let ty = self.ty();
        // Demand: no errors, current is Ident, next is `=`/`;`/`,`/`)`.
        // (N42: `(void)n;` is a cast: there is no tuple of one.)
        let cast = matches!(&ty, Type::Tuple { elems, .. } if elems.len() == 1);
        if cast || self.diagnostics.len() > save.diag_len || !self.at(TokenKind::Ident) {
            self.restore(save);
            return None;
        }
        let next = self.nth_kind(1);
        // N43: `int a[3];`
        if next == TokenKind::LBracket && consume_semi {
            self.bump();
            self.error("the size of an array goes with the type, before the name: `int[3] a`, `int[] a`");
            while !matches!(self.kind(), TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof) {
                if self.at(TokenKind::LBrace) { self.skip_block() } else { _ = self.bump() }
            }
            self.eat(TokenKind::Semicolon);
            return Some(Stmt::Empty(self.finish(lo)));
        }
        if !matches!(
            next,
            TokenKind::Assign | TokenKind::Semicolon | TokenKind::Comma | TokenKind::RParen
        ) {
            self.restore(save);
            return None;
        }
        let name = self.bump().span;
        let init = if self.eat(TokenKind::Assign) {
            Some(self.expr())
        } else {
            None
        };
        let first = Stmt::Local {
            span: self.finish(lo),
            is_let: false,
            ty: Some(ty.clone()),
            name,
            init,
        };
        // Multiple declarators: `int a, b = 2, c;` — each re-uses the leading
        // type, becoming a scope-transparent `Stmt::Locals` group. (Only in
        // statement context; a for-init handles its own commas.)
        if consume_semi {
            let mut decls = vec![first];
            while self.eat(TokenKind::Comma) {
                if !self.at(TokenKind::Ident) {
                    break;
                }
                let dlo = self.start();
                let dname = self.bump().span;
                let dinit = if self.eat(TokenKind::Assign) {
                    Some(self.expr())
                } else {
                    None
                };
                decls.push(Stmt::Local {
                    span: self.finish(dlo),
                    is_let: false,
                    ty: Some(ty.clone()),
                    name: dname,
                    init: dinit,
                });
            }
            self.expect(TokenKind::Semicolon, "`;` after local variable");
            if decls.len() == 1 {
                return decls.pop();
            }
            return Some(Stmt::Locals {
                span: self.finish(lo),
                decls,
            });
        }
        Some(first)
    }

    fn switch_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // switch
        self.expect(TokenKind::LParen, "`(` after `switch`");
        let scrutinee = self.expr();
        self.expect(TokenKind::RParen, "`)` after switch scrutinee");
        self.expect(TokenKind::LBrace, "`{` to open switch body");
        let mut arms = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
            let arm_lo = self.start();
            let mut guard = None;
            let mut extra = Vec::new();
            let pattern = if self.eat_kw(Keyword::Case) {
                let cast = (self.at_kw(Keyword::Let) || self.at_kw(Keyword::Var))
                    && self.nth_kind(2) == TokenKind::Keyword(Keyword::As);
                // N42: `case when <condition>:`, also as one of several.
                let only = self.eat_kw(Keyword::When);
                let first = if cast {
                    let e = self.unary();
                    self.pattern_as();
                    e
                } else {
                    self.expr()
                };
                // Multiple values per case: `case a, b, c:` — the arm matches any.
                while self.eat(TokenKind::Comma) {
                    if self.at(TokenKind::Colon) {
                        break;
                    }
                    let before = self.pos;
                    self.eat_kw(Keyword::When);
                    let e = self.expr();
                    if self.pos == before {
                        break;
                    }
                    extra.push(e);
                }
                // Optional `when <guard>` clause: `case .Circle(let x, let y)
                // when x == 10:`. Captured so lowering can gate the arm on it.
                if !only && self.eat_kw(Keyword::When) {
                    guard = Some(self.expr());
                }
                Some(first)
            } else if self.eat_kw(Keyword::Default) {
                None
            } else {
                self.error("expected `case` or `default`");
                self.bump(); // safety: guarantee progress
                continue;
            };
            self.expect(TokenKind::Colon, "`:` after case/default label");
            let mut body = Vec::new();
            while !self.at(TokenKind::RBrace)
                && !self.at_kw(Keyword::Case)
                && !self.at_kw(Keyword::Default)
                && !self.at(TokenKind::Eof)
            {
                let before = self.pos;
                body.push(self.stmt());
                if self.pos == before {
                    self.bump();
                }
            }
            arms.push(SwitchArm {
                span: self.finish(arm_lo),
                pattern,
                extra,
                guard,
                body,
            });
        }
        self.expect(TokenKind::RBrace, "`}` to close switch");
        Stmt::Switch {
            span: self.finish(lo),
            scrutinee,
            arms,
        }
    }

    fn block(&mut self) -> Stmt {
        let lo = self.start();
        self.expect(TokenKind::LBrace, "`{`");
        let mut stmts = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
            let before = self.pos;
            stmts.push(self.stmt());
            if self.pos == before {
                self.bump(); // safety: guarantee progress
            }
        }
        self.expect(TokenKind::RBrace, "`}` to close block");
        Stmt::Block {
            span: self.finish(lo),
            stmts,
        }
    }

    /// A condition that may be a declaration: `if (Type name = expr)`,
    /// `while (Type name = expr)` (Beef binds `name` for the body). The
    /// `Type name =` prefix is consumed and the value becomes the condition
    /// (the binding is dropped for now). `var x = …` already parses via the
    /// `var`/`let` binding primary, so this targets the typed form.
    fn cond_expr(&mut self) -> Expr {
        match self.try_cond_decl() {
            Some(e) => e,
            None => self.expr(),
        }
    }

    /// `let v = maybe`, `V v = e`; `None`, and nothing consumed, otherwise.
    fn try_cond_decl(&mut self) -> Option<Expr> {
        let save = self.save();
        let lo = self.start();
        // N28: `if (let v = maybe)` / `if (var o = obj)`.
        if (self.at_kw(Keyword::Var) || self.at_kw(Keyword::Let))
            && self.nth_kind(1) == TokenKind::Ident
            && self.nth_kind(2) == TokenKind::Assign
        {
            self.bump(); // var / let
            let name = self.bump().span;
            self.bump(); // =
            let init = self.expr();
            return Some(self.cond_decl(lo, None, name, init));
        }
        if self.at(TokenKind::Ident) {
            let ty = self.ty();
            if self.diagnostics.len() == save.diag_len
                && self.at(TokenKind::Ident)
                && self.nth_kind(1) == TokenKind::Assign
            {
                let name = self.bump().span; // name
                self.bump(); // =
                let init = self.expr();
                return Some(self.cond_decl(lo, Some(ty), name, init));
            }
            self.restore(save);
        }
        None
    }

    /// N40: `let d = o as Dog && d.mAge > 3` is `(let d = o as Dog) && …`.
    fn cond_decl(&self, lo: u32, ty: Option<Type>, name: Span, init: Expr) -> Expr {
        fn begins_as(e: &Expr) -> bool {
            match e {
                Expr::Binary { op: BinOp::And, lhs, .. } => begins_as(lhs) || matches!(**lhs, Expr::Binary { op: BinOp::As, .. }),
                _ => false,
            }
        }
        match init {
            Expr::Binary { op: BinOp::And, lhs, rhs, span } if matches!(*lhs, Expr::Binary { op: BinOp::As, .. }) || begins_as(&lhs) => {
                let lhs = Box::new(self.cond_decl(lo, ty, name, *lhs));
                Expr::Binary { op: BinOp::And, lhs, rhs, span: Span { lo, ..span } }
            }
            init => Expr::CondDecl { span: Span { lo, ..init.span() }, ty, name, init: Box::new(init) },
        }
    }

    fn if_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // if
        self.expect(TokenKind::LParen, "`(` after `if`");
        let cond = self.cond_expr();
        self.expect(TokenKind::RParen, "`)` after if-condition");
        let then = Box::new(self.stmt());
        let els = if self.eat_kw(Keyword::Else) {
            Some(Box::new(self.stmt()))
        } else {
            None
        };
        Stmt::If {
            span: self.finish(lo),
            cond,
            then,
            els,
        }
    }

    fn while_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // while
        self.expect(TokenKind::LParen, "`(` after `while`");
        let cond = self.cond_expr();
        self.expect(TokenKind::RParen, "`)` after while-condition");
        let body = Box::new(self.stmt());
        Stmt::While {
            span: self.finish(lo),
            cond,
            body,
        }
    }

    fn do_while_stmt(&mut self) -> Stmt {
        let lo = self.start();
        let repeat = self.at_kw(Keyword::Repeat);
        self.bump(); // do / repeat
        let body = Box::new(self.stmt());
        // A Beef `do { … }` may be a plain breakable block with no trailing
        // `while`; only consume the condition when `while` is present.
        // N40: upstream's `do` never takes one (`repeat … while` does): a
        // `while` with a body after `do { … }` is the next statement.
        let from = self.pos;
        let mut cond = None;
        if self.eat_kw(Keyword::While) {
            self.expect(TokenKind::LParen, "`(` after `while`");
            let c = self.expr();
            self.expect(TokenKind::RParen, "`)` after while-condition");
            if self.eat(TokenKind::Semicolon) || repeat {
                cond = Some(c);
            } else {
                self.pos = from;
            }
        }
        let cond = if let Some(c) = cond {
            c
        } else {
            Expr::Ident(Span::new(self.file, lo, lo))
        };
        Stmt::DoWhile {
            span: self.finish(lo),
            body,
            cond,
        }
    }

    fn for_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // for
        self.expect(TokenKind::LParen, "`(` after `for`");
        // N39: `for (var ref x in list)`, `for (ref int x in list)`: as
        // `for (var x in ref list)`.
        let from = self.pos;
        let _ = self.eat_kw(Keyword::Var) || self.eat_kw(Keyword::Let);
        if self.eat_kw(Keyword::Ref) {
            let mut each = self.for_rest(lo);
            if let Stmt::ForEach { iter, .. } = &mut each
                && !matches!(iter, Expr::Prefix { kw: PrefixKw::Ref, .. })
            {
                let list = std::mem::replace(iter, Expr::Ident(Span::new(self.file, 0, 0)));
                *iter = Expr::Prefix { span: list.span(), kw: PrefixKw::Ref, qualifier: None, operand: Box::new(list) };
            }
            return each;
        }
        self.pos = from;
        self.for_rest(lo)
    }

    fn for_rest(&mut self, lo: u32) -> Stmt {
        // for-each: `(var? IDENT in EXPR)`
        let checkpoint = self.pos;
        let _ = self.eat_kw(Keyword::Var) || self.eat_kw(Keyword::Let);
        // N9: `(var (a, b) in EXPR)` — the name span covers `(a, b)`; sema
        // binds each name to the element's fields in order.
        if self.at(TokenKind::LParen) {
            let mut k = 1;
            while matches!(self.nth_kind(k), TokenKind::Ident | TokenKind::Comma) {
                k += 1;
            }
            if k > 1
                && self.nth_kind(k) == TokenKind::RParen
                && self.nth_kind(k + 1) == TokenKind::Keyword(Keyword::In)
            {
                let nlo = self.start();
                for _ in 0..=k {
                    self.bump();
                }
                let name = self.finish(nlo);
                self.bump(); // in
                let iter = self.expr();
                self.expect(TokenKind::RParen, "`)` after for-each");
                let body = Box::new(self.stmt());
                return Stmt::ForEach {
                    span: self.finish(lo),
                    ty: None,
                    name,
                    iter,
                    body,
                };
            }
        }
        if self.at(TokenKind::Ident) && self.nth_kind(1) == TokenKind::Keyword(Keyword::In) {
            let name = self.bump().span;
            self.bump(); // in
            let iter = self.expr();
            self.expect(TokenKind::RParen, "`)` after for-each");
            let body = Box::new(self.stmt());
            return Stmt::ForEach {
                span: self.finish(lo),
                ty: None,
                name,
                iter,
                body,
            };
        }
        self.pos = checkpoint; // not a for-each; rewind

        // Tuple-destructuring for-each: `for (var (a, b) in EXPR)`. The
        // binding pattern's span stands in for `name` (no pattern field yet).
        {
            let save = self.save();
            let _ = self.eat_kw(Keyword::Var) || self.eat_kw(Keyword::Let);
            if self.at(TokenKind::LParen) {
                let name_lo = self.cur().span.lo;
                self.skip_balanced(TokenKind::LParen, TokenKind::RParen);
                let name_hi = self.toks[self.pos - 1].span.hi;
                if self.eat_kw(Keyword::In) {
                    let name = Span::new(self.file, name_lo, name_hi);
                    let iter = self.expr();
                    self.expect(TokenKind::RParen, "`)` after for-each");
                    let body = Box::new(self.stmt());
                    return Stmt::ForEach {
                        span: self.finish(lo),
                        ty: None,
                        name,
                        iter,
                        body,
                    };
                }
            }
            self.restore(save);
        }

        // Typed for-each: `(Type IDENT in EXPR)` — e.g. `for (int i in 0..<10)`.
        {
            let save = self.save();
            let _ = self.eat_kw(Keyword::Var) || self.eat_kw(Keyword::Let);
            let ty = self.ty();
            if self.diagnostics.len() == save.diag_len
                && self.at(TokenKind::Ident)
                && self.nth_kind(1) == TokenKind::Keyword(Keyword::In)
            {
                let name = self.bump().span;
                self.bump(); // in
                let iter = self.expr();
                self.expect(TokenKind::RParen, "`)` after for-each");
                let body = Box::new(self.stmt());
                return Stmt::ForEach {
                    span: self.finish(lo),
                    ty: Some(ty),
                    name,
                    iter,
                    body,
                };
            }
            self.restore(save);
        }

        // N41: `for (Link<K, V> l = first; …)`: its `<` is no bound.
        let declares = {
            let save = self.save();
            let _ = self.ty();
            let yes = self.diagnostics.len() == save.diag_len && self.at(TokenKind::Ident) && self.nth_kind(1) == TokenKind::Assign;
            self.restore(save);
            yes
        };
        // Beef count-loop without a type: `for (var? name < EXPR)` — e.g.
        // `for (let i < 2)`. The name directly precedes `<`.
        if !declares {
            let save = self.save();
            let _ = self.eat_kw(Keyword::Var) || self.eat_kw(Keyword::Let);
            if self.at(TokenKind::Ident) && matches!(self.nth_kind(1), TokenKind::Lt | TokenKind::Le) {
                let name = self.bump().span;
                self.bump(); // < or <=
                let iter = self.expr();
                self.expect(TokenKind::RParen, "`)` after for count-loop");
                let body = Box::new(self.stmt());
                return Stmt::ForEach {
                    span: self.finish(lo),
                    ty: None,
                    name,
                    iter,
                    body,
                };
            }
            self.restore(save);
        }

        // Beef count-loop: `for (var? Type name < EXPR)` — shorthand for
        // `for (Type name = 0; name < EXPR; name++)`. Modeled as ForEach
        // (the bound goes in `iter`; sema reinterprets).
        {
            let save = self.save();
            let _ = self.eat_kw(Keyword::Var) || self.eat_kw(Keyword::Let);
            let ty = self.ty();
            if self.diagnostics.len() == save.diag_len
                && self.at(TokenKind::Ident)
                && matches!(self.nth_kind(1), TokenKind::Lt | TokenKind::Le)
            {
                let name = self.bump().span;
                self.bump(); // < or <=
                let iter = self.expr();
                self.expect(TokenKind::RParen, "`)` after for count-loop");
                let body = Box::new(self.stmt());
                return Stmt::ForEach {
                    span: self.finish(lo),
                    ty: Some(ty),
                    name,
                    iter,
                    body,
                };
            }
            self.restore(save);
        }

        // For-each over a bare expression with no binding: `for (expr)` —
        // e.g. `for (this.Split(ch))`. If the parens hold a single expression
        // followed by `)`, iterate it directly.
        {
            let save = self.save();
            if !self.at(TokenKind::Semicolon) {
                let iter = self.expr();
                if self.diagnostics.len() == save.diag_len && self.at(TokenKind::RParen) {
                    self.bump(); // )
                    let body = Box::new(self.stmt());
                    return Stmt::ForEach {
                        span: self.finish(lo),
                        ty: None,
                        name: Span::new(self.file, lo, lo),
                        iter,
                        body,
                    };
                }
            }
            self.restore(save);
        }

        // C-style: `(init; cond; update)`
        let mut init_extra = Vec::new();
        let init = if self.at(TokenKind::Semicolon) {
            None
        } else {
            let first = self.for_init(&mut init_extra);
            Some(Box::new(first))
        };
        self.expect(TokenKind::Semicolon, "`;` after for-init");
        let cond = if self.at(TokenKind::Semicolon) {
            None
        } else {
            Some(self.expr())
        };
        self.expect(TokenKind::Semicolon, "`;` after for-condition");
        let mut update_extra = Vec::new();
        let update = if self.at(TokenKind::RParen) {
            None
        } else {
            // Comma-separated update expressions: `for (…;…; i++, j--)`.
            let first = self.expr();
            while self.eat(TokenKind::Comma) {
                if self.at(TokenKind::RParen) {
                    break;
                }
                let before = self.pos;
                let e = self.expr();
                if self.pos == before {
                    break;
                }
                update_extra.push(e);
            }
            Some(first)
        };
        self.expect(TokenKind::RParen, "`)` after for-clauses");
        let body = Box::new(self.stmt());
        Stmt::For {
            span: self.finish(lo),
            init,
            init_extra,
            cond,
            update,
            update_extra,
            body,
        }
    }

    /// A for-init: a `var`/`let` local without trailing `;`, a typed
    /// local (`int32 i = 0`) without trailing `;`, or an expression. Extra
    /// comma-separated declarators of a typed init (`int i = 0, j = 10`) are
    /// pushed onto `extra`, each re-using the leading type.
    fn for_init(&mut self, extra: &mut Vec<Stmt>) -> Stmt {
        if self.at_kw(Keyword::Var) || self.at_kw(Keyword::Let) {
            let first = self.local(false);
            self.for_init_extra_decls(&first, extra);
            return first;
        }
        if let Some(s) = self.try_typed_local_init(false) {
            self.for_init_extra_decls(&s, extra);
            return s;
        }
        let lo = self.start();
        let e = self.expr();
        let first = Stmt::Expr {
            span: self.finish(lo),
            expr: e,
        };
        // N39: `for (i = 0, j = 0; …)`.
        while self.eat(TokenKind::Comma) {
            let lo = self.start();
            let expr = self.expr();
            extra.push(Stmt::Expr { span: self.finish(lo), expr });
        }
        first
    }

    /// Parse trailing `, name = expr` declarators after a typed/`var` for-init,
    /// each cloning the first declarator's type (so `for (int i=0, j=10; …)`
    /// declares both `i` and `j` as `int`). Stops at `;`.
    fn for_init_extra_decls(&mut self, first: &Stmt, extra: &mut Vec<Stmt>) {
        let ty = match first {
            Stmt::Local { ty, .. } => ty.clone(),
            _ => return,
        };
        while self.eat(TokenKind::Comma) {
            if !self.at(TokenKind::Ident) {
                break;
            }
            let lo = self.start();
            let name = self.bump().span;
            let init = if self.eat(TokenKind::Assign) {
                Some(self.expr())
            } else {
                None
            };
            extra.push(Stmt::Local {
                span: self.finish(lo),
                is_let: false,
                ty: ty.clone(),
                name,
                init,
            });
        }
    }

    fn return_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // return
        let value = if self.at(TokenKind::Semicolon) {
            None
        } else {
            Some(self.expr())
        };
        self.expect(TokenKind::Semicolon, "`;` after return");
        Stmt::Return {
            span: self.finish(lo),
            value,
        }
    }

    /// `yield return <expr>;` / `yield break;` (IT-T2). `yield` is a reserved
    /// keyword (`token.rs`), but had no `stmt()` arm before this, so `yield x`
    /// previously mis-parsed as a bogus expression statement. The two forms are
    /// the only ones Beef permits: `yield return e;` produces a `YieldReturn`,
    /// `yield break;` produces a `YieldBreak`. The eager-materialization rewrite
    /// (`rewrite_generators`, newbf-sema) desugars these before lowering.
    fn yield_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // yield
        if self.at_kw(Keyword::Break) {
            self.bump(); // break
            self.expect(TokenKind::Semicolon, "`;` after `yield break`");
            return Stmt::YieldBreak {
                span: self.finish(lo),
            };
        }
        // `yield return <expr>;` — `return` is required (Beef has no bare
        // `yield e;`). If it's absent, still consume an expression for recovery
        // so a malformed `yield` doesn't cascade.
        self.expect(TokenKind::Keyword(Keyword::Return), "`return` or `break` after `yield`");
        let value = self.expr();
        self.expect(TokenKind::Semicolon, "`;` after `yield return <expr>`");
        Stmt::YieldReturn {
            span: self.finish(lo),
            value,
        }
    }

    fn break_continue(&mut self, is_break: bool) -> Stmt {
        let lo = self.start();
        self.bump(); // break / continue
        let label = if self.at(TokenKind::Ident) {
            Some(self.bump().span)
        } else {
            None
        };
        self.expect(TokenKind::Semicolon, "`;`");
        let span = self.finish(lo);
        if is_break {
            Stmt::Break { span, label }
        } else {
            Stmt::Continue { span, label }
        }
    }

    fn defer_stmt(&mut self) -> Stmt {
        let lo = self.start();
        self.bump(); // defer
        // Beef allows `defer::`/`defer:scope` qualifiers; tolerate them.
        if self.eat(TokenKind::Colon) {
            let _ = self.bump();
        } else if self.at(TokenKind::ColonColon) {
            self.bump();
        }
        let body = Box::new(self.stmt());
        Stmt::Defer {
            span: self.finish(lo),
            body,
        }
    }

    /// N28: a typed tuple declaration, `(int64 x, int64? y) = (a, 3);`: every
    /// element is a type and a name, and `=` follows the `)`. A `Local` whose
    /// type is the tuple type and whose name span is the whole `(…)` (sema
    /// reads the names from it). `None` (nothing consumed) otherwise.
    fn try_tuple_decl(&mut self) -> Option<Stmt> {
        let save = self.save();
        let lo = self.start();
        let open = self.cur().span;
        self.bump(); // (
        let mut elems = Vec::new();
        loop {
            let before = self.pos;
            let t = self.ty();
            if self.pos == before || !self.at(TokenKind::Ident) || self.diagnostics.len() != save.diag_len {
                self.restore(save);
                return None;
            }
            self.bump(); // the element's name
            elems.push(t);
            if self.eat(TokenKind::Comma) {
                continue;
            }
            break;
        }
        let close = self.cur().span;
        if elems.len() < 2 || !self.eat(TokenKind::RParen) || !self.at(TokenKind::Assign) {
            self.restore(save);
            return None;
        }
        self.bump(); // =
        let init = self.expr();
        self.expect(TokenKind::Semicolon, "`;` after local variable");
        let names = Span::new(open.file, open.lo, close.hi);
        Some(Stmt::Local {
            span: self.finish(lo),
            is_let: false,
            ty: Some(Type::Tuple { span: names, names: vec![None; elems.len()], elems }),
            name: names,
            init: Some(init),
        })
    }

    fn local(&mut self, consume_semi: bool) -> Stmt {
        let lo = self.start();
        let is_let = self.at_kw(Keyword::Let);
        self.bump(); // var / let
        // Tuple destructuring: `var (a, b) = …`. Consume the `(names)`
        // pattern; keep the opening-paren span as the binding name.
        let name = if self.at(TokenKind::LParen) {
            let pat = self.cur().span;
            self.bump(); // (
            // (N45: `(a, (b, c))`, which the checks take apart.)
            let mut deep = 0;
            while !(deep == 0 && self.at(TokenKind::RParen)) && !self.at(TokenKind::Eof) && !self.at(TokenKind::Semicolon) {
                deep += i32::from(self.at(TokenKind::LParen)) - i32::from(self.at(TokenKind::RParen));
                self.bump();
            }
            self.expect(TokenKind::RParen, "`)` to close destructuring pattern");
            pat
        } else {
            self.expect_ident_span("variable name")
        };
        let init = if self.eat(TokenKind::Assign) {
            Some(self.expr())
        } else {
            None
        };
        let first = Stmt::Local { span: self.finish(lo), is_let, ty: None, name, init };
        if !consume_semi {
            return first;
        }
        // N39: `var a, b = 2;`
        let mut decls = vec![first];
        while self.at(TokenKind::Comma) && self.nth_kind(1) == TokenKind::Ident {
            self.bump();
            let lo = self.start();
            let name = self.bump().span;
            let init = if self.eat(TokenKind::Assign) { Some(self.expr()) } else { None };
            decls.push(Stmt::Local { span: self.finish(lo), is_let, ty: None, name, init });
        }
        self.expect(TokenKind::Semicolon, "`;` after local variable");
        if decls.len() == 1 { decls.remove(0) } else { Stmt::Locals { span: self.finish(lo), decls } }
    }

    /// N43: `foreach (var x in xs)`, `lock (x) {`.
    fn of_another_language(&self) -> bool {
        match self.cur().span.text(self.src) {
            "foreach" => {
                matches!(self.nth_kind(2), TokenKind::Keyword(Keyword::Var | Keyword::Let))
                    || self.nth_kind(2) == TokenKind::Ident && self.nth_kind(3) == TokenKind::Ident
            }
            "lock" => self.after_parens(1) == TokenKind::LBrace,
            _ => false,
        }
    }

    /// N43: `{1, 2}`, where a block would have statements.
    fn lists_values(&self) -> bool {
        let mut depth = 0;
        for k in 0.. {
            match self.nth_kind(k) {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace if depth == 1 => return false,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => depth -= 1,
                TokenKind::Comma if depth == 1 => return true,
                TokenKind::Semicolon if depth == 1 => return false,
                TokenKind::Eof => return false,
                _ => {}
            }
        }
        false
    }

    /// What follows the parentheses that the `n`th token opens.
    fn after_parens(&self, n: usize) -> TokenKind {
        let mut depth = 0;
        for k in n.. {
            match self.nth_kind(k) {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen if depth == 1 => return self.nth_kind(k + 1),
                TokenKind::RParen => depth -= 1,
                TokenKind::Eof => break,
                _ => {}
            }
        }
        TokenKind::Eof
    }

    /// N43: a statement that Beef does not have, and what it has instead.
    #[cold]
    #[inline(never)]
    fn not_beef(&mut self) -> Stmt {
        let at = self.cur().span;
        let word = at.text(self.src);
        self.error(match word {
            "throw" => "Beef has no exceptions: return a `Result<T>`, as in `return .Err;`, or stop with `Runtime.FatalError(\"…\")`",
            "try" => "Beef has no exceptions, so no `try`: ask the `Result` that a method gives, as in `if (f() case .Err)`",
            "goto" => "Beef has no `goto`: `break NAME;` and `continue NAME;` leave a loop that is written `NAME: for (…)`",
            "foreach" => "Beef writes `for (let x in xs)`, and not `foreach`",
            _ => "Beef has no `lock`: write `using (monitor.Enter()) { … }` with a `Monitor`",
        });
        self.bump();
        match word {
            "throw" | "goto" => {
                while !matches!(self.kind(), TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof) {
                    self.bump();
                }
                self.eat(TokenKind::Semicolon);
            }
            "try" => {
                self.skip_block();
                while matches!(self.cur().span.text(self.src), "catch" | "finally") {
                    self.bump();
                    self.skip_parens();
                    self.skip_block();
                }
            }
            _ => {
                self.skip_parens();
                return self.stmt();
            }
        }
        Stmt::Empty(at)
    }

    fn skip_parens(&mut self) {
        self.skip_between(TokenKind::LParen, TokenKind::RParen);
    }

    fn skip_block(&mut self) {
        self.skip_between(TokenKind::LBrace, TokenKind::RBrace);
    }

    fn skip_between(&mut self, open: TokenKind, close: TokenKind) {
        let mut depth = 0;
        while self.kind() != TokenKind::Eof {
            if self.at(open) {
                depth += 1;
            } else if depth == 0 {
                return;
            } else if self.at(close) {
                depth -= 1;
            }
            self.bump();
            if depth == 0 {
                return;
            }
        }
    }

    fn expr_stmt(&mut self) -> Stmt {
        let lo = self.start();
        let expr = self.expr();
        // A trailing expression with no `;` right before `}` is a block's
        // yielded value (`{ …; result }`) — don't require the semicolon.
        if !self.eat(TokenKind::Semicolon) && !self.at(TokenKind::RBrace) {
            self.error("expected `;` after expression statement");
        }
        Stmt::Expr {
            span: self.finish(lo),
            expr,
        }
    }

    // ── types ───────────────────────────────────────────────────────────

    /// Parse a type reference.
    fn ty(&mut self) -> Type {
        let lo = self.start();
        let base = match self.kind() {
            TokenKind::LParen => self.tuple_type(lo),
            TokenKind::Keyword(Keyword::Var | Keyword::Let) => {
                let s = self.cur().span;
                self.bump();
                Type::Var(s)
            }
            // `nullable(T)` is sugar for `T?` — parse the inner *type*.
            TokenKind::Keyword(Keyword::Nullable) => {
                self.bump();
                self.expect(TokenKind::LParen, "`(` after nullable");
                let inner = Box::new(self.ty());
                self.expect(TokenKind::RParen, "`)` after nullable argument");
                Type::Nullable {
                    span: self.finish(lo),
                    inner,
                }
            }
            // `comptype(e)` / `decltype(e)` / `rettype(e)` / `alloctype(e)` —
            // a type computed from an expression. The expression is kept.
            TokenKind::Keyword(
                k @ (Keyword::Comptype | Keyword::Decltype | Keyword::RetType | Keyword::AllocType),
            ) => {
                let kind = match k {
                    Keyword::Comptype => ComputedKind::Comptype,
                    Keyword::Decltype => ComputedKind::Decltype,
                    Keyword::RetType => ComputedKind::RetType,
                    _ => ComputedKind::Alloctype,
                };
                self.bump();
                self.expect(
                    TokenKind::LParen,
                    "`(` after comptype/decltype/rettype/alloctype",
                );
                let expr = Box::new(self.expr());
                self.expect(
                    TokenKind::RParen,
                    "`)` after comptype/decltype/rettype/alloctype argument",
                );
                Type::Computed {
                    span: self.finish(lo),
                    kind,
                    expr,
                }
            }
            // Function/delegate types: `delegate Ret(params)`,
            // `function Ret(params)`, optionally with attributes between the
            // keyword and the return type (`function [CallingConvention(.Cdecl)]
            // void(StructC)`).
            TokenKind::Keyword(Keyword::Delegate) | TokenKind::Keyword(Keyword::Function) => {
                let is_delegate = self.at_kw(Keyword::Delegate);
                self.bump();
                let _attrs = self.attributes();
                let return_ty = Box::new(self.ty());
                let params = if self.at(TokenKind::LParen) {
                    self.params().into_iter().map(|p| p.ty).collect()
                } else {
                    Vec::new()
                };
                Type::Function {
                    span: self.finish(lo),
                    is_delegate,
                    return_ty,
                    params,
                }
            }
            // Anonymous type in type position: `struct { … }`, `enum { … }`,
            // `enum : int { … }` (used as a field/return/property type). The
            // body is parsed and dropped for now; a placeholder type stands
            // in. (Named `struct Foo { … }` is a nested type decl, handled in
            // `member`.)
            TokenKind::Keyword(Keyword::Struct | Keyword::Class | Keyword::Enum)
                if matches!(self.nth_kind(1), TokenKind::LBrace | TokenKind::Colon) =>
            {
                self.anonymous_type(lo)
            }
            // Bare `.` in type position = inferred type — the `(.)`
            // cast-to-inferred-type, `StructA v = .();` etc.
            TokenKind::Dot if self.nth_kind(1) != TokenKind::Ident => {
                let s = self.cur().span;
                self.bump();
                Type::Var(s)
            }
            TokenKind::Ident => self.path_type(lo),
            _ => {
                self.error("expected a type");
                self.bump();
                Type::Error(self.finish(lo))
            }
        };
        self.type_suffixes(base)
    }

    /// Parse an anonymous type used in type position: `struct { members }`,
    /// `enum { cases }`, `enum : Base { cases }`. Captured as a nameless
    /// [`TypeDecl`] (its members and base are kept) wrapped in
    /// [`Type::Anonymous`].
    fn anonymous_type(&mut self, lo: u32) -> Type {
        // Anonymous types have no name — a zero-width span (interns to the
        // empty symbol) so they don't collide in duplicate-name checks.
        let name = Span::new(self.file, lo, lo);
        let kind = self.type_kind().unwrap_or(TypeKind::Struct);
        // Optional `: …` clause — base type(s) (`enum : int`), or an inline
        // constructor for an anonymous class (`class : this(int x, int y)`).
        let mut bases = Vec::new();
        if self.eat(TokenKind::Colon) {
            if self.at_kw(Keyword::This) {
                self.bump(); // this — inline ctor signature
                if self.at(TokenKind::LParen) {
                    let _ = self.params();
                }
            } else {
                bases.push(self.ty());
            }
        }
        let members = if self.eat(TokenKind::LBrace) {
            let m = self.members(kind);
            self.expect(TokenKind::RBrace, "`}` to close anonymous type");
            m
        } else {
            Vec::new()
        };
        Type::Anonymous(Box::new(TypeDecl {
            span: self.finish(lo),
            attributes: Vec::new(),
            modifiers: Vec::new(),
            kind,
            name,
            generic_params: Vec::new(),
            bases,
            constraints: Vec::new(),
            members,
        }))
    }

    fn path_type(&mut self, lo: u32) -> Type {
        let mut segments = Vec::new();
        // N28: `global::System.String` (see `primary`).
        if self.at_ident_text("global") && self.nth_kind(1) == TokenKind::ColonColon {
            self.bump();
            self.bump();
        }
        loop {
            if !self.at(TokenKind::Ident) {
                self.error("expected identifier in type path");
                break;
            }
            let name = self.bump().span;
            let args = if self.at(TokenKind::Lt) {
                self.type_args()
            } else {
                Vec::new()
            };
            segments.push(TypeSeg { name, args });
            // Descend on `.ident` or `::ident` (`global::System.String`).
            if (self.at(TokenKind::Dot) || self.at(TokenKind::ColonColon))
                && self.nth_kind(1) == TokenKind::Ident
            {
                self.bump();
            } else {
                break;
            }
        }
        if segments.is_empty() {
            return Type::Error(self.finish(lo));
        }
        Type::Path {
            span: self.finish(lo),
            segments,
        }
    }

    /// Parse `<T1, T2, …>` — consumes the `<` and the closing `>`,
    /// splitting a `>>` token when it closes nested generics.
    fn type_args(&mut self) -> Vec<Type> {
        debug_assert!(self.at(TokenKind::Lt));
        self.bump(); // <
        let mut args = Vec::new();
        if !self.at(TokenKind::Gt) && !self.at(TokenKind::Shr) {
            loop {
                let before = self.pos;
                // Omitted argument in an unbound generic: `typeof(Result<,>)`,
                // `Dictionary<,>`. The slot is a placeholder.
                let arg = if matches!(
                    self.kind(),
                    TokenKind::Comma | TokenKind::Gt | TokenKind::Shr
                ) {
                    Type::Var(self.cur().span)
                } else if self.at(TokenKind::Question) && matches!(self.nth_kind(1), TokenKind::Comma | TokenKind::Gt) {
                    // `F<int, ?>(x)`: that one is found from the arguments.
                    Type::Var(self.bump().span)
                } else if self.at_kw(Keyword::Const)
                    || matches!(
                        self.kind(),
                        TokenKind::Int
                            | TokenKind::Float
                            | TokenKind::Char
                            | TokenKind::Str
                            | TokenKind::VerbatimStr
                            | TokenKind::InterpStr
                            | TokenKind::Keyword(Keyword::True)
                            | TokenKind::Keyword(Keyword::False)
                            | TokenKind::Minus
                    )
                {
                    let arg_lo = self.start();
                    let _ = self.eat_kw(Keyword::Const);
                    // Parse the const value at a precedence above comparison
                    // (binding power 6) so `>` closes the generic list rather
                    // than being read as greater-than: `<const TSize + 100>`.
                    // (N44: the `>>` of `List<Fixed<const 8>>` closes both.)
                    let was = std::mem::replace(&mut self.in_const_arg, true);
                    let value = Box::new(self.binary(6));
                    self.in_const_arg = was;
                    Type::ConstArg {
                        span: self.finish(arg_lo),
                        value,
                    }
                } else {
                    self.ty()
                };
                args.push(arg);
                // `F<int...>(x)`: so are the rest.
                if self.at(TokenKind::DotDotDot) && self.nth_kind(1) == TokenKind::Gt {
                    args.push(Type::Var(self.bump().span));
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
                if self.pos == before {
                    break;
                }
            }
        }
        self.close_gt();
        args
    }

    /// Consume a single `>` close, splitting an adjacent `>>` (Shr) into
    /// two halves so `List<List<int>>` closes both generics correctly.
    fn close_gt(&mut self) -> bool {
        if self.at(TokenKind::Gt) {
            self.bump();
            return true;
        }
        if self.at(TokenKind::Shr) {
            let tok = self.toks[self.pos];
            let half = Span::new(tok.span.file, tok.span.lo + 1, tok.span.hi);
            // Replace `>>` with the remaining `>`; we've "consumed" the
            // left half. Record the mutation so `restore` can undo it.
            self.splits.push((self.pos, tok));
            self.toks[self.pos] = Token {
                kind: TokenKind::Gt,
                span: half,
            };
            return true;
        }
        self.error("expected `>` to close generic arguments");
        false
    }

    /// Parse trailing type modifiers: `*`, `?`, `[]`/`[,]`, `[N]`.
    fn type_suffixes(&mut self, mut t: Type) -> Type {
        let lo = t.span().lo;
        loop {
            t = match self.kind() {
                TokenKind::Star => {
                    self.bump();
                    Type::Pointer {
                        span: self.finish(lo),
                        inner: Box::new(t),
                    }
                }
                TokenKind::Question => {
                    self.bump();
                    Type::Nullable {
                        span: self.finish(lo),
                        inner: Box::new(t),
                    }
                }
                TokenKind::LBracket => {
                    self.bump();
                    if self.at(TokenKind::RBracket) {
                        self.bump();
                        Type::Array {
                            span: self.finish(lo),
                            inner: Box::new(t),
                            rank: 1,
                        }
                    } else if self.at(TokenKind::Comma) {
                        let mut rank = 1u32;
                        while self.eat(TokenKind::Comma) {
                            rank += 1;
                        }
                        self.expect(TokenKind::RBracket, "`]` to close array type");
                        Type::Array {
                            span: self.finish(lo),
                            inner: Box::new(t),
                            rank,
                        }
                    } else {
                        let size = Box::new(self.expr());
                        if self.at(TokenKind::Comma) {
                            // N43: `bool[8, 12]`
                            self.error("an array of a fixed size has one size: write `T[8][12]` for an array of arrays, or `T[,]` for one made with `new T[8, 12]`");
                            while self.eat(TokenKind::Comma) {
                                self.expr();
                            }
                        }
                        self.expect(TokenKind::RBracket, "`]` to close sized-array");
                        Type::Sized {
                            span: self.finish(lo),
                            inner: Box::new(t),
                            size,
                        }
                    }
                }
                _ => break,
            };
        }
        t
    }

    fn tuple_type(&mut self, lo: u32) -> Type {
        self.bump(); // (
        let mut elems = Vec::new();
        let mut names = Vec::new();
        while !self.at(TokenKind::RParen) && !self.at(TokenKind::Eof) {
            let before = self.pos;
            elems.push(self.ty());
            // Named tuple element: `(K key, V value)` — the optional
            // element name (N30: kept, so `t.key` reads that element).
            if self.at(TokenKind::Ident) {
                names.push(Some(self.bump().span));
            } else {
                names.push(None);
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                break;
            }
        }
        self.expect(TokenKind::RParen, "`)` to close tuple type");
        Type::Tuple {
            span: self.finish(lo),
            elems,
            names,
        }
    }

    // ── declarations (compilation unit / items / members) ──────────────

    fn comp_unit(&mut self) -> CompUnit {
        let lo = self.start();
        let mut items = Vec::new();
        while !self.at(TokenKind::Eof) {
            let before = self.pos;
            items.push(self.item());
            if self.pos == before {
                self.bump(); // safety
            }
        }
        items.append(&mut self.hoisted_items);
        CompUnit {
            span: self.finish(lo),
            items,
        }
    }

    fn item(&mut self) -> Item {
        let lo = self.start();
        let attributes = self.attributes();
        if self.at_kw(Keyword::Using) {
            return self.using_item(lo, attributes);
        }
        if self.at_kw(Keyword::Namespace) {
            return self.namespace_item(lo, attributes);
        }
        let modifiers = self.modifiers();
        if self.at_kw(Keyword::Delegate) {
            return self.delegate_item(lo, attributes, modifiers);
        }
        if self.at_kw(Keyword::TypeAlias) {
            return self.type_alias_item(lo, attributes, modifiers);
        }
        // N40: `function int Pick(int a);`: another name for the type.
        if self.at_kw(Keyword::Function) {
            let tlo = self.start();
            self.bump();
            let return_ty = Box::new(self.ty());
            let name = self.expect_ident_span("function type name");
            let generic_params = if self.at(TokenKind::Lt) { self.generic_params() } else { Vec::new() };
            let params = if self.at(TokenKind::LParen) {
                self.params().into_iter().map(|p| p.ty).collect()
            } else {
                self.error("expected `(` after the function type's name");
                Vec::new()
            };
            let target = Type::Function { span: self.finish(tlo), is_delegate: false, return_ty, params };
            let _ = self.where_clauses();
            self.expect(TokenKind::Semicolon, "`;` after function type");
            return Item::TypeAlias { span: self.finish(lo), attributes, modifiers, name, generic_params, target };
        }
        if self.at_type_kind_kw() {
            return Item::Type(self.type_decl(lo, attributes, modifiers));
        }
        // Namespace-level `static { members }` grouping block.
        if self.at(TokenKind::LBrace) {
            let name = self.cur().span;
            self.bump(); // {
            let members = self.members(TypeKind::Class);
            self.expect(TokenKind::RBrace, "`}` to close static block");
            return Item::Type(TypeDecl {
                span: self.finish(lo),
                attributes,
                modifiers,
                kind: TypeKind::Class,
                name,
                generic_params: Vec::new(),
                bases: Vec::new(),
                constraints: Vec::new(),
                members,
            });
        }
        self.error("expected an item declaration (using/namespace/class/struct/interface/enum)");
        // Recovery: skip to next item-ish boundary.
        self.skip_to_item_boundary();
        Item::Error(self.finish(lo))
    }

    fn type_alias_item(
        &mut self,
        lo: u32,
        attributes: Vec<Attribute>,
        modifiers: Vec<(Modifier, Span)>,
    ) -> Item {
        self.bump(); // typealias
        let name = if self.at(TokenKind::Ident) {
            self.bump().span
        } else {
            self.error("expected typealias name");
            self.cur().span
        };
        let generic_params = if self.at(TokenKind::Lt) {
            self.generic_params()
        } else {
            Vec::new()
        };
        self.expect(TokenKind::Assign, "`=` after typealias name");
        let target = self.ty();
        self.expect(TokenKind::Semicolon, "`;` after typealias");
        Item::TypeAlias {
            span: self.finish(lo),
            attributes,
            modifiers,
            name,
            generic_params,
            target,
        }
    }

    fn delegate_item(
        &mut self,
        lo: u32,
        attributes: Vec<Attribute>,
        modifiers: Vec<(Modifier, Span)>,
    ) -> Item {
        self.bump(); // delegate
        let return_ty = self.ty();
        let name = if self.at(TokenKind::Ident) {
            self.bump().span
        } else {
            self.error("expected delegate name");
            self.cur().span
        };
        let generic_params = if self.at(TokenKind::Lt) {
            self.generic_params()
        } else {
            Vec::new()
        };
        let params = if self.at(TokenKind::LParen) {
            self.params()
        } else {
            Vec::new()
        };
        let _ = self.where_clauses();
        self.expect(TokenKind::Semicolon, "`;` after delegate declaration");
        Item::Delegate {
            span: self.finish(lo),
            attributes,
            modifiers,
            return_ty,
            name,
            generic_params,
            params,
            owner: Vec::new(),
        }
    }

    fn using_item(&mut self, lo: u32, attributes: Vec<Attribute>) -> Item {
        self.bump(); // using
        // Optional access modifier on the directive: `using internal NS;`,
        // `using public NS;`.
        let access = if self.eat_kw(Keyword::Internal) {
            Some(Modifier::Internal)
        } else if self.eat_kw(Keyword::Public) {
            Some(Modifier::Public)
        } else if self.eat_kw(Keyword::Private) {
            Some(Modifier::Private)
        } else if self.eat_kw(Keyword::Protected) {
            Some(Modifier::Protected)
        } else {
            None
        };
        let is_static = self.eat_kw(Keyword::Static);
        let first_lo = self.start();
        let first = self.path_type(first_lo);
        // `using A = B;` — the first parsed name was an alias.
        let (alias, target) = if self.eat(TokenKind::Assign) {
            let alias_span = match &first {
                Type::Path { segments, .. }
                    if segments.len() == 1 && segments[0].args.is_empty() =>
                {
                    Some(segments[0].name)
                }
                _ => {
                    self.error("alias before `=` must be a single identifier");
                    None
                }
            };
            let target_lo = self.start();
            (alias_span, self.path_type(target_lo))
        } else {
            (None, first)
        };
        self.expect(TokenKind::Semicolon, "`;` after `using` directive");
        Item::Using {
            span: self.finish(lo),
            attributes,
            is_static,
            access,
            alias,
            target,
        }
    }

    fn namespace_item(&mut self, lo: u32, attributes: Vec<Attribute>) -> Item {
        self.bump(); // namespace
        let path_lo = self.start();
        let path = self.path_type(path_lo);
        let body = if self.eat(TokenKind::Semicolon) {
            None // file-scoped
        } else {
            self.expect(TokenKind::LBrace, "`{` or `;` after namespace path");
            let mut items = Vec::new();
            while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
                let before = self.pos;
                items.push(self.item());
                if self.pos == before {
                    self.bump();
                }
            }
            self.expect(TokenKind::RBrace, "`}` to close namespace");
            items.append(&mut self.hoisted_items);
            Some(items)
        };
        Item::Namespace {
            span: self.finish(lo),
            attributes,
            path,
            body,
        }
    }

    fn type_decl(
        &mut self,
        lo: u32,
        attributes: Vec<Attribute>,
        modifiers: Vec<(Modifier, Span)>,
    ) -> TypeDecl {
        let kind = self
            .type_kind()
            .expect("at_type_kind_kw guaranteed a type-kind keyword");
        // N29: `extension Ns.{ … }` / `extension { { … } }` extends a
        // namespace's `static { }` block (the type named `{`): comptime
        // emission into a global block writes it.
        let block_name = |p: &Self, at: usize| p.nth_kind(at) == TokenKind::LBrace && p.nth_kind(at + 1) == TokenKind::LBrace;
        let name = if kind == TypeKind::Extension && block_name(self, 0) {
            self.bump().span
        } else if self.at(TokenKind::Ident) {
            let first = self.bump().span;
            // N28: `extension Outer.Inner { … }` extends a nested type (the
            // name span covers the whole path; scope.rs resolves it).
            let mut hi = first.hi;
            while kind == TypeKind::Extension
                && self.at(TokenKind::Dot)
                && (self.nth_kind(1) == TokenKind::Ident || block_name(self, 1))
            {
                self.bump();
                hi = self.bump().span.hi;
            }
            Span::new(first.file, first.lo, hi)
        } else {
            self.error("expected type name");
            self.cur().span
        };
        let generic_params = if self.at(TokenKind::Lt) {
            self.generic_params()
        } else {
            Vec::new()
        };
        let bases = if self.eat(TokenKind::Colon) {
            self.base_list()
        } else {
            Vec::new()
        };
        let constraints = self.where_clauses();
        let mut primary = self.primary_params.take();
        // Bodyless / forward declaration: `struct StructB;` (or a primary
        // constructor alone: `class Box : this(int v);`).
        if self.eat(TokenKind::Semicolon) {
            return TypeDecl {
                span: self.finish(lo),
                attributes,
                modifiers,
                kind,
                name,
                generic_params,
                bases,
                constraints,
                members: primary.take().map(|pp| primary_ctor_members(pp, name, self.src)).unwrap_or_default(),
            };
        }
        let members = if self.eat(TokenKind::LBrace) {
            self.generic_stack.push(generic_params.clone());
            self.owner_stack.push(name);
            let m = self.members(kind);
            self.generic_stack.pop();
            self.owner_stack.pop();
            m
        } else {
            self.expect(TokenKind::LBrace, "`{` to open type body");
            Vec::new()
        };
        // Consume `}` (members() stops at `}` but does not consume it).
        self.expect(TokenKind::RBrace, "`}` to close type body");
        let mut members = members;
        if let Some(pp) = primary.take() {
            members.splice(0..0, primary_ctor_members(pp, name, self.src));
        }
        TypeDecl {
            span: self.finish(lo),
            attributes,
            modifiers,
            kind,
            name,
            generic_params,
            bases,
            constraints,
            members,
        }
    }

    /// Parse attributes and modifiers in any order / interleaved (Beef
    /// allows `public [Inline] static`, `[Union] public`, etc.).
    fn attrs_and_modifiers(&mut self) -> (Vec<Attribute>, Vec<(Modifier, Span)>, bool) {
        let mut attributes = Vec::new();
        let mut modifiers = Vec::new();
        let mut is_using = false;
        loop {
            let before = self.pos;
            attributes.extend(self.attributes());
            modifiers.extend(self.modifiers());
            // `using` field qualifier (member forwarding):
            // `using public ClassA mInst;`.
            if self.eat_kw(Keyword::Using) {
                is_using = true;
            }
            if self.pos == before {
                break;
            }
        }
        (attributes, modifiers, is_using)
    }

    fn at_type_kind_kw(&self) -> bool {
        matches!(
            self.kind(),
            TokenKind::Keyword(Keyword::Class)
                | TokenKind::Keyword(Keyword::Struct)
                | TokenKind::Keyword(Keyword::Interface)
                | TokenKind::Keyword(Keyword::Enum)
                | TokenKind::Keyword(Keyword::Extension)
        )
    }

    fn type_kind(&mut self) -> Option<TypeKind> {
        let TokenKind::Keyword(k) = self.kind() else {
            return None;
        };
        let kind = match k {
            Keyword::Class => TypeKind::Class,
            Keyword::Struct => TypeKind::Struct,
            Keyword::Interface => TypeKind::Interface,
            Keyword::Enum => TypeKind::Enum,
            Keyword::Extension => TypeKind::Extension,
            _ => return None,
        };
        self.bump();
        Some(kind)
    }

    fn attributes(&mut self) -> Vec<Attribute> {
        let mut attrs = Vec::new();
        while self.at(TokenKind::LBracket) {
            self.bump(); // [
            // Optional target specifier: `[return: X]`, `[field: X]`, etc.
            if self.nth_kind(1) == TokenKind::Colon
                && matches!(self.kind(), TokenKind::Ident | TokenKind::Keyword(_))
            {
                self.bump(); // target
                self.bump(); // :
            }
            loop {
                let lo = self.start();
                let name = self.path_type(lo);
                let args = if self.eat(TokenKind::LParen) {
                    let a = self.arg_list(TokenKind::RParen);
                    self.expect(TokenKind::RParen, "`)` after attribute args");
                    a
                } else {
                    Vec::new()
                };
                attrs.push(Attribute {
                    span: self.finish(lo),
                    name,
                    args,
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBracket, "`]` to close attribute");
        }
        attrs
    }

    fn modifiers(&mut self) -> Vec<(Modifier, Span)> {
        let mut mods = Vec::new();
        while let Some(m) = self.peek_modifier() {
            let span = self.cur().span;
            self.bump();
            mods.push((m, span));
        }
        mods
    }

    fn peek_modifier(&self) -> Option<Modifier> {
        let TokenKind::Keyword(k) = self.kind() else {
            return None;
        };
        Some(match k {
            Keyword::Public => Modifier::Public,
            Keyword::Private => Modifier::Private,
            Keyword::Protected => Modifier::Protected,
            Keyword::Internal => Modifier::Internal,
            Keyword::Static => Modifier::Static,
            Keyword::Abstract => Modifier::Abstract,
            Keyword::Sealed => Modifier::Sealed,
            Keyword::Virtual => Modifier::Virtual,
            Keyword::Override => Modifier::Override,
            Keyword::Extern => Modifier::Extern,
            Keyword::ReadOnly => Modifier::ReadOnly,
            Keyword::Const => Modifier::Const,
            Keyword::Mut => Modifier::Mut,
            Keyword::Ref => Modifier::Ref,
            Keyword::New => Modifier::New,
            Keyword::Inline => Modifier::Inline,
            // NB: `mixin` is NOT a modifier — it's a member kind
            // (`mixin Name(…)`), handled in `member`.
            Keyword::Append => Modifier::Append,
            Keyword::Concrete => Modifier::Concrete,
            Keyword::Implicit => Modifier::Implicit,
            Keyword::Explicit => Modifier::Explicit,
            Keyword::Volatile => Modifier::Volatile,
            _ => return None,
        })
    }

    fn generic_params(&mut self) -> Vec<GenericParam> {
        let mut params = Vec::new();
        if !self.eat(TokenKind::Lt) {
            return params;
        }
        loop {
            let lo = self.start();
            // skip any attributes on the type param
            let _ = self.attributes();
            if !self.at(TokenKind::Ident) {
                break;
            }
            let name = self.bump().span;
            params.push(GenericParam {
                span: self.finish(lo),
                name,
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.close_gt();
        params
    }

    fn base_list(&mut self) -> Vec<Type> {
        let mut bases = Vec::new();
        loop {
            let before = self.pos;
            // Beef tuple-struct/primary-ctor base clause: `: this(int a)`.
            // Consume it (params become the type's fields) and continue.
            if self.at_kw(Keyword::This) && self.nth_kind(1) == TokenKind::LParen {
                self.bump(); // this
                self.primary_params = Some(self.params());
            } else {
                bases.push(self.ty());
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                break;
            }
        }
        bases
    }

    fn where_clauses(&mut self) -> Vec<WhereClause> {
        let mut clauses = Vec::new();
        // N39: `void F<T>(T a) mut where T : struct`
        if self.at_kw(Keyword::Mut) && self.nth_kind(1) == TokenKind::Keyword(Keyword::Where) {
            self.saw_trailing_mut = Some(self.bump().span);
        }
        while self.at_kw(Keyword::Where) {
            let lo = self.start();
            self.bump(); // where
            // The constrained entity is usually a type-parameter name, but
            // can be a type expression: `where alloctype(T) : delete`.
            // Consume everything up to the `:` as the name span.
            let name = if self.at(TokenKind::Ident) && matches!(self.nth_kind(1), TokenKind::Colon)
            {
                self.bump().span
            } else {
                let name_lo = self.cur().span.lo;
                let mut depth = 0i32;
                loop {
                    if self.at(TokenKind::Eof) || self.at(TokenKind::LBrace) {
                        break;
                    }
                    if depth == 0 && self.at(TokenKind::Colon) {
                        break;
                    }
                    match self.kind() {
                        TokenKind::LParen | TokenKind::LBracket => depth += 1,
                        TokenKind::RParen | TokenKind::RBracket => depth -= 1,
                        _ => {}
                    }
                    self.bump();
                }
                Span::new(self.file, name_lo, self.toks[self.pos - 1].span.hi)
            };
            self.expect(TokenKind::Colon, "`:` after `where T`");
            let mut constraints = Vec::new();
            loop {
                let before = self.pos;
                constraints.push(self.constraint_atom());
                if !self.eat(TokenKind::Comma) {
                    break;
                }
                if self.pos == before {
                    break;
                }
            }
            clauses.push(WhereClause {
                span: self.finish(lo),
                name,
                constraints,
            });
        }
        clauses
    }

    /// One constraint atom: a type, or a keyword like `class`/`struct`/
    /// `new`/`delete` (synthesised as a single-ident Path).
    fn constraint_atom(&mut self) -> Type {
        if let TokenKind::Keyword(k) = self.kind() {
            // `where T : const Type` — const generic constraint takes a
            // type after the keyword.
            if k == Keyword::Const {
                self.bump();
                return self.ty();
            }
            // `where T : operator T <=> T` / `where bool : operator T == T`
            // — operator constraint; consume to the next clause boundary.
            if k == Keyword::Operator {
                let op_lo = self.start();
                self.bump(); // operator
                while !matches!(
                    self.kind(),
                    TokenKind::Comma | TokenKind::LBrace | TokenKind::Semicolon | TokenKind::FatArrow | TokenKind::Eof
                ) && !self.at_kw(Keyword::Where)
                {
                    self.bump();
                }
                return Type::Var(self.finish(op_lo));
            }
            if matches!(
                k,
                Keyword::Class
                    | Keyword::Struct
                    | Keyword::New
                    | Keyword::Delete
                    | Keyword::Var
                    | Keyword::Concrete
                    | Keyword::Interface
                    | Keyword::Enum
            ) {
                let span = self.bump().span;
                let base = Type::Path {
                    span,
                    segments: vec![TypeSeg {
                        name: span,
                        args: Vec::new(),
                    }],
                };
                // `where T : struct*` etc. — allow trailing type suffixes.
                return self.type_suffixes(base);
            }
        }
        self.ty()
    }

    // ── members ─────────────────────────────────────────────────────────

    fn members(&mut self, kind: TypeKind) -> Vec<Member> {
        let mut out = Vec::new();
        while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
            // Stray `;` between members — e.g. a trailing semicolon after a
            // nested type body (`enum { … };`). Skip as an empty member.
            if self.eat(TokenKind::Semicolon) {
                continue;
            }
            let before = self.pos;
            // N14: a nested `delegate R Name(params);` is hoisted.
            {
                let save = self.save();
                let lo = self.start();
                let (attributes, modifiers, _) = self.attrs_and_modifiers();
                if self.at_kw(Keyword::Delegate) {
                    let it = self.delegate_item(lo, attributes, modifiers);
                    if self.diagnostics.len() == save.diag_len
                        && let Item::Delegate { span, attributes, modifiers, return_ty, name, generic_params, params, .. } = it
                    {
                        let mut gps: Vec<GenericParam> = self.generic_stack.iter().flatten().cloned().collect();
                        gps.extend(generic_params);
                        self.hoisted_items.push(Item::Delegate {
                            span,
                            attributes,
                            modifiers,
                            return_ty,
                            name,
                            generic_params: gps,
                            params,
                            owner: self.owner_stack.clone(),
                        });
                        continue;
                    }
                }
                self.restore(save);
            }
            self.saw_trailing_mut = None;
            let mut mem = self.member(kind);
            // N12: a trailing `mut` (`void Set(int v) mut { … }`) is a modifier.
            if let (Some(sp), Member::Method { modifiers, .. }) = (self.saw_trailing_mut.take(), &mut mem) {
                modifiers.push((Modifier::Mut, sp));
            }
            // N39: `int P { get; set; } = 8;`: it is set where `this { P = 8; }`
            // would set it (a static one's value is its field's).
            let of = match &mut mem {
                Member::Property { name, modifiers, dtor, .. } if matches!(self.kind(), TokenKind::Assign | TokenKind::Tilde) => {
                    if self.at(TokenKind::Tilde) {
                        *dtor = self.field_dtor();
                        self.expect(TokenKind::Semicolon, "`;` after the property's destructor");
                    }
                    self.at(TokenKind::Assign).then(|| (*name, modifiers.iter().any(|(m, _)| *m == Modifier::Static)))
                }
                _ => None,
            };
            out.push(mem);
            if let Some((name, is_static)) = of {
                let lo = self.start();
                self.bump(); // =
                let was = std::mem::replace(&mut self.in_field_init, true);
                let value = self.expr();
                self.in_field_init = was;
                let span = self.finish(lo);
                if let Some(Member::Property { dtor, .. }) = out.last_mut() {
                    *dtor = self.field_dtor();
                }
                self.expect(TokenKind::Semicolon, "`;` after the property's value");
                if is_static {
                    if let Some(Member::Property { init, .. }) = out.last_mut() {
                        *init = Some(Box::new(value));
                    }
                } else {
                    let at = value.span();
                    let expr = Expr::Assign { span: at, op: AssignOp::Assign, target: Box::new(Expr::Ident(name)), value: Box::new(value) };
                    out.push(Member::Constructor {
                        span,
                        attributes: Vec::new(),
                        modifiers: Vec::new(),
                        generic_params: Vec::new(),
                        params: Vec::new(),
                        constraints: Vec::new(),
                        chain: None,
                        body: MethodBody::Block(Stmt::Block { span: at, stmts: vec![Stmt::Expr { span: at, expr }] }),
                    });
                }
            }
            out.append(&mut self.extra_members);
            if self.pos == before {
                // N8: never skip a token of a type body silently.
                self.error("unexpected token in a type body");
                self.bump();
            }
        }
        out
    }

    /// `~ stmt` after a field (or a property; N39).
    fn field_dtor(&mut self) -> Option<Box<Stmt>> {
        if self.at(TokenKind::Tilde) {
            let tlo = self.start();
            self.bump();
            if self.at(TokenKind::LBrace) {
                Some(Box::new(self.block()))
            } else if self.eat_kw(Keyword::If) {
                self.expect(TokenKind::LParen, "`(` after `if`");
                let cond = self.expr();
                self.expect(TokenKind::RParen, "`)` after if-condition");
                let e = self.expr();
                let then = Box::new(Stmt::Expr { span: e.span(), expr: e });
                Some(Box::new(Stmt::If { span: self.finish(tlo), cond, then, els: None }))
            } else {
                let e = self.expr();
                Some(Box::new(Stmt::Expr { span: e.span(), expr: e }))
            }
        } else {
            None
        }
    }

    /// Read-only lookahead: does the upcoming sequence look like the
    /// `IFace<Args>.Member` head of an explicit interface implementation —
    /// an identifier, an optional balanced `<…>`, then `.Ident`? The
    /// `.this` explicit-indexer form (ending in a keyword) is excluded; it's
    /// handled by the `.Ident`/`.this` walk in `member`.
    fn looks_like_explicit_iface(&self) -> bool {
        self.after_qualifier() == Some(TokenKind::Ident)
    }

    /// The token after `IFace<Args>.`, when that is what comes next.
    fn after_qualifier(&self) -> Option<TokenKind> {
        let mut i = self.pos;
        if self.toks.get(i).map(|t| t.kind) != Some(TokenKind::Ident) {
            return None;
        }
        i += 1;
        if self.toks.get(i).map(|t| t.kind) == Some(TokenKind::Lt) {
            let mut depth: i32 = 0;
            loop {
                match self.toks.get(i).map(|t| t.kind) {
                    Some(TokenKind::Lt) => depth += 1,
                    Some(TokenKind::Shl) => depth += 2,
                    Some(TokenKind::Gt) => depth -= 1,
                    Some(TokenKind::Shr) => depth -= 2,
                    Some(TokenKind::Eof) | None => return None,
                    _ => {}
                }
                i += 1;
                if depth <= 0 {
                    break;
                }
            }
        }
        if self.toks.get(i).map(|t| t.kind) != Some(TokenKind::Dot) {
            return None;
        }
        self.toks.get(i + 1).map(|t| t.kind)
    }

    fn member(&mut self, kind: TypeKind) -> Member {
        let lo = self.start();
        let (attributes, modifiers, is_using) = self.attrs_and_modifiers();

        // Enum case: `case Name [(payload)] [= value];`
        if kind == TypeKind::Enum && self.at_kw(Keyword::Case) {
            return self.enum_case(lo, attributes);
        }

        let in_cases = std::mem::take(&mut self.in_cases);
        if in_cases && kind == TypeKind::Enum && self.at(TokenKind::Ident) && self.nth_kind(1) == TokenKind::LParen {
            return self.enum_case(lo, attributes);
        }

        // C-style enum value: `Name [= value],` / `Name [= value];`
        // (no `case` keyword — common in real-world Beef enums).
        if kind == TypeKind::Enum && self.at(TokenKind::Ident) {
            let next = self.nth_kind(1);
            if matches!(
                next,
                TokenKind::Comma | TokenKind::Semicolon | TokenKind::Assign | TokenKind::RBrace
            ) {
                let name = self.bump().span;
                let value = if self.eat(TokenKind::Assign) {
                    Some(self.expr())
                } else {
                    None
                };
                let comma = self.eat(TokenKind::Comma);
                self.in_cases = in_cases && comma;
                let _ = comma || self.eat(TokenKind::Semicolon);
                return Member::EnumCase {
                    span: self.finish(lo),
                    attributes,
                    name,
                    payload: Vec::new(),
                    value,
                };
            }
        }

        // `typealias Name [<G…>] = Type;`
        if self.at_kw(Keyword::TypeAlias) {
            return self.type_alias_member(lo, attributes, modifiers);
        }

        // Nested *named* type. An anonymous `struct {…}` / `enum {…}` /
        // `enum : int {…}` (no name after the keyword) is instead a member
        // whose *type* is anonymous — it falls through to `self.ty()` below.
        if self.at_type_kind_kw() && self.nth_kind(1) == TokenKind::Ident {
            return Member::Nested(self.type_decl(lo, attributes, modifiers));
        }

        // `static { members }` — a static member-grouping block (Beef
        // groups statics this way). Parse its contents as MEMBERS and
        // model as a nested anonymous type.
        if self.at(TokenKind::LBrace) {
            let name = self.cur().span;
            self.bump(); // {
            let members = self.members(kind);
            self.expect(TokenKind::RBrace, "`}` to close static block");
            return Member::Nested(TypeDecl {
                span: self.finish(lo),
                attributes,
                modifiers,
                kind,
                name,
                generic_params: Vec::new(),
                bases: Vec::new(),
                constraints: Vec::new(),
                members,
            });
        }

        // Mixin member: `[mods] mixin Name(params) body` (no return type).
        if self.at_kw(Keyword::Mixin) {
            self.bump(); // mixin
            let name = if self.at(TokenKind::Ident) {
                self.bump().span
            } else {
                self.error("expected mixin name");
                self.cur().span
            };
            let generic_params = if self.at(TokenKind::Lt) {
                self.generic_params()
            } else {
                Vec::new()
            };
            let params = if self.at(TokenKind::LParen) {
                self.params()
            } else {
                Vec::new()
            };
            let constraints = self.where_clauses();
            let body = self.method_body();
            return Member::Mixin {
                span: self.finish(lo),
                attributes,
                modifiers,
                name,
                generic_params,
                params,
                constraints,
                body,
            };
        }

        // Constructor: `this(...)`, generic `this<T>(...)`, or paren-less
        // `this { … }`.
        if self.at_kw(Keyword::This)
            && matches!(
                self.nth_kind(1),
                TokenKind::LParen | TokenKind::LBrace | TokenKind::Lt
            )
        {
            self.bump(); // this
            // Optional generic parameters: `this<T3>(…)`.
            let generic_params = if self.at(TokenKind::Lt) {
                self.generic_params()
            } else {
                Vec::new()
            };
            let params = if self.at(TokenKind::LParen) {
                self.params()
            } else {
                Vec::new()
            };
            // Optional constructor chain: `: this(args)` / `: base(args)` /
            // `: this[Friend](args)` etc. We just consume an expression.
            // Suppress trailing-`{` initializer parsing so the chain doesn't
            // swallow the constructor body `{ … }` (it's still allowed inside
            // the chain's argument parens).
            // N40: `this<T>(T v) where T : struct : this(…)` too.
            let mut constraints = self.where_clauses();
            let mut chain = None;
            if self.eat(TokenKind::Colon) {
                let prev = self.suppress_init;
                self.suppress_init = true;
                chain = Some(Box::new(self.expr()));
                self.suppress_init = prev;
            }
            // Optional `where` constraints on a generic constructor.
            constraints.extend(self.where_clauses());
            let body = self.method_body();
            return Member::Constructor {
                span: self.finish(lo),
                attributes,
                modifiers,
                generic_params,
                params,
                constraints,
                chain,
                body,
            };
        }

        // Destructor: `~this()`
        if self.at(TokenKind::Tilde) && self.nth_kind(1) == TokenKind::Keyword(Keyword::This) {
            self.bump(); // ~
            self.bump(); // this
            self.expect(TokenKind::LParen, "`(` after `~this`");
            self.expect(TokenKind::RParen, "`)` after `~this(`");
            let body = self.method_body();
            return Member::Destructor {
                span: self.finish(lo),
                attributes,
                modifiers,
                body,
            };
        }

        // Conversion-shaped operator: `operator T(...)` (no explicit return
        // type — the operator IS the target type or symbol).
        if self.at_kw(Keyword::Operator) {
            let op_lo = self.start();
            self.bump(); // operator
            // N10: the target type is the return type (`operator StructA(float)`
            // returns a `StructA`), not an error type that lowers to `ptr`.
            let target = if self.at(TokenKind::LParen) { None } else { Some(self.ty()) };
            while !self.at(TokenKind::LParen) && !self.at(TokenKind::Eof) {
                self.bump();
            }
            let name = self.finish(op_lo);
            let params = self.params();
            let _ = self.where_clauses();
            let body = self.method_body();
            return Member::Method {
                span: self.finish(lo),
                attributes,
                modifiers,
                return_ty: target.unwrap_or(Type::Error(name)),
                name,
                generic_params: Vec::new(),
                params,
                constraints: Vec::new(),
                body,
                explicit_iface: None,
            };
        }

        // N4/DE-T2: `event DelegateType Name;` — `event` is a CONTEXTUAL
        // keyword (it stays an identifier everywhere else: corlib-slice uses it
        // as a parameter name), recognized only at member position and only in
        // the exact `event T N;` shape.
        // N6: `event Action<int32> Name;` — a generic delegate event type.
        if self.at_ident_text("event")
            && self.nth_kind(1) == TokenKind::Ident
            && ((self.nth_kind(2) == TokenKind::Ident && self.nth_kind(3) == TokenKind::Semicolon)
                || self.nth_kind(2) == TokenKind::Lt)
        {
            self.bump(); // event
            let ty = self.ty();
            let name = self.bump().span;
            self.expect(TokenKind::Semicolon, "`;` after event");
            return Member::Field {
                span: self.finish(lo),
                attributes,
                modifiers,
                ty,
                name,
                init: None,
                is_using,
                is_event: true,
                dtor: None,
            };
        }

        // Otherwise: `Type Name …` — a field / method / property /
        // operator. After the return type we may instead see `operator`
        // (operator method) — the "name" then spans the operator symbol(s).
        let ty = self.ty();

        // Anonymous field: `public struct { … };` — the (anonymous) type IS
        // the member, with no name. Emit a name-less field (empty-span name).
        if self.at(TokenKind::Semicolon) {
            let name = Span::new(self.file, lo, lo);
            self.bump(); // ;
            return Member::Field {
                span: self.finish(lo),
                attributes,
                modifiers,
                ty,
                name,
                init: None,
                is_using,
                is_event: false,
                dtor: None,
            };
        }

        // Indexer: `Type this[params] { accessors }` or `=> expr;`.
        if self.at_kw(Keyword::This) && self.nth_kind(1) == TokenKind::LBracket {
            let name = self.bump().span;
            let index_params = self.bracketed_params();
            // N43: `T* this[int i] mut => …;`
            let is_mut = self.mut_before_arrow();
            let accessors = if self.eat(TokenKind::LBrace) {
                let mut accs = Vec::new();
                while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
                    let before = self.pos;
                    accs.push(self.accessor());
                    if self.pos == before {
                        self.bump();
                    }
                }
                self.expect(TokenKind::RBrace, "`}` to close indexer body");
                accs
            } else if self.eat(TokenKind::FatArrow) {
                let acc_span = self.finish(lo);
                let e = self.expr();
                self.expect(TokenKind::Semicolon, "`;` after expression-bodied indexer");
                vec![Accessor {
                    span: acc_span,
                    attributes: Vec::new(),
                    modifiers: is_mut.into_iter().collect(),
                    kind: AccessorKind::Get,
                    body: MethodBody::Expr(e),
                }]
            } else {
                self.expect(
                    TokenKind::Semicolon,
                    "`{ accessors }` or `=> expr;` for indexer",
                );
                Vec::new()
            };
            return Member::Property {
                span: self.finish(lo),
                attributes,
                modifiers,
                ty,
                name,
                accessors,
                index_params,
                explicit_iface: None,
                    init: None,
                    dtor: None,
            };
        }
        // The qualifying interface of an explicit interface implementation,
        // if any (`Ret IFace<Args>.Member …`). Captured so the member name
        // doesn't false-collide with a same-named regular member and so sema
        // can resolve the impl.
        let mut explicit_iface: Option<Type> = None;

        let name = if self.at_kw(Keyword::Operator) {
            let op_lo = self.start();
            self.bump(); // operator
            // Consume the operator name up to `(` — symbols, or a type /
            // keyword for conversion ops (`operator implicit`, `operator T`).
            // N35: a `<` after the symbol opens type parameters
            // (`operator+<T2>(…)`).
            let first = self.pos;
            while !self.at(TokenKind::LParen)
                && !self.at(TokenKind::Eof)
                && !(self.pos > first && self.at(TokenKind::Lt) && self.nth_kind(1) == TokenKind::Ident)
            {
                self.bump();
            }
            self.finish(op_lo)
        } else if self.looks_like_explicit_iface() {
            // Parse the whole `IFace<Args>.Member` as a type path, then peel
            // the final segment off as the member name. (The `.this`
            // explicit-indexer form ends in a keyword, so it isn't matched
            // here and falls to the `.Ident`/`.this` walk below.)
            let path = self.ty();
            match split_qualified_name(path) {
                Some((iface, member)) => {
                    explicit_iface = Some(iface);
                    member
                }
                None => {
                    self.error("malformed explicit interface member");
                    self.skip_to_member_boundary();
                    return Member::Error(self.finish(lo));
                }
            }
        } else if self.at(TokenKind::Ident) && self.after_qualifier() == Some(TokenKind::Keyword(Keyword::This)) {
            // `V IList<V>.this[int i]`.
            explicit_iface = Some(self.ty());
            self.bump(); // .
            self.bump().span // this
        } else if self.at(TokenKind::Ident) {
            self.bump().span
        } else if let Some(s) = self.keyword_as_name(
            "a member name",
            &[TokenKind::Semicolon, TokenKind::Assign, TokenKind::LParen, TokenKind::LBrace],
        ) {
            s
        } else {
            self.error("expected member name");
            self.skip_to_member_boundary();
            return Member::Error(self.finish(lo));
        };

        // Optional generic params on a method.
        let mut generic_params = if self.at(TokenKind::Lt) {
            self.generic_params()
        } else {
            Vec::new()
        };

        // Fallback explicit-interface walk for forms not captured as a type
        // path above — chiefly the `.this` explicit indexer
        // (`Ret IFoo.this[…]`). The final segment becomes the member name.
        let mut name = name;
        while self.at(TokenKind::Dot)
            && matches!(
                self.nth_kind(1),
                TokenKind::Ident | TokenKind::Keyword(Keyword::This)
            )
        {
            self.bump(); // .
            name = self.bump().span; // Ident or `this` (explicit-iface indexer)
            generic_params = if self.at(TokenKind::Lt) {
                self.generic_params()
            } else {
                Vec::new()
            };
        }

        // Explicit-interface indexer: `Ret IFoo.this[params] { … }`.
        if self.at(TokenKind::LBracket) {
            let index_params = self.bracketed_params();
            // N43: `T* this[int i] mut => …;`
            let is_mut = self.mut_before_arrow();
            let accessors = if self.eat(TokenKind::LBrace) {
                let mut accs = Vec::new();
                while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
                    let before = self.pos;
                    accs.push(self.accessor());
                    if self.pos == before {
                        self.bump();
                    }
                }
                self.expect(TokenKind::RBrace, "`}` to close indexer body");
                accs
            } else if self.eat(TokenKind::FatArrow) {
                let acc_span = self.finish(lo);
                let e = self.expr();
                self.expect(TokenKind::Semicolon, "`;` after expression-bodied indexer");
                vec![Accessor {
                    span: acc_span,
                    attributes: Vec::new(),
                    modifiers: is_mut.into_iter().collect(),
                    kind: AccessorKind::Get,
                    body: MethodBody::Expr(e),
                }]
            } else {
                self.expect(TokenKind::Semicolon, "`{ … }` or `=> expr;` for indexer");
                Vec::new()
            };
            return Member::Property {
                span: self.finish(lo),
                attributes,
                modifiers,
                ty,
                name,
                accessors,
                index_params,
                explicit_iface,
                init: None,
                dtor: None,
            };
        }

        match self.kind() {
            TokenKind::LParen => {
                let params = self.params();
                let constraints = self.where_clauses();
                let body = self.method_body();
                Member::Method {
                    span: self.finish(lo),
                    attributes,
                    modifiers,
                    return_ty: ty,
                    name,
                    generic_params,
                    params,
                    constraints,
                    body,
                    explicit_iface,
                }
            }
            TokenKind::LBrace => {
                self.bump(); // {
                let mut accessors = Vec::new();
                while !self.at(TokenKind::RBrace) && !self.at(TokenKind::Eof) {
                    let before = self.pos;
                    accessors.push(self.accessor());
                    if self.pos == before {
                        self.bump();
                    }
                }
                self.expect(TokenKind::RBrace, "`}` to close property body");
                Member::Property {
                    span: self.finish(lo),
                    attributes,
                    modifiers,
                    ty,
                    name,
                    accessors,
                    index_params: Vec::new(),
                    explicit_iface,
                    init: None,
                    dtor: None,
                }
            }
            // Expression-bodied property: `Type Name => expr;`
            // (N43: `Type Name mut => expr;` as well.)
            TokenKind::FatArrow | TokenKind::Keyword(Keyword::Mut) if self.at(TokenKind::FatArrow) || self.nth_kind(1) == TokenKind::FatArrow => {
                let is_mut = self.mut_before_arrow();
                self.bump();
                let e = self.expr();
                let accessor_span = self.finish(lo);
                self.expect(TokenKind::Semicolon, "`;` after expression-bodied property");
                Member::Property {
                    span: self.finish(lo),
                    attributes,
                    modifiers,
                    ty,
                    name,
                    accessors: vec![Accessor {
                        span: accessor_span,
                        attributes: Vec::new(),
                        modifiers: is_mut.into_iter().collect(),
                        kind: AccessorKind::Get,
                        body: MethodBody::Expr(e),
                    }],
                    index_params: Vec::new(),
                    explicit_iface,
                    init: None,
                    dtor: None,
                }
            }
            _ => {
                let init = if self.eat(TokenKind::Assign) {
                    let was = std::mem::replace(&mut self.in_field_init, true);
                    let e = self.expr();
                    self.in_field_init = was;
                    Some(e)
                } else {
                    None
                };
                // Beef field destructor: `= new T() ~ delete _;` — `~`
                // introduces a destructor that runs when the field is
                // reclaimed. It may be a block (`~ { … }`), carry a guard
                // (`~ if (onHeap) delete _;`), or be a bare expression. N12:
                // kept as a statement, leaving the field's `;` in place.
                let dtor = self.field_dtor();
                // Multiple declarators: `int a, b = 2, c;` — every name is a
                // field of the same type/modifiers (N6); the extras are queued
                // for the member loop.
                let mut extras = Vec::new();
                while self.eat(TokenKind::Comma) {
                    if !self.at(TokenKind::Ident) {
                        break;
                    }
                    let elo = self.cur().span.lo;
                    let ename = self.bump().span;
                    let was = std::mem::replace(&mut self.in_field_init, true);
                    let einit = if self.eat(TokenKind::Assign) { Some(self.expr()) } else { None };
                    self.in_field_init = was;
                    let edtor = self.field_dtor();
                    extras.push(Member::Field {
                        span: self.finish(elo),
                        attributes: attributes.clone(),
                        modifiers: modifiers.clone(),
                        ty: ty.clone(),
                        name: ename,
                        init: einit,
                        is_using,
                        is_event: false,
                        dtor: edtor,
                    });
                }
                self.extra_members.extend(extras);
                // N40: `~ { … }` may end the field by itself.
                let closed = matches!(dtor.as_deref(), Some(Stmt::Block { .. })) && self.toks[self.pos - 1].kind == TokenKind::RBrace;
                if !self.eat(TokenKind::Semicolon) && !closed {
                    self.error("expected `;` after field");
                }
                Member::Field {
                    span: self.finish(lo),
                    attributes,
                    modifiers,
                    ty,
                    name,
                    init,
                    is_using,
                    is_event: false,
                    dtor,
                }
            }
        }
    }

    fn type_alias_member(
        &mut self,
        lo: u32,
        attributes: Vec<Attribute>,
        modifiers: Vec<(Modifier, Span)>,
    ) -> Member {
        self.bump(); // typealias
        let name = if self.at(TokenKind::Ident) {
            self.bump().span
        } else {
            self.error("expected typealias name");
            self.cur().span
        };
        let generic_params = if self.at(TokenKind::Lt) {
            self.generic_params()
        } else {
            Vec::new()
        };
        self.expect(TokenKind::Assign, "`=` after typealias name");
        let target = self.ty();
        self.expect(TokenKind::Semicolon, "`;` after typealias");
        Member::TypeAlias {
            span: self.finish(lo),
            attributes,
            modifiers,
            name,
            generic_params,
            target,
        }
    }

    fn enum_case(&mut self, lo: u32, attributes: Vec<Attribute>) -> Member {
        if self.at_kw(Keyword::Case) {
            self.bump();
        }
        let name = if self.at(TokenKind::Ident) {
            self.bump().span
        } else {
            self.error("expected case name");
            self.cur().span
        };
        let payload = if self.at(TokenKind::LParen) {
            self.params()
        } else {
            Vec::new()
        };
        let value = if self.eat(TokenKind::Assign) {
            Some(self.expr())
        } else {
            None
        };
        // Beef enum cases are terminated by `,`, `;`, or just the next `case`.
        // (N43: `case A(int a), B(int b);`: after a `,` a name is a case.)
        self.in_cases = self.eat(TokenKind::Comma);
        let _ = self.in_cases || self.eat(TokenKind::Semicolon);
        Member::EnumCase {
            span: self.finish(lo),
            attributes,
            name,
            payload,
            value,
        }
    }

    fn method_body(&mut self) -> MethodBody {
        // Trailing method modifiers appear between the signature and the
        // body: `bool MoveNext() mut { … }`, `... mut;`.
        while matches!(
            self.kind(),
            TokenKind::Keyword(Keyword::Mut) | TokenKind::Keyword(Keyword::ReadOnly)
        ) {
            let t = self.bump();
            if t.kind == TokenKind::Keyword(Keyword::Mut) {
                self.saw_trailing_mut = Some(t.span);
            }
        }
        if self.at(TokenKind::LBrace) {
            return MethodBody::Block(self.block());
        }
        if self.eat(TokenKind::FatArrow) {
            let e = self.expr();
            self.expect(TokenKind::Semicolon, "`;` after expression-bodied member");
            return MethodBody::Expr(e);
        }
        self.expect(
            TokenKind::Semicolon,
            "`;` or `{ … }` or `=> expr;` for method body",
        );
        MethodBody::None
    }

    fn bracketed_params(&mut self) -> Vec<Param> {
        self.expect(TokenKind::LBracket, "`[`");
        let mut params = Vec::new();
        while !self.at(TokenKind::RBracket) && !self.at(TokenKind::Eof) {
            let before = self.pos;
            params.push(self.param());
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                break;
            }
        }
        self.expect(TokenKind::RBracket, "`]`");
        params
    }

    fn params(&mut self) -> Vec<Param> {
        self.expect(TokenKind::LParen, "`(`");
        let mut params = Vec::new();
        while !self.at(TokenKind::RParen) && !self.at(TokenKind::Eof) {
            let before = self.pos;
            params.push(self.param());
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                break;
            }
        }
        self.expect(TokenKind::RParen, "`)`");
        params
    }

    fn param(&mut self) -> Param {
        let lo = self.start();
        // C-style varargs marker `...` in a parameter list.
        if self.at(TokenKind::DotDotDot) {
            let s = self.bump().span;
            return Param {
                span: s,
                attributes: Vec::new(),
                modifier: None,
                ty: Type::Var(s),
                name: None,
                default: None,
            };
        }
        let attributes = self.attributes();
        // A param can carry several modifiers, e.g. `this ref StructA`.
        // We keep the first for the AST and consume the rest.
        let mut modifier = self.peek_param_modifier().map(|m| {
            let span = self.cur().span;
            self.bump();
            (m, span)
        });
        // N11: `this ref T` keeps both (the receiver is passed by reference).
        // N13: so does `this in T` (a read-only reference, as upstream).
        if let Some((ParamModifier::This, sp)) = modifier
            && matches!(self.peek_param_modifier(), Some(ParamModifier::Ref | ParamModifier::In))
        {
            self.bump();
            modifier = Some((ParamModifier::ThisRef, sp));
        }
        while self.peek_param_modifier().is_some()
            || matches!(
                self.kind(),
                TokenKind::Keyword(Keyword::ReadOnly) | TokenKind::Keyword(Keyword::Const)
            )
        {
            self.bump();
        }
        let ty = self.ty();
        // The name may be `this` (the explicit instance parameter of a
        // function/delegate type or extension method: `StructB this`).
        let name = if self.at(TokenKind::Ident) || self.at_kw(Keyword::This) {
            Some(self.bump().span)
        } else {
            self.keyword_as_name("a parameter name", &[TokenKind::Comma, TokenKind::RParen, TokenKind::Assign])
        };
        let default = if self.eat(TokenKind::Assign) {
            Some(self.expr())
        } else {
            None
        };
        Param {
            span: self.finish(lo),
            attributes,
            modifier,
            ty,
            name,
            default,
        }
    }

    fn peek_param_modifier(&self) -> Option<ParamModifier> {
        let TokenKind::Keyword(k) = self.kind() else {
            return None;
        };
        Some(match k {
            Keyword::Ref => ParamModifier::Ref,
            Keyword::Out => ParamModifier::Out,
            Keyword::Mut => ParamModifier::Mut,
            Keyword::Params => ParamModifier::Params,
            Keyword::In => ParamModifier::In,
            Keyword::This => ParamModifier::This,
            _ => return None,
        })
    }

    /// The `mut` of `int P mut => …;`.
    fn mut_before_arrow(&mut self) -> Option<(Modifier, Span)> {
        (self.at_kw(Keyword::Mut) && self.nth_kind(1) == TokenKind::FatArrow).then(|| (Modifier::Mut, self.bump().span))
    }

    fn accessor(&mut self) -> Accessor {
        let lo = self.start();
        let attributes = self.attributes();
        let mut modifiers = self.modifiers();
        let kind = if self.eat_ident_text("get") {
            AccessorKind::Get
        } else if self.eat_ident_text("set") {
            AccessorKind::Set
        } else {
            self.error("expected `get` or `set`");
            self.bump();
            return Accessor {
                span: self.finish(lo),
                attributes,
                modifiers,
                kind: AccessorKind::Get,
                body: MethodBody::None,
            };
        };
        // Trailing modifiers after `get`/`set`, e.g. `get mut { … }`.
        modifiers.extend(self.modifiers());
        let body = self.method_body();
        Accessor {
            span: self.finish(lo),
            attributes,
            modifiers,
            kind,
            body,
        }
    }

    // ── recovery ────────────────────────────────────────────────────────

    /// Skip to the next plausible item boundary on a top-level error: a
    /// `;` (consume it) or `}` (leave it) at depth 0.
    fn skip_to_item_boundary(&mut self) {
        let mut depth = 0i32;
        while !self.at(TokenKind::Eof) {
            match self.kind() {
                TokenKind::LBrace => {
                    depth += 1;
                    self.bump();
                }
                TokenKind::RBrace => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                    self.bump();
                }
                TokenKind::Semicolon if depth == 0 => {
                    self.bump();
                    return;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// Skip to the next plausible member boundary inside a type body:
    /// `;` (consume) or `}` (leave) at depth 0.
    fn skip_to_member_boundary(&mut self) {
        self.skip_to_item_boundary();
    }

    /// Parse an interpolated-string token (`$"…{expr}…"`) into an
    /// [`Expr::Interp`]: alternating literal runs and `{ expr }` holes. The
    /// lexer captured the whole thing as one token; here we split the body and
    /// sub-parse each hole's source slice (with spans kept absolute, so sema can
    /// read identifiers via `span.text(src)`). `{{`/`}}` are literal braces.
    fn parse_interp(&mut self, span: Span) -> Expr {
        let raw = span.text(self.src);
        let bytes = raw.as_bytes();
        let base = span.lo as usize;

        // Skip the `$`/`@` prefix, then the opening quote run (1 or 3).
        let mut i = 0;
        while i < bytes.len() && (bytes[i] == b'$' || bytes[i] == b'@') {
            i += 1;
        }
        let verbatim = raw[..i].contains('@');
        let triple = bytes[i..].starts_with(b"\"\"\"");
        let qlen = if triple { 3 } else { 1 };
        i += qlen;
        let body_start = i;
        let body_end = bytes.len().saturating_sub(qlen).max(body_start);
        // N34: a `"""` literal's lines lose the closing delimiter's
        // indentation.
        let layout = if triple { newbf_lexer::text::multiline_layout(&raw[body_start..body_end]) } else { None };
        let (body_start, body_end, header) = match layout {
            Some((r, h)) => (body_start + r.start, body_start + r.end, h),
            None => (body_start, body_end, ""),
        };
        let line_start = |at: usize| at + newbf_lexer::text::indent_len(&raw[at..body_end], header);

        let mut parts: Vec<InterpPart> = Vec::new();
        let mut lit = String::new();
        i = line_start(body_start);
        while i < body_end {
            let c = bytes[i];
            match c {
                b'\n' if !header.is_empty() => {
                    lit.push('\n');
                    i = line_start(i + 1);
                }
                b'{' if i + 1 < body_end && bytes[i + 1] == b'{' => {
                    lit.push('{');
                    i += 2;
                }
                b'}' if i + 1 < body_end && bytes[i + 1] == b'}' => {
                    lit.push('}');
                    i += 2;
                }
                b'{' => {
                    // A hole: scan to its matching `}` (brace-balanced, skipping
                    // nested string literals so `{f("}")}` isn't cut short).
                    let hole_start = i + 1;
                    let mut depth = 1u32;
                    let mut j = hole_start;
                    while j < body_end && depth > 0 {
                        match bytes[j] {
                            b'{' => depth += 1,
                            b'}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            b'"' => {
                                j += 1;
                                while j < body_end {
                                    match bytes[j] {
                                        b'\\' => j += 2,
                                        b'"' => break,
                                        _ => j += 1,
                                    }
                                }
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    if !lit.is_empty() {
                        parts.push(InterpPart::Lit(std::mem::take(&mut lit)));
                    }
                    let hole_text = &raw[hole_start..j.min(body_end)];
                    let abs = (base + hole_start) as u32;
                    let e = self.parse_interp_hole(abs, hole_text);
                    parts.push(InterpPart::Hole(Box::new(e)));
                    i = j + 1; // skip past the closing `}`
                }
                b'\\' if !verbatim && i + 1 < body_end => {
                    // Unknown escape: keep the char after the backslash.
                    let (decoded, n) = newbf_lexer::text::escape_char(&raw[i + 1..]).unwrap_or_else(|| {
                        let c = raw[i + 1..].chars().next().unwrap_or('\\');
                        (c, c.len_utf8())
                    });
                    lit.push(decoded);
                    i += 1 + n;
                }
                _ => {
                    // Advance by a whole UTF-8 char so multibyte text survives.
                    let ch = raw[i..].chars().next().unwrap_or('\u{FFFD}');
                    lit.push(ch);
                    i += ch.len_utf8();
                }
            }
        }
        if !lit.is_empty() {
            parts.push(InterpPart::Lit(lit));
        }
        Expr::Interp { span, parts }
    }

    /// Parse one interpolation hole's source slice into an expression. The slice
    /// is lexed standalone, then each token's span is shifted by `abs_start` (the
    /// hole's byte offset in the file) so the resulting `Expr` spans point into
    /// the original source — exactly what sema's `span.text(src)` expects.
    fn parse_interp_hole(&mut self, abs_start: u32, hole_text: &str) -> Expr {
        // Strip any Beef format specifier: at hole top level (outside
        // parens/brackets and string/char literals) a `:` introduces a format
        // string and a `,` an alignment — neither is part of the expression. A
        // conditional therefore must be parenthesized (`{(c ? a : b)}`), exactly
        // as Beef/C# require, so the top-level `:` is unambiguously the spec.
        let expr_len = interp_expr_len(hole_text);
        let hole_text = &hole_text[..expr_len];
        let toks: Vec<Token> = lex(hole_text, self.file)
            .into_iter()
            .filter(|t| !t.kind.is_trivia())
            .map(|mut t| {
                t.span.lo += abs_start;
                t.span.hi += abs_start;
                t
            })
            .collect();
        let mut sub = Parser {
            src: self.src,
            toks,
            file: self.file,
            pos: 0,
            diagnostics: Vec::new(),
            splits: Vec::new(),
            suppress_init: false,
            extra_members: Vec::new(),
            hoisted_items: Vec::new(),
            generic_stack: Vec::new(),
            owner_stack: Vec::new(),
            primary_params: None,
            in_field_init: false,
            after_is: false,
            in_const_arg: false,
            saw_trailing_mut: None,
            in_cases: false,
            trivia: Vec::new(),
        };
        let e = sub.expr();
        if !sub.at(TokenKind::Eof) {
            sub.error("trailing tokens in interpolation hole");
        }
        self.diagnostics.extend(sub.diagnostics);
        e
    }
}

/// The byte length of the *expression* part of an interpolation hole — i.e. up
/// to the first top-level `:` (format string) or `,` (alignment), skipping
/// nested `()`/`[]`/`{}` and string/char literals. The whole hole when neither
/// appears.
///
/// A top-level `:` is a format separator only when no ternary `?` is pending —
/// Beef allows an unparenthesized conditional in a hole (`{c ? a : b}`), whose
/// `:` belongs to the ternary, not a format spec. We track pending `?`,
/// ignoring `?.` (null-conditional) and `??` (null-coalescing), which aren't
/// ternary openers.
fn interp_expr_len(hole: &str) -> usize {
    let b = hole.as_bytes();
    let mut depth = 0i32;
    let mut pending_q = 0i32; // unmatched top-level ternary `?`
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'"' => {
                i += 1;
                while i < b.len() {
                    match b[i] {
                        b'\\' => i += 2,
                        b'"' => break,
                        _ => i += 1,
                    }
                }
            }
            b'\'' => {
                i += 1;
                while i < b.len() {
                    match b[i] {
                        b'\\' => i += 2,
                        b'\'' => break,
                        _ => i += 1,
                    }
                }
            }
            b'?' if depth == 0 => match b.get(i + 1) {
                Some(b'?') => i += 1,    // `??` — skip both bytes
                Some(b'.') => {}         // `?.` — not a ternary opener
                _ => pending_q += 1,
            },
            b':' if depth == 0 => {
                if pending_q > 0 {
                    pending_q -= 1; // ternary colon
                } else {
                    return i; // format separator
                }
            }
            // (N42: another begins the next of `Pair<K, V>.sCount`'s.)
            b',' if depth == 0 => {
                let rest = hole[i + 1..].trim_start();
                let rest = rest.strip_prefix(['-', '+']).unwrap_or(rest);
                let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                if after.len() < rest.len() && (after.trim().is_empty() || after.trim_start().starts_with(':')) {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// Parse a single type reference from `src`.
pub fn parse_type(src: &str, file: FileId) -> (Type, Vec<Diagnostic>) {
    let mut p = Parser::new(src, file);
    let t = p.ty();
    if !p.at(TokenKind::Eof) {
        p.error("trailing tokens after type");
    }
    (t, p.diagnostics)
}

/// Parse a whole .bf compilation unit from `src` (the parser phase
/// report behind `newbf-driver dump-ast`).
/// Split a parsed `IFace<Args>.Member` type path into the qualifying
/// interface type and the final member-name span. Returns `None` for a
/// single-segment path (shouldn't occur given the explicit-iface lookahead).
/// The qualifier keeps the full path span — it over-covers the member name
/// slightly, which is fine for diagnostics at this phase.
fn split_qualified_name(path: Type) -> Option<(Type, Span)> {
    if let Type::Path { span, mut segments } = path {
        if segments.len() < 2 {
            return None;
        }
        let last = segments.pop().unwrap();
        Some((Type::Path { span, segments }, last.name))
    } else {
        None
    }
}

pub fn parse_file(src: &str, file: FileId) -> (CompUnit, Vec<Diagnostic>) {
    let mut p = Parser::new(src, file);
    let unit = p.comp_unit();
    (unit, in_order(p.diagnostics))
}

/// (What is wrong with the directives is found before the rest.)
fn in_order(mut all: Vec<Diagnostic>) -> Vec<Diagnostic> {
    all.sort_by_key(|d| d.span.lo);
    all
}

/// Parse a whole compilation unit, additionally returning the
/// **post-preprocess trivia stream** (whitespace, comments, and surviving
/// preprocessor directive lines, in source order). Intended for the IDE
/// source formatter, which walks the AST for structure and flushes trivia
/// from this side channel by position. The AST itself is identical to
/// [`parse_file`]'s — trivia is *not* attached to nodes.
///
/// Note: inactive `#if`/`#else` branches have their *code* dropped by the
/// preprocessor, but trivia (comments/whitespace) inside those branches is
/// still present in this stream; the formatter should bound trivia flushing
/// to the span of the node it precedes.
pub fn parse_file_with_trivia(src: &str, file: FileId) -> (CompUnit, Vec<Token>, Vec<Diagnostic>) {
    let mut p = Parser::new_with_trivia(src, file);
    let unit = p.comp_unit();
    (unit, p.trivia, in_order(p.diagnostics))
}

/// Whether a call is in the chain `e`.
fn calls(e: &Expr) -> bool {
    match e {
        Expr::Call { .. } => true,
        Expr::Member { base, .. } | Expr::Index { base, .. } | Expr::Generic { base, .. } => calls(base),
        _ => false,
    }
}

/// Whether something is asked of what a call in the chain `e` gives.
fn asked(e: &Expr) -> bool {
    match e {
        Expr::Call { callee, .. } => calls(callee),
        Expr::Member { base, .. } | Expr::Index { base, .. } | Expr::Generic { base, .. } => calls(base),
        _ => false,
    }
}

/// `new C().F()`: the `new` is of `C()`.
fn made(e: Expr, all: Span, kw: PrefixKw, qualifier: Option<Span>) -> Expr {
    let from = |s: Span| Span { lo: all.lo, ..s };
    match e {
        Expr::Call { span, callee, args } if calls(&callee) => {
            Expr::Call { span: from(span), callee: Box::new(made(*callee, all, kw, qualifier)), args }
        }
        Expr::Member { span, base, name, conditional } if calls(&base) => {
            Expr::Member { span: from(span), base: Box::new(made(*base, all, kw, qualifier)), name, conditional }
        }
        Expr::Generic { span, base, args } if calls(&base) => {
            Expr::Generic { span: from(span), base: Box::new(made(*base, all, kw, qualifier)), args }
        }
        Expr::Index { span, base, args } if calls(&base) => {
            Expr::Index { span: from(span), base: Box::new(made(*base, all, kw, qualifier)), args }
        }
        e => Expr::Prefix { span: from(e.span()), kw, qualifier, operand: Box::new(e) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `typeof(T)` must RETAIN its type argument as `Expr::TypeOf { ty }`
    /// (RF-T0). Before RF-T0 the parser ate the keyword and discarded the
    /// type, yielding a bare `Expr::Ident`; reflection (RF-T4) lowers the
    /// retained type to the type's `Type` global, so the type must survive.
    #[test]
    fn typeof_retains_its_type() {
        let src = "typeof(Dog)";
        let (e, diags) = parse_expr(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        match e {
            Expr::TypeOf { ty, .. } => {
                assert_eq!(
                    ty.span().text(src),
                    "Dog",
                    "typeof must preserve the parsed type, not discard it"
                );
            }
            other => panic!("expected Expr::TypeOf, got {other:?}"),
        }
    }

    /// N20: `alignof`/`strideof` keep their type, as `sizeof` does.
    #[test]
    fn alignof_strideof_keep_their_type() {
        for (src, want) in [("alignof(Dog)", PrefixKw::Alignof), ("strideof(Dog)", PrefixKw::Strideof)] {
            let (e, diags) = parse_expr(src, FileId(0));
            assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
            assert!(
                matches!(e, Expr::SizeOf { kw, .. } if kw == want),
                "{src} should be a SizeOf of its kind, got {e:?}"
            );
        }
    }

    /// `[Reflect(.Fields)]` must retain the enum-flag identifier text so RF-T3's
    /// policy code can read it. Attributes already capture their args generically
    /// (`Attribute.args: Vec<Expr>`); a leading-dot flag parses as
    /// `Expr::DotIdent { name }`, so this confirms `.Fields` survives retrievably.
    #[test]
    fn reflect_attribute_captures_enum_flag_text() {
        let src = "[Reflect(.Fields)] class Marked { public int32 mX; }";
        let (unit, diags) = parse_file(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        let Item::Type(td) = &unit.items[0] else {
            panic!("expected a type declaration, got {:?}", unit.items[0]);
        };
        let attr = &td.attributes[0];
        assert_eq!(attr.name.span().text(src), "Reflect");
        assert_eq!(attr.args.len(), 1, "expected one attribute arg (.Fields)");
        match &attr.args[0] {
            Expr::DotIdent { name, .. } => {
                assert_eq!(
                    name.text(src),
                    "Fields",
                    "the `.Fields` enum-flag identifier must be retrievable"
                );
            }
            other => panic!("expected Expr::DotIdent for `.Fields`, got {other:?}"),
        }
    }

    /// `[AlwaysInclude]` (a flagless reflect-policy marker) is retained as an
    /// arg-less attribute whose name is retrievable for RF-T3.
    #[test]
    fn always_include_attribute_is_retained() {
        let src = "[AlwaysInclude] class Marked { public int32 mX; }";
        let (unit, diags) = parse_file(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        let Item::Type(td) = &unit.items[0] else {
            panic!("expected a type declaration, got {:?}", unit.items[0]);
        };
        let attr = &td.attributes[0];
        assert_eq!(attr.name.span().text(src), "AlwaysInclude");
        assert!(attr.args.is_empty(), "AlwaysInclude takes no args");
    }

    /// CB-T2: `[EmitGenerator]` — the comptime member-emission generator marker
    /// — must PARSE on a method and be RETRIEVABLE from that method's attribute
    /// list (CB-T3 finds emit generators by this marker). It rides the existing
    /// attribute grammar (no grammar change), exactly like `[Comptime]`. This
    /// confirms both that `[Comptime, EmitGenerator]` parses cleanly and that the
    /// `EmitGenerator` name is recoverable via `attr.name.span().text(src)` — the
    /// same retrieval `has_comptime_attr` uses in sema.
    #[test]
    fn emit_generator_attribute_is_retrievable_on_a_method() {
        let src = "\
class Vec2 {
    [Comptime, EmitGenerator]
    public static void Generate() { }
}";
        let (unit, diags) = parse_file(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        let Item::Type(td) = &unit.items[0] else {
            panic!("expected a type declaration, got {:?}", unit.items[0]);
        };
        let Some(Member::Method { attributes, .. }) = td.members.first() else {
            panic!("expected a method member, got {:?}", td.members.first());
        };
        // `[Comptime, EmitGenerator]` is one bracket → two attributes.
        let names: Vec<&str> = attributes
            .iter()
            .map(|a| a.name.span().text(src))
            .collect();
        assert!(
            names.contains(&"Comptime"),
            "Comptime must be retrievable, got {names:?}"
        );
        assert!(
            names.contains(&"EmitGenerator"),
            "EmitGenerator must be retrievable, got {names:?}"
        );
        // The marker is bare (no args) — CB-T3 keys off the name alone.
        let eg = attributes
            .iter()
            .find(|a| a.name.span().text(src) == "EmitGenerator")
            .unwrap();
        assert!(eg.args.is_empty(), "EmitGenerator takes no args");
    }

    /// MX-T1: a mixin invocation `Foo!(x)` parses to `Expr::MixinCall`
    /// (callee `Foo`, no `::`, no type args, one arg `x`) — NOT a plain
    /// `Expr::Call` (the `!` is preserved as the mixin-ness).
    #[test]
    fn mixin_call_basic_parses_to_mixin_call() {
        let src = "Foo!(x)";
        let (e, diags) = parse_expr(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        match e {
            Expr::MixinCall {
                callee,
                scope_qualifier,
                type_args,
                args,
                ..
            } => {
                assert!(
                    matches!(&*callee, Expr::Ident(s) if s.text(src) == "Foo"),
                    "callee must be the ident `Foo`, got {callee:?}"
                );
                assert!(!scope_qualifier, "no `::` in `Foo!(x)`");
                assert!(type_args.is_empty(), "no type args in `Foo!(x)`");
                assert_eq!(args.len(), 1, "exactly one arg");
                assert!(
                    matches!(&args[0], Expr::Ident(s) if s.text(src) == "x"),
                    "the single arg must be `x`, got {:?}",
                    args[0]
                );
            }
            other => panic!("expected Expr::MixinCall, got {other:?}"),
        }
    }

    /// MX-T1 (the FOURTH emit site): a generic mixin call `Foo!<T>(x)` parses to
    /// `Expr::MixinCall` with `type_args` populated (and the `(x)` consumed into
    /// `args`) — NOT the old `Expr::Generic`-wrapped form.
    #[test]
    fn generic_mixin_call_populates_type_args() {
        let src = "Foo!<T>(x)";
        let (e, diags) = parse_expr(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        match e {
            Expr::MixinCall {
                callee,
                type_args,
                args,
                ..
            } => {
                assert!(
                    matches!(&*callee, Expr::Ident(s) if s.text(src) == "Foo"),
                    "callee must be the ident `Foo`, got {callee:?}"
                );
                assert_eq!(type_args.len(), 1, "one type arg `T`");
                assert_eq!(
                    type_args[0].span().text(src),
                    "T",
                    "the type arg must be `T`"
                );
                assert_eq!(args.len(), 1, "the `(x)` must be captured as one arg");
                assert!(
                    matches!(&args[0], Expr::Ident(s) if s.text(src) == "x"),
                    "the single arg must be `x`, got {:?}",
                    args[0]
                );
            }
            other => panic!("expected Expr::MixinCall with type_args, got {other:?}"),
        }
    }

    /// MX-T1: the `Name!::(args)` scope-qualified form sets `scope_qualifier`.
    #[test]
    fn scope_qualified_mixin_call_sets_flag() {
        let src = "Foo!::(x)";
        let (e, diags) = parse_expr(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        match e {
            Expr::MixinCall {
                scope_qualifier,
                args,
                ..
            } => {
                assert!(scope_qualifier, "`::` must set scope_qualifier");
                assert_eq!(args.len(), 1);
            }
            other => panic!("expected Expr::MixinCall, got {other:?}"),
        }
    }

    /// N8: a keyword used as a parameter / field name (`bool append`) is ONE
    /// diagnostic naming the keyword — and the rest of the type's members still
    /// parse (it used to cascade and drop every later member).
    #[test]
    fn keyword_as_name_is_one_diagnostic_and_keeps_later_members() {
        let src = "class C {\n\
                   \tvoid F(int32 a, bool append) { }\n\
                   \tint32 scope;\n\
                   \tvoid G() { }\n\
                   \tvoid H() { }\n\
                   }";
        let (unit, diags) = parse_file(src, FileId(0));
        assert_eq!(diags.len(), 2, "{diags:?}");
        assert!(diags[0].message.contains("`append` is a keyword"), "{diags:?}");
        assert!(diags[1].message.contains("`scope` is a keyword"), "{diags:?}");
        let Item::Type(td) = &unit.items[0] else {
            panic!("expected a type declaration");
        };
        let names: Vec<&str> = td
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Method { name, .. } | Member::Field { name, .. } => Some(name.text(src)),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["F", "scope", "G", "H"]);
    }

    /// MX-T1: a member `mixin` declaration parses to `Member::Mixin` (no longer a
    /// `Member::Method` with an `Error` return type).
    #[test]
    fn member_mixin_parses_to_member_mixin() {
        let src = "class C { static mixin M(int a, int b) { (a << 8) | b } }";
        let (unit, diags) = parse_file(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        let Item::Type(td) = &unit.items[0] else {
            panic!("expected a type declaration, got {:?}", unit.items[0]);
        };
        match &td.members[0] {
            Member::Mixin { name, params, .. } => {
                assert_eq!(name.text(src), "M", "the mixin's name");
                assert_eq!(params.len(), 2, "two params");
            }
            other => panic!("expected Member::Mixin, got {other:?}"),
        }
    }

    /// MX-T1: a local (statement-scope) `mixin` declaration parses to
    /// `Stmt::MixinDecl` (no longer a `Stmt::LocalFunction`).
    #[test]
    fn local_mixin_parses_to_stmt_mixin_decl() {
        let src = "class C { void F() { mixin Append(String s) { s.Append(\"B\"); } } }";
        let (unit, diags) = parse_file(src, FileId(0));
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
        let Item::Type(td) = &unit.items[0] else {
            panic!("expected a type declaration, got {:?}", unit.items[0]);
        };
        let Member::Method {
            body: MethodBody::Block(Stmt::Block { stmts, .. }),
            ..
        } = &td.members[0]
        else {
            panic!("expected a method with a block body, got {:?}", td.members[0]);
        };
        match &stmts[0] {
            Stmt::MixinDecl { name, params, .. } => {
                assert_eq!(name.text(src), "Append", "the local mixin's name");
                assert_eq!(params.len(), 1, "one param");
            }
            other => panic!("expected Stmt::MixinDecl, got {other:?}"),
        }
    }
}

/// N9: a bare name or a dotted path of names (`Add`, `Math.Sqrt`).
fn is_name_path(e: &Expr) -> bool {
    match e {
        Expr::Ident(_) => true,
        Expr::Member { base, conditional: false, .. } => is_name_path(base),
        _ => false,
    }
}

/// N15: a primary constructor `struct S : this(int a, int b)` declares a
/// public field per parameter and a constructor assigning them.
fn primary_ctor_members(params: Vec<Param>, at: Span, src: &str) -> Vec<Member> {
    let mut out = Vec::new();
    let mut stmts = Vec::new();
    for p in &params {
        let Some(name) = p.name else { continue };
        out.push(Member::Field {
            span: p.span,
            attributes: Vec::new(),
            modifiers: {
                // N45: `this(readonly int a)`.
                let before = src.get(p.span.lo as usize..p.ty.span().lo as usize).unwrap_or("");
                let keeps = before.split_whitespace().any(|w| w == "readonly");
                std::iter::once(Modifier::Public).chain(keeps.then_some(Modifier::ReadOnly)).map(|m| (m, p.span)).collect()
            },
            ty: p.ty.clone(),
            name,
            init: None,
            is_using: false,
            is_event: false,
            dtor: None,
        });
        stmts.push(Stmt::Expr {
            span: p.span,
            expr: Expr::Assign {
                span: p.span,
                op: AssignOp::Assign,
                target: Box::new(Expr::Member {
                    span: p.span,
                    base: Box::new(Expr::This(p.span)),
                    name,
                    conditional: false,
                }),
                value: Box::new(Expr::Ident(name)),
            },
        });
    }
    let span = params.first().map(|p| p.span).unwrap_or(at);
    out.push(Member::Constructor {
        span,
        attributes: Vec::new(),
        modifiers: vec![(Modifier::Public, span)],
        generic_params: Vec::new(),
        params,
        constraints: Vec::new(),
        chain: None,
        body: MethodBody::Block(Stmt::Block { span, stmts }),
    });
    out
}
