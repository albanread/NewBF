// expect: 0
// N40: ordinary programs that the checks must take.
using System.Collections;
using System;

namespace P1
{
	// enums with payloads, methods, matching in depth; nullable
	enum Tree { case Leaf(int v); case Node(int l, int r); case Empty;
		public int Sum { get { switch (this) { case .Leaf(let v): return v; case .Node(let l, let r): return l + r; case .Empty: return 0; } } }
		public bool IsLeaf => this case .Leaf; }
	enum Msg { case Quit; case Move(int x, int y); case Write(StringView s); case Color(uint8 r, uint8 g, uint8 b); }
	enum Dir { North, East, South, West; public Dir Right => (Dir)(((int)this + 1) % 4); public static Dir Start => .South; }
	class Program
	{
		static int Handle(Msg m)
		{
			switch (m)
			{
			case .Quit: return -1;
			case .Move(0, let y): return y;
			case .Move(let x, ?) when x > 100: return 100;
			case .Move(let x, let y): return x * y;
			case .Write("hi"): return 1000;
			case .Write(let s): return s.Length;
			case .Color(let r, let g, let b): return (int)r + g + b;
			}
		}
		static int? Parse(StringView s) { if (s.IsEmpty) return null; if (int.Parse(s) case .Ok(let v)) return v; return null; }
		public static int RunAll()
		{
			if (Handle(.Quit) != -1 || Handle(.Move(0, 9)) != 9 || Handle(.Move(200, 1)) != 100 || Handle(.Move(3, 4)) != 12) return 1;
			if (Handle(.Write("hi")) != 1000 || Handle(.Write("hey")) != 3 || Handle(.Color(200, 100, 50)) != 350) return 2;
			Tree t = .Node(3, 4); if (t.Sum != 7 || t.IsLeaf || Tree.Leaf(2).Sum != 2 || Tree.Empty.Sum != 0) return 3;
			if (t case .Node(let l, var r)) { r += l; if (r != 7) return 4; } else return 5;
			if (t case .Node(3, let e) && e == 4) {} else return 6;
			if (t not case .Leaf) t = .Leaf(1); if (!t.IsLeaf || t != .Leaf(1) || t == .Leaf(2)) return 7;
			if (Dir.North.Right != .East || Dir.West.Right != .North || Dir.Start.Right != .West) return 8;
			int? a = Parse("12"), b = Parse(""), c = Parse("x");
			if (a != 12 || b != null || c.HasValue || a.GetValueOrDefault() != 12) return 9;
			if ((b ?? 3) != 3 || (a ?? 3) != 12) return 10;
			if (let v = Parse("5")) { if (v != 5) return 11; } else return 12;
			a = null; a ??= 4; if (a.Value != 4) return 13;
			a += 2; if (a != 6) return 14;
			let s = scope String(); t.ToString(s); if (s != "Leaf(1)") { Console.WriteLine(s); return 15; }
			Msg m = .Move(1, 2); if (m case .Move(let mx, ?)) { if (mx != 1) return 16; }
			return 0;
		}
	}
}

namespace P2
{
	// a small program: a tokenizer and an evaluator
	enum Tok { case Num(double v); case Op(char8 c); case LParen; case RParen; case End; }
	class Lexer
	{
		StringView mText; int mAt; public Tok mTok;
		public this(StringView t) { mText = t; Next().IgnoreError(); }
		public Result<void> Next()
		{
			while (mAt < mText.Length && mText[mAt].IsWhiteSpace) mAt++;
			if (mAt >= mText.Length) { mTok = .End; return .Ok; }
			char8 c = mText[mAt];
			if (c.IsDigit || c == '.')
			{
				int start = mAt;
				while (mAt < mText.Length && (mText[mAt].IsDigit || mText[mAt] == '.')) mAt++;
				mTok = .Num(Try!(double.Parse(mText.Substring(start, mAt - start))));
				return .Ok;
			}
			mAt++;
			switch (c)
			{
			case '(': mTok = .LParen;
			case ')': mTok = .RParen;
			case '+', '-', '*', '/': mTok = .Op(c);
			default: return .Err;
			}
			return .Ok;
		}
	}
	class Parser
	{
		Lexer mLex ~ delete _;
		public this(StringView s) { mLex = new .(s); }
		static int Prec(char8 c) => (c == '+' || c == '-') ? 1 : 2;
		public Result<double> Expr(int min = 0)
		{
			double left = Try!(Atom());
			while (mLex.mTok case .Op(let op) && Prec(op) > min)
			{
				Try!(mLex.Next());
				double right = Try!(Expr(Prec(op)));
				switch (op) { case '+': left += right; case '-': left -= right; case '*': left *= right; case '/': if (right == 0) return .Err; left /= right; }
			}
			return left;
		}
		Result<double> Atom()
		{
			switch (mLex.mTok)
			{
			case .Num(let v): Try!(mLex.Next()); return v;
			case .Op('-'): Try!(mLex.Next()); return -Try!(Atom());
			case .LParen:
				Try!(mLex.Next());
				let v = Try!(Expr());
				if (mLex.mTok not case .RParen) return .Err;
				Try!(mLex.Next());
				return v;
			default: return .Err;
			}
		}
	}
	class Program
	{
		static double Calc(StringView s) { let p = scope Parser(s); switch (p.Expr()) { case .Ok(let v): return v; case .Err: return -999; } }
		public static int RunAll()
		{
			if (Calc("1 + 2 * 3") != 7) return 1;
			if (Calc("(1 + 2) * -3") != -9) return 2;
			if (Calc("10 / 4 - .5") != 2) return 3;
			if (Calc("1 / 0") != -999 || Calc("(1") != -999 || Calc("") != -999) return 4;
			return 0;
		}
	}
}

