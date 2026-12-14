// expect: 0
// N40: ordinary programs that the checks must take.
using System.Collections;
using System.Diagnostics;
using System;

namespace P1
{
	// a tokenizer and a recursive parser
	class Lexer
	{
		public enum Kind { case Num(double v); case Op(char8 c); case Name(StringView s); case End; }
		StringView mText; int mPos; public Kind mTok;
		public this(StringView text) { mText = text; Next(); }
		char8 Peek => mPos < mText.Length ? mText[mPos] : '\0';
		public void Next()
		{
			while (Peek.IsWhiteSpace) mPos++;
			let c = Peek;
			if (c == 0) { mTok = .End; return; }
			let start = mPos;
			if (c.IsDigit || c == '.')
			{
				repeat { mPos++; } while (Peek.IsDigit || Peek == '.');
				switch (double.Parse(mText.Substring(start, mPos - start)))
				{
				case .Ok(let v): mTok = .Num(v);
				case .Err: mTok = .Num(0);
				}
			}
			else if (c.IsLetter || c == '_')
			{
				while (Peek.IsLetterOrDigit || Peek == '_') mPos++;
				mTok = .Name(mText[start..<mPos]);
			}
			else { mPos++; mTok = .Op(c); }
		}
		public bool Take(char8 op) { if (mTok case .Op(let c) && c == op) { Next(); return true; } return false; }
	}
	class Parser
	{
		Lexer mLex; Dictionary<StringView, double> mVars = new .() ~ delete _;
		public int mErrors;
		public this(Lexer lex) { mLex = lex; mVars["pi"] = 3; mVars["x"] = 10; }
		public double Sum() { var v = Product(); while (true) { if (mLex.Take('+')) v += Product(); else if (mLex.Take('-')) v -= Product(); else break; } return v; }
		double Product() { var v = Atom(); repeat { if (mLex.Take('*')) v *= Atom(); else if (mLex.Take('/')) { let d = Atom(); if (d == 0) { mErrors++; continue; } v /= d; } else return v; } while (true); }
		double Atom()
		{
			if (mLex.Take('-')) return -Atom();
			if (mLex.Take('(')) { defer { if (!mLex.Take(')')) mErrors++; } return Sum(); }
			switch (mLex.mTok)
			{
			case .Num(let v): mLex.Next(); return v;
			case .Name(let n): mLex.Next(); if (mVars.TryGetValue(n, let v)) return v; mErrors++; return 0;
			case .Op, .End: mErrors++; mLex.Next(); return 0;
			}
		}
	}
	class Program
	{
		static double Eval(StringView s, out int errors) { let p = scope Parser(scope Lexer(s)); let v = p.Sum(); errors = p.mErrors; return v; }
		public static int RunAll()
		{
			if (Eval("1 + 2 * 3", let e) != 7 || e != 0) return 1;
			if (Eval("-(4 - x) / 2.5", let e2) != 2.4 || e2 != 0) return 2;
			if (Eval("2 * (y + 1", var e3) != 2 || e3 != 2) return 3;
			return 0;
		}
	}
}