namespace P3
{
	// definite assignment in all its ordinary shapes
	struct P { public int x; public int y; }
	class Program
	{
		static bool Try(int n, out int v) { v = n * 2; return n > 0; }
		static int A(bool c) { int v; if (c) v = 1; else return 0; return v; }
		static int B(int n) { var n; int v; while (true) { if (n > 5) { v = n; break; } n++; } return v; }
		static int C(int n) { var n; int v; for (;;) { v = n; if (v > 2) break; n++; } return v; }
		static int D(int n) { int v; switch (n) { case 0: v = 1; case 1: return 5; default: Runtime.FatalError(); } return v; }
		static int E(bool c) { P p; p.x = 1; p.y = c ? 2 : 3; return p.x + p.y; }
		static int F(int n) { int v; if (Try(n, out v) && v > 2) return v; return -v; }
		static int G(int n) { if (!Try(n, let v)) return 0; return v; }
		static int H(int n) { int a, b; a = b = n; return a + b; }
		static int I(bool c) { int v; if (c && Try(3, out v)) return v; return 9; }
		static int J(bool c) { int v; if (!c || !Try(3, out v)) return 9; return v; }
		static int K(int n) { int v; do { if (n == 1) { v = 4; break; } v = 6; } return v; }
		static int L(int n) { String s; if (n > 0) s = new .("a"); else s = new .("bb"); defer { delete s; } return s.Length; }
		static int M(Result<int> r) { int v; switch (r) { case .Ok(out v): case .Err: v = -1; } return v; }
		static void N(int n, out P p) { if (n == 0) { p = default; return; } p = .(); p.x = n; }
		static void O(out int a, out int b) { a = 1; b = a + 1; a += b; }
		static int Q(int n) { int t = 0; for (int i = 0; i < n; i++) { int sq; if (i % 2 == 0) sq = i; else { sq = i * i; } t += sq; } return t; }
		static int R(int n) { var n; int v; repeat { v = n--; } while (v > 3); return v; }
		static int S(bool a, bool b) { int v; if (a) { if (b) v = 1; else v = 2; } else if (b) { v = 3; } else { v = 4; } return v; }
		static int T(int n) { int[4] arr; arr = .(1, 2, 3, n); int[2] z = ?; z[0] = 5; z[1] = arr[3]; return z[0] + z[1]; }
		static int U(int n) { int v; delegate int(int) f = scope (k) => { int w; if (k > 0) w = k; else w = 0; return w; }; v = f(n); return v; }
		static int V(int? n) { int v; if (n.HasValue) v = n.Value; else v = 0; return n == null ? v : v + 1; }
		static int W(int n) { int v = ?; if (n > 0) v = n; else v = 1; return v; }
		public static int RunAll()
		{
			if (A(true) != 1 || A(false) != 0 || B(3) != 6 || C(0) != 3 || D(0) != 1 || D(1) != 5) return 1;
			if (E(true) != 3 || F(2) != 4 || F(0) != 0 || G(4) != 8 || G(-1) != 0 || H(3) != 6) return 2;
			if (I(true) != 6 || I(false) != 9 || J(true) != 6 || K(1) != 4 || K(0) != 6 || L(0) != 2) return 3;
			if (M(.Ok(3)) != 3 || M(.Err) != -1) return 4;
			N(0, let p0); P p1; N(5, out p1); if (p0.x != 0 || p1.x != 5) return 5;
			O(var a, var b); if (a != 3 || b != 2) return 6;
			if (Q(5) != 0 + 1 + 2 + 9 + 4 || R(6) != 3 || S(true, false) != 2 || S(false, false) != 4) return 7;
			if (T(9) != 14 || U(4) != 4 || V(3) != 4 || V(null) != 0 || W(0) != 1) return 8;
			return 0;
		}
	}
}