namespace P2
{
	// generic containers with constraints, indexers, enumerators, default values
	interface IShape { float Area { get; } void Scale(float by) mut; }
	struct Sq : IShape { public float mS; public this(float s) { mS = s; } public float Area => mS * mS; public void Scale(float by) mut { mS *= by; } }
	struct Circ : IShape, IHashable { public float mR; public float Area { get { return 3 * mR * mR; } } public void Scale(float by) mut { mR *= by; } public int GetHashCode() => (int)mR; }
	class Grid<T> where T : struct
	{
		T[] mData ~ delete _; int mW;
		public int Width => mW; public int Height => mData.Count / mW;
		public this(int w, int h, T fill = default) { mW = w; mData = new T[w * h]; for (var v in ref mData) v = fill; }
		public ref T this[int x, int y] { get { return ref mData[y * mW + x]; } }
		public T this[int i] { get { return mData[i]; } set { mData[i] = value; } }
		public Iter GetEnumerator() => .(this);
		public struct Iter : IEnumerator<(int x, int y, T v)>
		{
			Grid<T> mG; int mI = -1;
			public this(Grid<T> g) { mG = g; }
			public Result<(int x, int y, T v)> GetNext() mut { if (++mI >= mG.mData.Count) return .Err; return .Ok((mI % mG.mW, mI / mG.mW, mG.mData[mI])); }
		}
	}
	static class Geo
	{
		public static float Total<T>(Span<T> s) where T : IShape { float t = 0; for (let v in s) t += v.Area; return t; }
		public static void Grow<T>(ref T v, float by) where T : IShape { v.Scale(by); }
		public static T Biggest<T>(T a, T b) where T : IShape { return a.Area > b.Area ? a : b; }
	}
	class Program
	{
		public static int RunAll()
		{
			let g = scope Grid<int>(3, 2, 7); g[1, 1] = 5; g[2, 0] += 4; g[0] = 1;
			int n = 0; for (let (x, y, v) in g) n += x * 100 + y * 10 + v; if (n != 600 + 30 + 7 * 3 + 5 + 11 + 1) return 1;
			if (g.Width != 3 || g.Height != 2) return 2;
			Sq a = .(2); Sq b = .(3); Geo.Grow(ref a, 2); if (Geo.Total<Sq>(scope Sq[](a, b)) != 25 || Geo.Biggest(a, b).mS != 4) return 3;
			Circ c = .() { mR = 2 }; c.Scale(0.5f); IShape[2] all = .(scope box a, scope box c); float t = 0; for (let s in all) t += s.Area; if (t != 19) return 4;
			return 0;
		}
	}
}

namespace P3
{
	// numbers: literals into every size, shifts, mixed signs, conversions, chars
	class Program
	{
		const int8 cLow = -128; const uint8 cHigh = 255; const int64 cBig = 0x7FFF'FFFF'FFFF'FFFF; const uint cMask = 0xFFFFFFFFFFFFFFFF; const int cK = 1024 * 4; const float cHalf = 1 / 2f; static int16[] sTab = new .(1, -2, 0x7FFF) ~ delete _;
		static int8 I8(int8 v) => v; static uint16 U16(uint16 v) => v; static int64 I64(int64 v) => v; static float F(float v) => v; static double D(double v) => v;
		public static int RunAll()
		{
			int8 a = -128; uint8 b = 200; int16 c = 0x7FFF; uint16 d = 0xFFFF; int32 e = -2147483648; uint32 f = 0xFFFFFFFF; int64 g = 1L << 40; uint64 h = 0xFFFFFFFFFFFFFFFFUL; int i = b; uint j = d;
			if (a != cLow || b + 55 != cHigh || (int)c + 1 != 32768 || d != 65535 || e >= 0 || f < 1) return 1;
			i += a; i -= c; i <<= 2; i >>= 1; i ^= 0xFF; i &= ~1; i |= 4; j /= 3; j %= 1000; if (j != 845) return 2;
			b = (uint8)(b + 100); if (b != 44) return 3; b++; b += 10; b = (.)(b * 2); if (b != 110) return 4;
			if ((int)I8(5) + U16(6) + I64(7) != 18 || F(2) * D(3) != 6) return 5;
			char8 ch = 'a'; ch++; ch += 2; if (ch != 'd') return 6; int at = ch - 'a'; if (at != 3) return 7; char8 up = (char8)('A' + at); if (up != 'D') return 8; char8 dg = (.)('0' + 7); if (dg - '0' != 7) return 9;
			float q = 3; double r = q / 2; q *= 2.5f; r += 1; int t = (int)r; if (t != 2 || q != 7.5f || (int)(q + 0.5f) != 8) return 10;
			int32 w = (int32)g; int64 x = w + g; if (w != 0 || x != 1099511627776) return 11; uint32 hash = 5381; for (let k in "ab".RawChars) hash = ((hash << 5) + hash) ^ (uint32)k; if (hash != ((5381 * 33) ^ 97) * 33 ^ 98) return 12;
			if (h != uint64.MaxValue || (int64)int32.MaxValue + 1L != 2147483648 || cBig != int64.MaxValue || cMask != uint.MaxValue || cK / 1000 != 4 || cHalf != 0.5f) return 13;
			int cnt = 0; for (int32 k = 10; k > 0; k -= 3) cnt++; for (uint8 k < 5) cnt++; if (cnt != 9 || sTab[1] != -2 || sTab[2] != int16.MaxValue) return 14;
			bool big = a < 0 && b > 100 || false; if (!big || (big ? 1 : 2) != 1 || !(5 <=> 3 > 0)) return 15; var m = Math.Max(3, 4) + Math.Abs(-5) - Math.Min(2, 1); if (m != 8) return 16;
			char32 u = 'é'; if ((int)u != 0xE9) return 17; uint8[4] bytes = .(1, 2, 3, 0xFF); int32 sum = 0; for (let y in bytes) sum += y; if (sum != 261) return 18; return 0;
		}
	}
}

namespace P4
{
	// flow: definite assignment through every construct, early exits, labels, defer order
	class Program
	{
		static String sLog = new .() ~ delete _;
		static int Pick(int n) { int v; switch (n) { case 0: v = 1; case 1, 2: v = 2; case 3: return -1; default: v = 9; } return v; }
		static int Loop(int n) { int last; int i = 0; while (true) { if (i * i > n) { last = i; break; } i++; } return last; }
		static bool Two(int n, out int a, out String b) { if (n < 0) { a = 0; b = null; return false; } a = n; if (n > 5) b = "big"; else b = "small"; return true; }
		static int Nested(bool a, bool b) { int v; if (a) { if (b) v = 1; else v = 2; } else if (b) { v = 3; } else { Runtime.FatalError("none"); } return v; }
		static int Logic(int n) { int a; if (n > 2 && Get(n, out a)) return a; int b; if (n < 0 || !Get(n, out b)) return -1; return b; }
		static bool Get(int n, out int v) { v = n * 2; return n != 1; }
		static int Find(int[,] g, int want) { int at = -1; Outer: for (int y < g.GetLength(0)) for (int x < g.GetLength(1)) { if (g[y, x] < 0) continue Outer; if (g[y, x] == want) { at = y * 10 + x; break Outer; } } return at; }
		static void Order() { defer sLog.Append("1"); { defer sLog.Append("2"); sLog.Append("a"); } for (int i < 2) { defer sLog.Append('x'); if (i == 1) break; sLog.Append('b'); } defer { sLog.Append("3"); } sLog.Append("c"); }
		static int Tern(bool c) { int x; int y = c ? (x = 4) : (x = 5); return x + y; }
		static int Do(int n) { int k; repeat { k = n; } while (k < 0); return k; }
		static void Unused(int n) { int v; if (n > 100) v = 1; String s; { int t = n; s = scope:: String()..Append(t); } sLog.Append(s.Length > 0 ? "" : "!"); }
		public static int RunAll()
		{
			if (Pick(0) != 1 || Pick(2) != 2 || Pick(3) != -1 || Pick(7) != 9) return 1;
			if (Loop(10) != 4) return 2;
			int a; String b; if (!Two(3, out a, out b) || a != 3 || b != "small" || Two(-1, ?, out b) || b != null) return 3;
			if (Nested(true, false) != 2 || Nested(false, true) != 3 || Logic(3) != 6 || Logic(1) != -1 || Logic(2) != 4) return 4;
			let g = scope int[2, 3]; g[0, 1] = -1; g[0, 2] = 7; g[1, 2] = 7; if (Find(g, 7) != 12) return 5;
			Order(); Unused(3); if (sLog != "a2bxxc31") { Console.WriteLine(sLog); return 6; }
			if (Tern(true) != 8 || Do(3) != 3) return 7;
			return 0;
		}
	}
}