namespace P4
{
	// delegates, functions, events, lambdas with captures, local functions, method references
	delegate int Bin(int a, int b);
	function int Un(int a);
	class Button { public Event<delegate void(Button, int)> mOn ~ _.Dispose(); public int mHits; public void Press(int n) { mHits++; mOn(this, n); } }
	class Counter { public int mN; public void Hit(Button b, int n) { mN += n; } public int Add(int a, int b) => a + b + mN; public static int Neg(int a) => -a; }
	class Program
	{
		static int Apply(Bin f, int a, int b) => f(a, b);
		static int Run(Un f, int n) => f(n);
		static int Each(List<int> l, delegate bool(int) keep) { int s = 0; for (let v in l) if (keep(v)) s += v; return s; }
		static delegate int(int) Adder(int k) => new (n) => n + k;
		public static int RunAll()
		{
			if (Apply(scope (a, b) => a * b, 3, 4) != 12) return 1;
			let c = scope Counter() { mN = 10 };
			if (Apply(scope => c.Add, 1, 2) != 13 || Run(=> Counter.Neg, 5) != -5) return 2;
			Bin b = scope (x, y) => { if (x > y) return x; return y; }; if (b(2, 9) != 9 || Apply(b, 7, 3) != 7) return 3;
			int seen = 0; let bt = scope Button();
			bt.mOn.Add(new => c.Hit); bt.mOn.Add(new [&] (s, n) => { seen += n * s.mHits; });
			bt.Press(1); bt.Press(2); if (c.mN != 13 || seen != 5) return 4;
			let l = scope List<int>() { 1, 2, 3, 4, 5 }; int lim = 2;
			if (Each(l, scope (v) => v > lim) != 12 || Each(l, scope [&] (v) => { lim = 0; return v % 2 == 0; }) != 6 || lim != 0) return 5;
			let ad = Adder(7); defer delete ad; if (ad(1) != 8) return 6;
			int Local(int n) { return n <= 1 ? 1 : n * Local(n - 1); } if (Local(5) != 120) return 7;
			function int(int, int) fp = (p, q) => p - q; if (fp(9, 4) != 5) return 8;
			Un[2] tab = .(=> Counter.Neg, (n) => n + 1); int t = 0; for (let f in tab) t += f(3); if (t != 1) return 9;
			l.Sort(scope (p, q) => q <=> p); if (l[0] != 5 || l.Back != 1) return 10;
			delegate void() act = scope [&] () => { seen = 77; }; act(); if (seen != 77) return 11;
			Bin none = null; if (none != null || none?.Invoke(1, 2) != null) return 12;
			return 0;
		}
	}
}

namespace P5
{
	// strings, formatting, views, characters, parsing; collections used in the ordinary ways
	class Program
	{
		static void Title(StringView s, String o) { bool up = true; for (let c in s.DecodedChars) { o.Append(up ? c.ToUpper : c.ToLower); up = c == ' '; } }
		public static int RunAll()
		{
			let s = scope String("Hello"); s.Append(' ', 1); s.Append('w'); s.Append("orld"); s += "!"; if (s != "Hello world!") return 1;
			if (s.IndexOf('w') != 6 || s.IndexOf("zz") != -1 || !s.StartsWith("Hell") || !s.EndsWith('!')) return 2;
			StringView v = s; v.RemoveFromStart(6); v.RemoveFromEnd(1); if (v != "world" || v.Length != 5) return 3;
			StringView w = s.Substring(0, 5); StringView z = s[6...]; StringView y = s[...4]; if (w != "Hello" || z != "world!" || y != w) return 4;
			let t = scope String(); Title("the big dog", t); if (t != "The Big Dog") return 5;
			let f = scope String(); f.AppendF("{0:D3}|{1:0.00}|{2}|{0:X}", 42, 1.5, true); if (f != "042|1.50|True|2A") { Console.WriteLine(f); return 6; }
			let i = scope $"{s.Length}-{w}-{(1 + 2)}"; if (i != "12-Hello-3") return 7;
			int n = 0; for (let part in "a,b,,c".Split(',')) { if (part.IsEmpty) continue; n += part[0] - 'a' + 1; } if (n != 6) return 8;
			if (int.Parse("x1") case .Ok) return 9;
			if (int32.Parse("-12").Value != -12 || double.Parse("2.5").Get() != 2.5 || (bool.Parse("true") case .Ok(false))) return 10;
			let d = scope Dictionary<String, List<int>>(); defer { for (let kv in d) { delete kv.key; delete kv.value; } }
			for (let k in StringView[?]("x", "y", "x")) { if (d.TryAdd(scope .(k), let kp, let vp)) { *kp = new .(k); *vp = new .(); } (*vp).Add(@k.Index); }
			if (d.Count != 2 || d["x"].Count != 2 || d["x"][1] != 2) return 11;
			let hs = scope HashSet<int>(); hs.Add(3); hs.Add(3); if (hs.Count != 1 || !hs.Contains(3) || hs.Contains(4)) return 12;
			let l = scope List<float>(); l.Add(1); l.Insert(0, 2.5f); l.RemoveAt(1); if (l.Count != 1 || l[0] != 2.5f || l.Contains(1)) return 13;
			char8[] cs = scope .('a', 'b'); if (StringView(cs.Ptr, 2) != "ab" || scope String(cs, 0, 1) != "a") return 14;
			let tr = scope String("  pad "); tr.Trim(); tr.PadLeft(5, '.'); if (tr != "..pad") return 15;
			if (String.Compare("a", "B", true) >= 0 || "abc" == "abd" || !"ABC".Equals("abc", .OrdinalIgnoreCase)) return 16;
			let jn = scope String(); jn.Join("+", "1", "2", "3"); if (jn != "1+2+3") return 17;
			return 0;
		}
	}
}