namespace P5
{
	// operators, conversions, tuples, nullable
	struct V2 : IHashable
	{
		public float x, y;
		public static readonly V2 Zero = .(0, 0);
		public this() { this = default; }
		public this(float x, float y) { this.x = x; this.y = y; }
		public float Len2 => x * x + y * y;
		public static V2 operator+(V2 a, V2 b) => .(a.x + b.x, a.y + b.y);
		public static V2 operator-(V2 a, V2 b) => .(a.x - b.x, a.y - b.y);
		public static V2 operator-(V2 a) => .(-a.x, -a.y);
		[Commutable] public static V2 operator*(V2 a, float k) => .(a.x * k, a.y * k);
		public static bool operator==(V2 a, V2 b) => a.x == b.x && a.y == b.y;
		public static implicit operator V2((float x, float y) t) => .(t.x, t.y);
		public static explicit operator float(V2 v) => v.Len2;
		public float this[int i] { get { return i == 0 ? x : y; } set mut { if (i == 0) x = value; else y = value; } }
		public int GetHashCode() => (int)(x * 31 + y);
		public void operator+=(V2 o) mut { x += o.x; y += o.y; }
	}
	struct Money { int mCents; public this(int c) { mCents = c; } public static int operator<=>(Money a, Money b) => a.mCents <=> b.mCents; public static implicit operator Money(int units) => .(units * 100); public static Money operator++(Money m) => .(m.mCents + 1); public int Cents => mCents; }
	class Program
	{
		static (int q, int r) DivMod(int a, int b) => (a / b, a % b);
		static int? Half(int n) { if (n % 2 == 1) return null; return n / 2; }
		public static int RunAll()
		{
			V2 a = .(1, 2); V2 b = (3f, 4f); var c = a + b * 2 - -a; if (c != V2(8, 12)) return 1; c += a; c[0] = 1; if (c[0] + c[1] != 15) return 2;
			if ((float)b != 25 || 2 * a != a * 2 || a == V2.Zero) return 3;
			let d = scope Dictionary<V2, String>(); d[a] = "a"; d[b] = "b"; if (d[.(1, 2)] != "a" || d.ContainsKey(.(9, 9))) return 4;
			Money m = 5; Money k = .(499); if (k >= m || !(m > k) || m != 5) return 5; k++; if (k.Cents != 500) return 6;
			let (q, r) = DivMod(17, 5); var t = DivMod(9, 2); t.q += 1; if (q != 3 || r != 2 || t.q != 5 || t.1 != 1) return 7;
			int? h = Half(8); int? g = Half(3); if (!h.HasValue || h.Value != 4 || g != null || (g ?? 7) != 7 || (h ?? 0) != 4) return 8; int? s = h + 1; if (s != 5 || (g + 1) != null) return 9;
			V2? ov = a; if (ov?.x != 1) return 10; ov = null; if (ov.HasValue) return 11;
			(String name, int age)[] ps = scope .(("x", 1), ("y", 2)); int sum = 0; for (let p in ps) sum += p.age * p.name.Length; if (sum != 3) return 12;
			return 0;
		}
	}
}

namespace P6
{
	// mixins: ordinary, generic, with out and var arguments, from a base, Try!, scope::
	class Program
	{
		static mixin Swap<T>(ref T a, ref T b) { T t = a; a = b; b = t; }
		static mixin Clamp(int v, int lo, int hi) { (v < lo) ? lo : (v > hi) ? hi : v }
		static mixin Check(bool ok, int code) { if (!ok) return code; }
		static mixin Text(int n) { let s = scope:mixin String(); s.AppendF("<{}>", n); s }
		static mixin Inc(var v, int by = 1) { v += by; }
		static mixin First(var list) { list[0] }
		static mixin Parse(StringView s, out int v) { v = int.Parse(s).GetValueOrDefault(); }
		static Result<int> Sum(StringView a, StringView b) { int x = Try!(int.Parse(a)); let y = Try!(int.Parse(b)); return x + y; }
		static Result<void> Both(StringView a) { Try!(Sum(a, a)); return .Ok; }
		class Base { protected int mN = 3; protected mixin Twice() { mN * 2 } protected virtual int Go() => Twice!(); }
		class Derived : Base { protected override int Go() { mN++; return Twice!() + base.Go(); } public int Run() => Go(); }
		public static int RunAll()
		{
			int a = 1, b = 2; Swap!(ref a, ref b); Check!(a == 2 && b == 1, 1);
			Check!(Clamp!(15, 0, 10) == 10 && Clamp!(-1, 0, 10) == 0 && Clamp!(5, 0, 10) == 5, 2);
			for (int i < 2) { let s = Text!(i); Check!(s == (i == 0 ? "<0>" : "<1>"), 3); }
			Inc!(a); Inc!(a, 5); Check!(a == 8, 4); float f = 1.5f; Inc!(f); Check!(f == 2.5f, 5);
			let l = scope List<String>() { "q", "r" }; Check!(First!(l) == "q", 6); Parse!("42", var p); Check!(p == 42, 7);
			Check!(Sum("3", "4") case .Ok(7), 8); if (Sum("3", "x") case .Ok) return 9; Check!(Both("1") case .Ok, 10);
			let d = scope Derived(); Check!(d.Run() == 16, 11);
			return 0;
		}
	}
}