namespace P6
{
	// properties of every shape, readonly, const, static, ref returns, indexers with two names, object initialisers
	class Opt
	{
		public int A { get; private set; } = 5;
		public int B { get; set; }
		public readonly int mR = 3;
		public int C => A + B;
		public int D { get { return mD; } protected set { mD = Math.Max(0, value); } }
		int mD;
		public static int Made { get; private set; }
		public String Name { get; } = new .("n") ~ delete _;
		public ref int Slot { get { return ref mSlots[1]; } }
		int[3] mSlots;
		public float Half { set { B = (int)(value * 2); } }
		public int this[int i] { get { return mSlots[i]; } set { mSlots[i] = value; } }
		public this() { Made++; }
		public this(int a) : this() { A = a; mR = a; }
		public Opt SetD(int d) { D = d; return this; }
	}
	struct Cfg { public int mW = 80; public int mH = 25; public bool mOn; public int Area => mW * mH; public int Wide { get => mW; set mut => mW = value; } public void Grow() mut { mW++; mH++; } }
	class Program
	{
		static Opt sShared = new .(9) ~ delete _;
		static readonly int[] sTab = new int[](1, 2, 3) ~ delete _;
		const String cGreeting = "hi"; const float cHalf = 0.5f; const int cN = 4; static int[cN] sBuf;
		public static int RunAll()
		{
			let o = scope Opt() { B = 2 }; if (o.A != 5 || o.C != 7 || o.mR != 3 || o.Name != "n") return 1;
			o.Half = 4.5f; if (o.B != 9) return 2;
			o.Slot = 4; o.Slot += 2; o[2] = o[1] + 1; if (o[2] != 7 || o.Slot != 6) return 3;
			if (o.SetD(-3).D != 0 || o.SetD(8).D != 8) return 4;
			let q = scope Opt(1); if (q.A != 1 || q.mR != 1 || Opt.Made < 2) return 5;
			Cfg c = .(); if (c.Area != 2000) return 6;
			Cfg e = .() { mW = 2, mOn = true }; e.mH = 3; e.Wide *= 2; e.Grow(); if (e.mW != 5 || e.Area != 20 || !e.mOn) return 7;
			sShared.B++; sShared.B -= 3; if (sShared.B != -2 || sShared.C != 7) return 8;
			sBuf[cN - 1] = sTab[2]; int t = 0; for (let v in sBuf) t += v; if (t != 3 || sBuf.Count != cN) return 9;
			if (cGreeting.Length != 2 || cHalf * cN != 2) return 10;
			Cfg[] many = scope .[3]; many[1] = c; many[1].Grow(); if (many[1].mW != 81 || c.mW != 80 || many[0].mW != 0) return 11;
			Cfg* p = &many[1]; p.mW = 1; (*p).mH = 2; if (many[1].Area != 2) return 12;
			var copy = c; copy.mW = 0; if (c.mW != 80) return 13;
			return 0;
		}
	}
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		if (P4.Program.RunAll() != 0) { Console.WriteLine("P4: {}", P4.Program.RunAll()); return 4; }
		if (P5.Program.RunAll() != 0) { Console.WriteLine("P5: {}", P5.Program.RunAll()); return 5; }
		if (P6.Program.RunAll() != 0) { Console.WriteLine("P6: {}", P6.Program.RunAll()); return 6; }
		return 0;
	}
}