namespace P7
{
	// interfaces: generic, several at once, default methods, explicit, as constraints and fields
	interface ILog { void Log(StringView s); void Warn(StringView s) { Log(scope $"! {s}"); } }
	interface IStore<K, V> where K : IHashable { bool Get(K k, out V v); void Put(K k, V v); int Count { get; } }
	interface IReset { void Reset(); }
	class Mem<K, V> : IStore<K, V>, IReset where K : IHashable { Dictionary<K, V> mD = new .() ~ delete _; public bool Get(K k, out V v) => mD.TryGetValue(k, out v); public void Put(K k, V v) { mD[k] = v; } public int Count => mD.Count; void IReset.Reset() { mD.Clear(); } }
	class Buf : ILog { public String mS = new .() ~ delete _; public void Log(StringView s) { mS.Append(s, "|"); } }
	class Svc<T> where T : IStore<int, int>, IReset
	{
		T mStore; ILog mLog; public ILog Log { get => mLog; set { mLog = value; } }
		public this(T store, ILog log) { mStore = store; mLog = log; }
		public int Fib(int n) { if (n < 2) return n; if (mStore.Get(n, let v)) return v; let r = Fib(n - 1) + Fib(n - 2); mStore.Put(n, r); return r; }
		public void Clear() { mLog?.Warn("clear"); mStore.Reset(); }
	}
	static class Ext { public static int Twice<T>(this T l) where T : IReset { l.Reset(); return 2; } }
	class Program
	{
		public static int RunAll()
		{
			let m = scope Mem<int, int>(); let b = scope Buf(); let s = scope Svc<Mem<int, int>>(m, b);
			if (s.Fib(30) != 832040 || m.Count != 29) return 1; s.Clear(); if (m.Count != 0 || b.mS != "! clear|") return 2;
			IStore<int, int> st = m; st.Put(1, 2); if (st.Count != 1 || !(st is IReset)) return 3; Object o = m; if (let r = o as IReset) r.Reset(); else return 4; if (st.Count != 0) return 5;
			ILog[] logs = scope .(b, null); int n = 0; for (let l in logs) { if (l == null) continue; l.Log("x"); n++; } if (n != 1) return 6; s.Log = null; s.Clear(); if (m.Twice() != 2) return 7;
			return 0;
		}
	}
}

namespace P8
{
	// lists: sort, find, remove while looping, nested lists, spans, queues, stacks by hand
	class Item { public int mKey; public String mName ~ delete _; public this(int k, StringView n) { mKey = k; mName = new .(n); } }
	class Program
	{
		static int Cmp(Item a, Item b) { let c = a.mKey <=> b.mKey; return c != 0 ? c : String.Compare(a.mName, b.mName, false); }
		public static int RunAll()
		{
			let l = scope List<Item>(); defer ClearAndDeleteItems!(l);
			for (let n in "pear,fig,apple,kiwi".Split(',')) l.Add(new Item(n.Length, n));
			l.Sort(scope => Cmp); let s = scope String(); for (let i in l) { if (@i.Index > 0) s.Append(' '); s.Append(i.mName); } if (s != "fig kiwi pear apple") { Console.WriteLine(s); return 1; }
			l.Sort(scope (a, b) => b.mKey <=> a.mKey); if (l[0].mName != "apple" || l.Back.mName != "fig") return 2;
			let at = l.FindIndex(scope (i) => i.mName.StartsWith("k")); if (at < 0 || l[at].mKey != 4) return 3;
			for (let i in l) { if (i.mKey == 4) { @i.Remove(); delete i; } } if (l.Count != 2) return 4;
			for (int i = l.Count - 1; i >= 0; i--) if (l[i].mKey == 3) { delete l[i]; l.RemoveAt(i); } if (l.Count != 1) return 5;
			let g = scope List<List<int>>(); for (int i < 3) { let r = new List<int>(); for (int j <= i) r.Add(i * j); g.Add(r); } int t = 0; for (let r in g) { for (let v in r) t += v; } if (t != 7 || g[2][1] != 2) return 6; DeleteContainerAndItemsOf(g);
			int[] a = scope .(5, 3, 9, 1); Array.Sort(a, scope (x, y) => x <=> y); if (a[0] != 1 || a[3] != 9) return 7; Span<int> sp = a; sp = sp.Slice(1, 2); sp[0] = 30; if (a[1] != 30 || sp.Length != 2) return 8; int m = int.MinValue; for (let v in a) m = Math.Max(m, v); if (m != 30) return 9;
			let q = scope Queue<int>(); q.Add(1); q.Add(2); if (q.PopFront() != 1 || q.Count != 1) return 10; let st = scope List<char8>(); bool ok = true; for (let c in "(a[b]{c})".RawChars) { switch (c) { case '(', '[', '{': st.Add(c); case ')': ok &= !st.IsEmpty && st.PopBack() == '('; case ']': ok &= st.PopBack() == '['; case '}': ok &= st.PopBack() == '{'; default: } } if (!ok || st.Count != 0) return 11;
			let copy = scope List<int>(); copy.AddRange(a); copy.Insert(0, 8); copy.Remove(9); copy.Reverse(); if (copy.Count != 4 || copy[3] != 8 || copy.Contains(9)) return 12;
			return 0;
		}
		static void DeleteContainerAndItemsOf<T>(List<T> l) where T : class, delete { for (let v in l) delete v; l.Clear(); }
	}
}

namespace P9
{
	// objects: static and instance init order, hidden members, base calls, sealed, is/as/switch on type, destructors
	class Trace { public static String sS = new .() ~ delete _; public static int Say(int n) { sS.Append(n); sS.Append(' '); return n; } }
	class A
	{
		protected int mA = Trace.Say(1); public static int sCount; public const String cName = "A";
		public this() { Trace.Say(2); sCount++; Init(); } public this(int n) : this() { mA = n; } public ~this() { Trace.Say(9); sCount--; }
		protected virtual void Init() { } public int Kind() => 1; public virtual String Name => cName;
	}
	class B : A { int mB = 7; public this() : base(5) { mB += mA; } public ~this() { Trace.Say(8); } protected override void Init() { base.Init(); mB = 100; } public new int Kind() => 2; public override String Name { get { return "B"; } } public int Sum => mA + mB; }
	sealed class C : B { public String mOwn = new .("c") ~ delete _; public int Both() => base.Kind() + Kind(); public new int Kind() => 10; }
	class Program
	{
		static int What(Object o) { if (o == null) return 0; if (let c = o as C) return c.mOwn.Length + 2; if (o is B) return 2; return -1; }
		public static int RunAll()
		{
			{ let b = scope B(); if (b.Sum != 5 + 105 && b.Sum != 5 + 12) return 1; A a = b; if (a.Kind() != 1 || b.Kind() != 2 || a.Name != "B") return 2; }
			if (Trace.sS != "1 2 8 9 ") { Console.WriteLine(Trace.sS); return 3; } if (A.sCount != 0) return 4;
			A x = new C(); if (A.sCount != 1 || !(x is B) || (x as C).Both() != 12) return 5; if (let c = x as C && c.mOwn == "c") { } else return 6; delete x; x = null; if ((x as B) != null || A.sCount != 0) return 7;
			Object o = scope B(); A n = null; let t = o.GetType(); if (t != typeof(B) || t.BaseType != typeof(A)) return 8; String nm = n?.Name; if (nm != null || (n?.Kind() ?? 4) != 4) return 9;
			return 0;
		}
	}
}

namespace P10
{
	// pointers, structs in memory, unions, CRepr, sizeof, append, spans
	[CRepr] struct Head { public uint8 mTag; public uint32 mLen; public uint8[3] mPad; }
	[Union] struct Bits { public float mF; public uint32 mU; }
	struct Node { public int mV; public Node* mNext; }
	class Pool { Node* mFree; List<Node*> mAll = new .() ~ { for (let p in _) delete p; delete _; }; public Node* Take(int v, Node* next) { Node* n; if (mFree != null) { n = mFree; mFree = n.mNext; } else { n = new Node(); mAll.Add(n); } n.mV = v; n.mNext = next; return n; } public void Give(Node* n) { n.mNext = mFree; mFree = n; } public int Made => mAll.Count; }
	class Program
	{
		static void Fill(int32* p, int n, int32 v) { for (int i < n) p[i] = v + (.)i; }
		static int Len(char8* s) { var s; int n = 0; while (*s != 0) { s++; n++; } return n; }
		public static int RunAll()
		{
			if (sizeof(Head) != 12 || alignof(Head) != 4 || offsetof(Head, mLen) != 4 || sizeof(Bits) != 4) return 1;
			Bits b = default; b.mF = 1.0f; if (b.mU != 0x3F800000) return 2;
			int32* p = new int32[4]*; defer delete p; Fill(p, 4, 10); int32* e = p + 4; int s = 0; for (var q = p; q != e; q++) s += *q; if (s != 46 || *(p + 2) != 12 || e - p != 4) return 3;
			let pool = scope Pool(); Node* head = null; for (int i < 3) head = pool.Take(i, head); int t = 0; for (var n = head; n != null; n = n.mNext) t = t * 10 + n.mV; if (t != 210) return 4; let second = head.mNext; pool.Give(head); let again = pool.Take(7, second); if (again != head || pool.Made != 3 || again.mNext.mV != 1) return 5;
			if (Len("hello") != 5) return 6; uint8[8] raw = default; *(uint32*)&raw[0] = 0x01020304; if (raw[0] != 4 || raw[3] != 1) return 7; void* v = &raw; uint8* u = (uint8*)v; u[7] = 9; if (raw[7] != 9) return 8;
			Head h = .() { mTag = 1, mLen = 5 }; Head* hp = &h; hp.mLen++; (*hp).mPad[1] = 3; var h2 = *hp; h2.mLen = 0; if (h.mLen != 6 || h.mPad[1] != 3) return 9; int x = 5; ref int r = ref x; r += 2; int* px = &r; *px *= 2; if (x != 14) return 10;
			int addr = (int)(void*)px; if ((int*)(void*)addr != px) return 11; return 0;
		}
	}
}

namespace P11
{
	// events and state machines, enum methods, enum loops, switch with when, string switch
	enum State { Idle, Run, Stop; public bool Live => this == .Run; public State Next() { switch (this) { case .Idle: return .Run; case .Run: return .Stop; case .Stop: return .Idle; } } public static State From(StringView s) { switch (s) { case "idle": return .Idle; case "run": return .Run; default: return .Stop; } } }
	enum Msg { case Key(char8 c, bool down); case Move(int x, int y); case Quit; public bool IsKey { get { return this case .Key; } } }
	class Machine
	{
		public delegate void OnChange(State from, State to); public Event<OnChange> mChanged ~ _.Dispose(); State mState; public State State { get => mState; set { if (value == mState) return; let was = mState; mState = value; mChanged(was, value); } } public int mX;
		public bool Handle(Msg m) { switch (m) { case .Key('q', true): return false; case .Key(let c, let d) when d && c.IsDigit: mX += c - '0'; case .Key(?, false): mX = 0; case .Key: State = State.Next(); case .Move(let x, var y): y *= 2; mX += x + y; case .Quit: return false; } return true; }
	}
	class Program
	{
		public static int RunAll()
		{
			let m = scope Machine(); let s = scope String(); m.mChanged.Add(new (f, t) => { s.AppendF("{}>{} ", f, t); });
			for (let k in Msg[?](.Key('5', true), .Key('a', true), .Move(1, 2), .Key('b', true))) if (!m.Handle(k)) return 1;
			if (s != "Idle>Run Run>Stop " || m.mX != 10 || m.State != .Stop || m.State.Live) { Console.WriteLine(s); return 2; } if (m.Handle(.Key('q', true)) || m.Handle(.Quit) || !m.Handle(.Key('q', false)) || m.mX != 0) return 3;
			if (State.From("run") != .Run || State.From("zz") != .Stop || State.Run.Next().Next() != .Idle) return 4; int n = 0; for (let st in Enum.GetValues<State>()) n += (int)st; if (n != 3) return 5; if (Enum.Parse<State>("Stop") case .Ok(let st)) { if (st != .Stop) return 6; } else return 7;
			Msg q = .Move(3, 4); if (q.IsKey || !(q case .Move(3, let y)) || y != 4) return 8; State st = .Idle; st++; if (st != .Run || (int)State.Stop != 2 || (State)1 != .Run) return 9; return 0;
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
		if (P7.Program.RunAll() != 0) { Console.WriteLine("P7: {}", P7.Program.RunAll()); return 7; }
		if (P8.Program.RunAll() != 0) { Console.WriteLine("P8: {}", P8.Program.RunAll()); return 8; }
		if (P9.Program.RunAll() != 0) { Console.WriteLine("P9: {}", P9.Program.RunAll()); return 9; }
		if (P10.Program.RunAll() != 0) { Console.WriteLine("P10: {}", P10.Program.RunAll()); return 10; }
		if (P11.Program.RunAll() != 0) { Console.WriteLine("P11: {}", P11.Program.RunAll()); return 11; }
		return 0;
	}
}
