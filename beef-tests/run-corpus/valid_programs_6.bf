// expect: 0
// N40: ordinary programs that the checks must take.
using System.Collections;
using System.Diagnostics;
using System.IO;
using System;

namespace P1
{
	// a text tokenizer and an expression parser: char arithmetic, ref index, Result chains, recursion
	enum TokKind : uint8 { Num, Plus, Minus, Star, Slash, LParen, RParen, End }
	struct Token { public TokKind mKind; public double mVal; public int mPos; public this(TokKind k, int pos, double v = 0) { mKind = k; mPos = pos; mVal = v; } }
	class Lexer
	{
		append List<Token> mToks;
		public Span<Token> Toks => mToks;
		public Result<void, int> Run(StringView text)
		{
			int i = 0;
			while (i < text.Length)
			{
				let c = text[i];
				switch (c)
				{
				case ' ', '\t': i++; continue;
				case '+': mToks.Add(.(.Plus, i));
				case '-': mToks.Add(.(.Minus, i));
				case '*': mToks.Add(.(.Star, i));
				case '/': mToks.Add(.(.Slash, i));
				case '(': mToks.Add(.(.LParen, i));
				case ')': mToks.Add(.(.RParen, i));
				default:
					if (!c.IsDigit)
						return .Err(i);
					int start = i;
					while (i < text.Length && (text[i].IsDigit || text[i] == '.')) i++;
					mToks.Add(.(.Num, start, double.Parse(text.Substring(start, i - start)).Value));
					continue;
				}
				i++;
			}
			mToks.Add(.(.End, text.Length));
			return .Ok;
		}
	}
	class Parser
	{
		Span<Token> mToks; int mAt;
		public this(Span<Token> t) { mToks = t; }
		Token Peek => mToks[mAt];
		bool Eat(TokKind k) { if (Peek.mKind != k) return false; mAt++; return true; }
		public Result<double, String> Expr()
		{
			double v = Try!(Term());
			while (true)
			{
				if (Eat(.Plus)) v += Try!(Term());
				else if (Eat(.Minus)) v -= Try!(Term());
				else break;
			}
			return v;
		}
		Result<double, String> Term()
		{
			var v = Try!(Factor());
			while (Peek.mKind case .Star || Peek.mKind == .Slash)
			{
				let op = Peek.mKind; mAt++;
				let r = Try!(Factor());
				if (op == .Slash && r == 0) return .Err("div");
				v = op == .Star ? v * r : v / r;
			}
			return v;
		}
		Result<double, String> Factor()
		{
			if (Eat(.Minus)) return -Try!(Factor());
			if (Eat(.LParen)) { let v = Try!(Expr()); if (!Eat(.RParen)) return .Err("paren"); return v; }
			let t = Peek;
			if (!Eat(.Num)) return .Err("number");
			return t.mVal;
		}
	}
	class Program
	{
		static int Eval(StringView s, out double v, String err)
		{
			v = 0;
			let l = scope Lexer();
			if (l.Run(s) case .Err(let at)) return at + 100;
			switch (scope Parser(l.Toks).Expr()) { case .Ok(let d): v = d; return 0; case .Err(let e): err.Append(e); return 1; }
		}
		public static int RunAll()
		{
			let err = scope String();
			if (Eval("1 + 2 * (3 - 4) / -2", let a, err) != 0 || a != 2) return 1;
			if (Eval("2 * (3 + ", ?, err) != 1 || err != "number") return 2;
			if (Eval("2 $ 3", let b, err..Clear()) != 102 || b != 0) return 3;
			if (Eval("7/0", ?, err) != 1 || err != "div") return 4;
			if (Eval("1.5*4", let c, err) != 0 || Math.Abs(c - 6) > 0.001) return 5;
			return 0;
		}
	}
}

namespace P2
{
	// an entity system: interfaces, generics with several constraints, casts, sorting with a comparison
	interface IHasPos { int X { get; set; } int Y { get; } }
	interface ITick { void Tick(float dt); bool Dead => false; }
	abstract class Entity : IHasPos, ITick
	{
		public static int sMade;
		public int X { get; set; }
		public int Y { get; protected set; }
		protected float mTime;
		public readonly int Id = ++sMade;
		public this(int x, int y) { X = x; Y = y; }
		public virtual void Tick(float dt) { mTime += dt; }
		public virtual bool Dead => mTime > 1.0f;
		public abstract StringView Name { get; }
	}
	class Bird : Entity { public this(int x) : base(x, 100) { } public override void Tick(float dt) { base.Tick(dt / 2); Y -= 3; } public override StringView Name => "bird"; }
	class Rock : Entity { int mWeight = 5; public this(int x, int w) : this(x) { mWeight = w; } public this(int x) : base(x, 0) { } public override StringView Name { get { return mWeight > 5 ? "boulder" : "rock"; } } public override bool Dead { get { return base.Dead && mWeight < 10; } } }
	class World<T> where T : Entity, class
	{
		List<T> mAll = new .() ~ DeleteContainerAndItems!(_);
		public int Count => mAll.Count;
		public T this[int i] => mAll[i];
		public T Add(T t) { mAll.Add(t); return t; }
		public int Tick(float dt)
		{
			int dead = 0;
			for (let e in mAll)
			{
				e.Tick(dt);
				if (e.Dead) { @e.Remove(); delete e; dead++; }
			}
			return dead;
		}
		public U Find<U>() where U : T { for (let e in mAll) if (let u = e as U) return u; return null; }
		public void SortBy(delegate int(T a, T b) cmp) { mAll.Sort(cmp); }
	}
	static class Util
	{
		public static int SumX<T>(Span<T> all) where T : IHasPos { int n = 0; for (var e in all) { n += e.X; } return n; }
		public static int Far(params IHasPos[] all) { int best = int.MinValue; for (let p in all) best = Math.Max(best, p.X + p.Y); return best; }
	}
	class Program
	{
		public static int RunAll()
		{
			let w = scope World<Entity>();
			let b = w.Add(new Bird(5)); w.Add(new Rock(9, 12)); let r = w.Add(new Rock(1)); w.Add(new Bird(3));
			if (w.Find<Rock>().Name != "boulder" || r.Name != "rock") return 1;
			w.SortBy(scope (x, y) => x.X <=> y.X);
			String s = scope .(); for (int i < w.Count) s.AppendF("{}{}", i > 0 ? "," : "", w[i].X); if (s != "1,3,5,9") return 2;
			if (Util.Far(b, r) != 105) return 3;
			int dead = 0; for (int i = 0; i < 3; ++i) dead += w.Tick(0.4f);
			if (dead != 1 || w.Count != 3 || b.Y != 91) return 4;
			dead += w.Tick(1.5f); if (dead != 3 || w.Count != 1 || !(w[0] is Rock)) return 5;
			Entity[] e = scope .(w[0], w[0]); if (Util.SumX<Entity>(e) != 18) return 6;
			ITick t = w[0]; IHasPos p = (IHasPos)w[0]; p.X += 2; return t.Dead || p.X != 11 || Entity.sMade != 4 || w[0].Id != 2 ? 7 : 0;
		}
	}
}

namespace P3
{
	// bits, hashes, all integer sizes, checked literals, shifts, hex and binary, unsigned wrap
	static class Bits
	{
		public const uint32 cMagic = 0xDEADBEEF;
		public const uint64 cBig = 0xFFFF_FFFF_FFFF_FFFFUL;
		public const int8 cLow = -128;
		const uint32[4] cTab = .(1, 0x10, 0x100, 0b1000);
		public static uint32 Fnv(Span<uint8> data) { uint32 h = 2166136261; for (let b in data) { h ^= b; h &*= 16777619; } return h; }
		public static int Pop(uint32 v) { var v; int n = 0; while (v != 0) { v &= v - 1; n++; } return n; }
		public static uint16 Swap(uint16 v) => (uint16)((v >> 8) | (v << 8));
		public static uint32 Pack(uint8 r, uint8 g, uint8 b, uint8 a = 255) => ((uint32)a << 24) | ((uint32)r << 16) | ((uint32)g << 8) | b;
		public static void Unpack(uint32 c, out uint8 r, out uint8 g, out uint8 b) { r = (.)(c >> 16); g = (.)(c >> 8); b = (.)c; }
		public static int Sum() { int n = 0; for (let t in cTab) n += t; return n; }
		public static uint32 Rot(uint32 x, int n) => (x << n) | (x >> (32 - n));
	}
	class Program
	{
		public static int RunAll()
		{
			int8 a = 127; uint8 b = 255; int16 c = -32768; uint16 d = 65535; int32 e = int32.MinValue; uint32 f = 4294967295; int64 g = -9223372036854775807; uint64 h = uint64.MaxValue;
			if ((int)a + b != 382 || c + 1 != -32767 || d - 1 != 65534 || (int64)e * 2 != -4294967296L || (uint64)f + 1 != 0x1_0000_0000 || g >= 0 || h != Bits.cBig) return 1;
			a &+= 1; b++; if (a != Bits.cLow || b != 0) return 2;
			uint8[3] k = .((.)'a', 98, 0x63); if (Bits.Fnv(k) != 0x1A47E90B) return 3;
			if (Bits.Pop(Bits.cMagic) != 24 || Bits.Swap(0x1234) != 0x3412) return 4;
			let col = Bits.Pack(1, 2, 3); Bits.Unpack(col, let r, let gr, var bl); bl += 1; if (col != 0xFF010203 || r != 1 || gr != 2 || bl != 4) return 5;
			if (Bits.Sum() != 1 + 16 + 256 + 8 || Bits.Rot(0x80000001, 1) != 3) return 6;
			int sh = 3; uint32 m = 1 << sh; m |= 1u << 5; m &= ~8u; if (m != 32) return 7;
			char8 ch = 'a' + 2; ch += 1; int up = ch - 'a'; if (ch != 'd' || up != 3 || (char8)('A' + up) != 'D' || (int)'\n' != 10 || '\x41' != 'A') return 8;
			char32 w = '\u{1F600}'; if ((uint32)w != 0x1F600) return 9;
			int64 neg = -7; if (neg / 2 != -3 || neg % 2 != -1 || (neg >> 1) != -4 || (uint8)neg != 249) return 10;
			float fl = 1.5f; fl *= 2; double db = fl; db /= 4; int ti = (int)(db * 100); if (ti != 75 || (int)-2.7f != -2) return 11;
			bool bo = (m & 32) != 0; bo &= true; bo |= false; bo ^= true; return bo ? 12 : 0;
		}
	}
}

namespace P4
{
	// generics: a pool, a cache, default values, constraints with operators, static generic members, nested generics
	interface IReset { void Reset() mut; }
	struct Cell : IReset { public int mV; public void Reset() mut { mV = -1; } }
	class Pool<T> where T : class, new, delete
	{
		List<T> mFree = new .() ~ DeleteContainerAndItems!(_);
		public int mMade;
		public T Get() { if (mFree.Count > 0) return mFree.PopBack(); mMade++; return new T(); }
		public void Put(T t) => mFree.Add(t);
	}
	class Cache<K, V> where K : IHashable
	{
		Dictionary<K, (V val, int hits)> mMap = new .() ~ delete _;
		public V GetOrAdd(K key, delegate V(K) make)
		{
			if (mMap.TryGetValue(key, var pair)) { pair.hits++; mMap[key] = pair; return pair.val; }
			let v = make(key);
			mMap.Add(key, (v, 0));
			return v;
		}
		public int Hits(K key) { if (mMap.TryGetValue(key, let p)) return p.hits; return -1; }
	}
	static class Ops
	{
		public static T Sum<T>(Span<T> a) where T : operator T + T { T t = default; for (let v in a) t = t + v; return t; }
		public static T Max<T>(T a, T b) where int : operator T <=> T => (a <=> b) >= 0 ? a : b;
		public static void ResetAll<T>(Span<T> a) where T : IReset { for (var v in ref a) v.Reset(); }
		public static void Swap<T>(ref T a, ref T b) { let t = a; a = b; b = t; }
		public static int Count<T, P>(T[] a, P pred) where P : delegate bool(T) { int n = 0; for (let v in a) if (pred(v)) n++; return n; }
	}
	struct Pair<A, B> { public A mA; public B mB; public this(A a, B b) { mA = a; mB = b; } public Pair<B, A> Flip() => .(mB, mA); public static implicit operator Pair<A, B>((A a, B b) t) => .(t.a, t.b); }
	class Node<T> { public T mVal; public Node<T> mNext ~ delete _; public this(T v, Node<T> n = null) { mVal = v; mNext = n; } public int Len() { int n = 0; var at = this; while (at != null) { n++; at = at.mNext; } return n; } }
	class Program
	{
		public static int RunAll()
		{
			let p = scope Pool<String>(); let a = p.Get(); a.Append("x"); p.Put(a); let b = p.Get(); if (b !== a || p.mMade != 1) return 1; p.Put(b);
			int calls = 0; let c = scope Cache<int, double>(); for (int i < 6) c.GetOrAdd(i % 2, scope [&](k) => { calls++; return k * 0.5; }); if (calls != 2 || c.Hits(1) != 2 || c.Hits(9) != -1) return 2;
			if (Ops.Sum<int>(scope int[](1, 2, 3)) != 6 || Ops.Sum<float>(scope float[](1.5f, 2)) != 3.5f || Ops.Max(3, 9) != 9 || Ops.Max("a", "b") != "b") return 3;
			Cell[3] cs = default; Ops.ResetAll<Cell>(cs); if (cs[2].mV != -1) return 4;
			var s = "l", t = "r"; Ops.Swap(ref s, ref t); if (s != "r") return 5;
			if (Ops.Count(scope int[](1, 2, 3, 4), scope (x) => x % 2 == 0) != 2) return 6;
			Pair<int, StringView> q = (4, "four"); let f = q.Flip(); if (f.mA != "four" || f.mB != 4) return 7;
			let n = scope Node<Pair<int, bool>>(.(1, true), new .(.(2, false), new .(.(3, true)))); if (n.Len() != 3 || n.mNext.mNext.mVal.mA != 3 || n.mNext.mVal.mB) return 8;
			return 0;
		}
	}
}

namespace P5
{
	// flow: definite assignment through all kinds of branches, goto-like labels, defer order, loops with else paths
	class Program
	{
		static String sLog = new .() ~ delete _;
		static bool TryHalf(int n, out int half) { if (n % 2 != 0) { half = default; return false; } half = n / 2; return true; }
		static int Classify(int n) { int r; if (n < 0) r = -1; else if (n == 0) r = 0; else { switch (n % 3) { case 0: r = 3; case 1: r = 1; default: r = 2; } } return r; }
		static int Loop(int n) { int last; int i = 0; repeat { last = i; i++; } while (i < n); return last; }
		static int Forever() { int n = 0; while (true) { if (++n > 4) return n; } }
		static int Labels() { int hits = 0; Outer: for (int i < 5) { for (int j < 5) { if (j == 3) continue Outer; if (i == 3) break Outer; hits++; } } return hits; }
		static int Find(int[] a, int v) { for (let x in a) { if (x == v) return @x.Index; } return -1; }
		static int Deferred(bool early) { defer sLog.Append("1"); { defer sLog.Append("2"); sLog.Append("3"); } if (early) return 5; defer { sLog.Append("4"); } for (int i < 2) { defer:: sLog.Append("x"); } return 6; }
		static int Must(int n) { if (n == 1) return 1; else if (n == 2) { return 2; } else { Runtime.FatalError("no"); } }
		static int Sw(StringView s) { switch (s) { case "a": return 1; case "b": fallthrough; case "c": return 23; default: return 0; } }
		static int Cond(int? n) { if (n == null) return -1; int k = n.Value; int z = ?; if (k > 3 && TryHalf(k, out z)) return z; return k; }
		static int Both(int n) { if (TryHalf(n, let h) && h > 2) return h; if (!TryHalf(n, let g)) return -2; return g; }
		struct Pt { public int x, y; public float w; }
		static int Parts() { Pt p; p.x = 1; p.y = p.x + 1; p.w = 3; var q = p; q.x = 9; return p.x + p.y + (int)p.w + q.x; }
		static int Sum(int n) => n <= 0 ? 0 : n + Sum(n - 1);
		static void Fill(out int a, out int b) { a = 1; b = a + 1; }
		public static int RunAll()
		{
			int tot = 0; for (let i in -2...3) tot = tot * 4 + Classify(i) + 1; if (Classify(-5) != -1 || Classify(4) != 1 || Classify(5) != 2 || Classify(9) != 3) return 1;
			if (Loop(4) != 3 || Forever() != 5 || Labels() != 9 || Find(scope .(4, 5, 6), 6) != 2 || Find(scope .(1), 6) != -1) return 2;
			if (Deferred(true) != 5 || sLog != "321") { Console.WriteLine(sLog); return 3; } sLog.Clear(); if (Deferred(false) != 6 || sLog != "32xx41") { Console.WriteLine(sLog); return 4; }
			if (Must(2) != 2 || Sw("b") != 23 || Sw("zz") != 0 || Cond(null) != -1 || Cond(8) != 4 || Cond(3) != 3 || Both(8) != 4 || Both(2) != 1 || Both(3) != -2 || Parts() != 15 || Sum(4) != 10) return 5;
			int a, b; Fill(out a, out b); (int u, int v) = (b, a); (a, b) = (b, a); if (a != 2 || b != 1 || u != 2 || v != 1) return 6;
			int c = { int t = 4; t * 2 }; let d = c > 7 ? "big" : "small"; if (d != "big") return 7; int cnt = 0; for (int i = 0, j = 10; i < j; i++, j--) cnt++; if (cnt != 5) return 8;
			bool ok; if (cnt == 5) { ok = true; } else { return 9; } return ok ? 0 : 10;
		}
	}
}

namespace P6
{
	// operators on structs, properties with ref, indexers of two, conversion, enumerators of one's own, IFormattable
	struct Vec2 : IHashable, IFormattable
	{
		public float mX, mY;
		public this() { this = default; }
		public this(float x, float y) { mX = x; mY = y; }
		public float Len => Math.Sqrt(mX * mX + mY * mY);
		public static readonly Vec2 Zero = .(0, 0);
		public static Vec2 operator+(Vec2 a, Vec2 b) => .(a.mX + b.mX, a.mY + b.mY);
		public static Vec2 operator-(Vec2 a) => .(-a.mX, -a.mY);
		public static Vec2 operator-(Vec2 a, Vec2 b) => .(a.mX - b.mX, a.mY - b.mY);
		[Commutable] public static Vec2 operator*(Vec2 a, float f) => .(a.mX * f, a.mY * f);
		public static bool operator==(Vec2 a, Vec2 b) => a.mX == b.mX && a.mY == b.mY;
		public static explicit operator float(Vec2 v) => v.Len;
		public static implicit operator Vec2(float[2] a) => .(a[0], a[1]);
		public void operator+=(Vec2 o) mut { mX += o.mX; mY += o.mY; }
		public ref float this[int i] { get mut { if (i == 0) return ref mX; return ref mY; } }
		public int GetHashCode() => mX.GetHashCode() &* 31 &+ mY.GetHashCode();
		public override void ToString(String s) { s.AppendF("<{},{}>", mX, mY); }
		public void ToString(String s, String format, IFormatProvider p) { if (format == "L") Len.ToString(s); else ToString(s); }
	}
	class Grid<T>
	{
		T[] mData ~ delete _; public readonly int W, H;
		public this(int w, int h, T fill = default) { W = w; H = h; mData = new T[w * h]; for (var v in ref mData) v = fill; }
		public ref T this[int x, int y] { get { return ref mData[y * W + x]; } }
		public Row Rows => .(this);
		public struct Row : IEnumerator<Span<T>> { Grid<T> mG; int mY = -1; public this(Grid<T> g) { mG = g; } public Result<Span<T>> GetNext() mut { if (++mY >= mG.H) return .Err; return Span<T>(mG.mData, mY * mG.W, mG.W); } }
	}
	class Program
	{
		public static int RunAll()
		{
			Vec2 a = .(3, 4), b = .(1, 1); a += b * 2 - b; a = a - -b; if (a != .(5, 6)) return 1;
			a[0] = 3; a[1] -= 2; if (a.Len != 5 || (float)a != 5 || 2 * a != .(6, 8) || a == Vec2.Zero) return 2;
			let s = scope String()..AppendF("{} {}", a, a.Len); if (s != "<3,4> 5") { Console.WriteLine(s); return 3; }
			Vec2 c = float[2](1, 2); let m = scope Dictionary<Vec2, int>(); m[c] = 7; if (m[.(1, 2)] != 7 || m.ContainsKey(a)) return 4;
			let g = scope Grid<int>(4, 3, 1); g[2, 1] = 5; g[3, 2]++; g[0, 0] += g[2, 1]; int n = 0; int rows = 0; for (let r in g.Rows) { rows++; for (let v in r) n = n * 2 + v; } if (rows != 3 || g[0, 0] != 6 || n != 6 * 2048 + (2047 - 0) + 4 * 32 + 1) { Console.WriteLine("{}", n); return 5; }
			Vec2[] all = scope Vec2[3](.(1, 0), .(0, 2), default); Vec2 sum = .Zero; for (let v in all) sum += v; for (var v in ref all) v.mX++; return sum.mY == 2 && all[2].mX == 1 ? 0 : 6;
		}
	}
}

namespace P7
{
	// files and text: streams, splitting lines, a small INI reader, StringView work, formats
	class Ini
	{
		Dictionary<String, Dictionary<String, String>> mSects = new .() ~ { for (let kv in _) { delete kv.key; DeleteDictionaryAndKeysAndValues!(kv.value); } delete _; };
		public enum Error { case NoSection; case BadLine(int line); }
		public Result<void, Error> Parse(StringView text)
		{
			Dictionary<String, String> cur = null;
			int lineNo = 0;
			for (var line in text.Split('\n'))
			{
				lineNo++;
				line.Trim();
				if (line.IsEmpty || line.StartsWith('#')) continue;
				if (line[0] == '[' && line.EndsWith(']'))
				{
					cur = new .();
					mSects.Add(new String(line.Substring(1, line.Length - 2)), cur);
					continue;
				}
				if (cur == null) return .Err(.NoSection);
				int eq = line.IndexOf('=');
				if (eq < 0) return .Err(.BadLine(lineNo));
				var key = line.Substring(0, eq), val = line.Substring(eq + 1);
				key.Trim(); val.Trim();
				cur[new String(key)] = new String(val);
			}
			return .Ok;
		}
		public StringView this[StringView sect, StringView key]
		{
			get
			{
				if (mSects.TryGetValueAlt(sect, let d) && d.TryGetValueAlt(key, let v)) return v;
				return default;
			}
		}
		public T Get<T>(StringView s, StringView k, T def) where T : struct
		{
			let v = this[s, k];
			if (v.IsEmpty) return def;
			if (typeof(T) == typeof(int)) { var n = int.Parse(v).GetValueOrDefault(); return *(T*)&n; }
			return def;
		}
	}
	class Program
	{
		public static int RunAll()
		{
			let ini = scope Ini();
			if (ini.Parse("# top\n[win]\n w = 640\nh=480 \n\n[name]\ntitle= A = B\n") case .Err) return 1;
			if (ini["win", "w"] != "640" || ini["name", "title"] != "A = B" || !ini["x", "y"].IsEmpty || ini.Get<int>("win", "h", 1) != 480 || ini.Get<int>("win", "q", 7) != 7) return 2;
			let bad = scope Ini(); if (bad.Parse("[a]\nzz") case .Err(let e)) { if (e case .BadLine(let n)) { if (n != 2) return 3; } else return 4; } else return 5;
			let bad2 = scope Ini(); if (!(bad2.Parse("a=b") case .Err(.NoSection))) return 6;

			let s = scope String(); s.AppendF("{0,5}|{1,-4}|{0:X}|{2:0.00}|{3}", 255, "ab", 3.14159, 'c'); if (s != "  255|ab  |FF|3.14|c") { Console.WriteLine(s); return 9; }
			s.Clear(); s.Append("a,b;c"); int parts = 0; for (let p in s.Split(',', ';')) parts += p.Length; if (parts != 3) return 10; s.Replace(",", " and "); s.ToUpper(); s.Insert(0, "<"); s.Append('>', 2); if (s != "<A AND B;C>>" || s.Contains("and")) return 11;
			String t = scope .("x"); t += "yz"; t.Remove(1, 1); if (t != "xz" || !t.EndsWith("z") || t.IndexOf('z') != 1 || t + "!" == "xz" || String.Compare("a", "B", true) >= 0) return 12;
			return 0;
		}
	}
}

namespace P8
{
	// a tree with parent links, recursion through delegates, Nullable and tuples, ?. and ??, using blocks
	class Tree<TKey, TVal> where TKey : var
	{
		public class Node { public TKey mKey; public TVal mVal; public Node mLeft ~ delete _, mRight ~ delete _; public Node mParent; public int Depth { get { int d = 0; for (var n = mParent; n != null; n = n.mParent) d++; return d; } } }
		public Node mRoot ~ delete _;
		int mCount;
		public int Count => mCount;
		public bool Add(TKey k, TVal v)
		{
			Node* at = &mRoot; Node parent = null;
			while (*at != null)
			{
				parent = *at;
				if (k < parent.mKey) at = &parent.mLeft;
				else if (k > parent.mKey) at = &parent.mRight;
				else { parent.mVal = v; return false; }
			}
			*at = new Node() { mKey = k, mVal = v, mParent = parent };
			mCount++;
			return true;
		}
		public TVal? Find(TKey k) { var n = mRoot; while (n != null) { if (k == n.mKey) return n.mVal; n = k < n.mKey ? n.mLeft : n.mRight; } return null; }
		public void Walk(delegate void(Node) f) { Walk(mRoot, f); }
		static void Walk(Node n, delegate void(Node) f) { if (n == null) return; Walk(n.mLeft, f); f(n); Walk(n.mRight, f); }
	}
	class Handle : IDisposable { public static int sOpen; public this() { sOpen++; } public void Dispose() { sOpen--; } }
	class Program
	{
		static (int lo, int hi, float mean) Stats(List<int> l) { int lo = l[0], hi = l[0], sum = 0; for (let v in l) { lo = Math.Min(lo, v); hi = Math.Max(hi, v); sum += v; } return (lo, hi, (float)sum / l.Count); }
		static int? Parse(StringView s) { if (int.Parse(s) case .Ok(let v)) return v; return null; }
		static String Label(int? n) { return n.HasValue ? (n.Value > 5 ? "big" : "small") : null; }
		public static int RunAll()
		{
			let t = scope Tree<int, StringView>(); for (let k in int[?](5, 2, 8, 1, 9, 5)) t.Add(k, "v"); t.Add(8, "eight");
			if (t.Count != 5 || t.Find(8).Value != "eight" || t.Find(3) != null || (t.Find(3) ?? "none") != "none") return 1;
			let l = scope List<int>(); int deep = 0; t.Walk(scope [&](n) => { l.Add(n.mKey); deep = Math.Max(deep, n.Depth); }); if (deep != 2) return 2;
			let st = Stats(l); (var lo, var hi, ?) = st; if (lo != 1 || hi != 9 || st.mean != 5 || st.0 != 1) return 3;
			int sum = 0; for (let s in StringView[?]("4", "x", "6")) sum += Parse(s) ?? 100; if (sum != 110) return 4;
			if (Label(7) != "big" || Label(null) != null || (Label(null) ?? "nil") != "nil") return 5;
			String n = null; int? len = n?.Length; if (len != null || (n?.Length ?? -1) != -1 || t.mRoot?.mLeft?.mLeft?.mKey != 1) return 6;
			using (let h = new Handle()) { if (Handle.sOpen != 1) return 7; defer:: delete h; } if (Handle.sOpen != 0) return 8;
			int? a = 3, b = null; a += 2; let c = a + b; if (c.HasValue || a != 5 || !(a > 4) || b > 1) return 9;
			(int, (bool ok, String s)) nest = (1, (true, "q")); if (!nest.1.ok || nest.1.s != "q") return 10; var cpy = nest; cpy.1.ok = false; return nest.1.ok && nest != cpy ? 0 : 11;
		}
	}
}

namespace P9
{
	// constants, static constructors, static classes, partial work through extensions, interfaces with static members, enum with base and extension
	interface IShape { static int Corners { get; } float Area(); }
	struct Sq : IShape { public float mS; public this(float s) { mS = s; } public static int Corners => 4; public float Area() => mS * mS; }
	struct Tri : IShape { public float mB, mH; public this(float b, float h) { mB = b; mH = h; } public static int Corners => 3; public float Area() { return mB * mH / 2; } }
	static class Reg
	{
		public const int cMax = 4; public const int cTwice = cMax * 2; public const String cName = "reg"; public const float cHalf = 1.0f / 2;
		public static int[] sAll = new int[cTwice] ~ delete _;
		public static readonly List<String> sNames = new .() { "a", "b" } ~ delete _;
		static int sNext;
		static this() { for (int i < sAll.Count) sAll[i] = i * i; sNext = 100; }
		public static int Next { get { return sNext++; } set { sNext = value; } }
		public static float Total<T>(T[] a) where T : IShape { float f = 0; for (let s in a) f += s.Area(); return f * T.Corners; }
	}
	enum Day : uint8 { Mon = 1, Tue, Wed, Sun = 7, Last = Sun; public bool Free => this == .Sun; public Day Next => this == .Sun ? .Mon : (.)(this.Underlying + 1); }
	extension Day { public static int Count => 4; public StringView Short { get { switch (this) { case .Mon: return "M"; case .Tue, .Wed: return "TW"; default: return "S"; } } } }
	[AllowDuplicates] enum Fl { None, A = 1, B = 2, C = 4, AB = A | B, All = AB | C }
	extension String { public int Vowels() { int n = 0; for (let c in this.RawChars) if ("aeiou".Contains(c)) n++; return n; } }
	extension List<T> { public T Second => this[1]; public void AddTwice(T t) { Add(t); Add(t); } }
	extension Int32 { public int32 Cube() => this * this * this; }
	class Program
	{
		const int[?] cPrimes = .(2, 3, 5, 7); const StringView[2] cWords = .("no", "yes"); static int sHits = cPrimes.Count; const int8 cNeg = -5; const char8 cNext = 'a' + 1;
		public static int RunAll()
		{
			if (Reg.sAll[7] != 49 || Reg.cTwice != 8 || Reg.cName.Length != 3 || Reg.sNames.Second != "b" || Reg.cHalf != 0.5f) return 1;
			if (Reg.Next != 100 || Reg.Next++ != 101 || (Reg.Next += 4) == 0) return 2;
			if (Reg.Total(scope Sq[](.(2), .(1))) != 20 || Reg.Total<Tri>(scope .(.(2, 3))) != 9) return 3;
			var d = Day.Wed; if (d.Free || Day.Last != .Sun || ((Day)2).Next != .Wed || Day.Sun.Next != .Mon || Day.Count != 4 || d.Short != "TW" || (uint8)Day.Last != 7) return 4;
			Fl f = .A | .C; f &= ~.A; if (f != .C || Fl.All != (Fl)7 || f.HasFlag(.A) || !Fl.AB.HasFlag(.B)) return 5; if (f case .C) { } else return 6;
			let s = scope String("education"); if (s.Vowels() != 5 || ((int32)3).Cube() != 27) return 7; let l = scope List<int>(); l.AddTwice(4); if (l.Second != 4) return 8;
			int sum = 0; for (let p in cPrimes) sum += p; if (sum != 17 || cWords[1] != "yes" || sHits != 4 || cNeg + 5 != 0 || cNext != 'b') return 9;
			switch (sum) { case 0...9: return 10; case 17: break; default: return 11; } switch (sum) { case Reg.cMax, Reg.cTwice: return 12; case let x when x > 20: return 13; case let x: if (x != 17) return 14; }
			return 0;
		}
	}
}

namespace P10
{
	// memory: pointers, fixed arrays in structs, spans, alloc kinds, unions by hand, a ring buffer, sized arrays by value
	struct Header { public int32 mSize; public uint8[4] mTag; public int16 mKind; }
	struct Ring<T, N> where N : const int
	{
		T[N] mBuf; int mHead, mLen;
		public int Cap => N;
		public int Len => mLen;
		public bool Push(T t) mut { if (mLen == N) return false; mBuf[(mHead + mLen) % N] = t; mLen++; return true; }
		public Result<T> Pop() mut { if (mLen == 0) return .Err; let t = mBuf[mHead]; mHead = (mHead + 1) % N; mLen--; return t; }
	}
	[Union] struct Conv { public float mF; public uint32 mU; }
	class Arena { uint8* mMem; int mAt, mSize; public this(int n) { mMem = new uint8[n]*; mSize = n; } public ~this() { delete mMem; } public void* Take(int n) { let p = mMem + mAt; mAt += (n + 7) & ~7; return mAt <= mSize ? p : null; } public T* New<T>() where T : struct { let p = (T*)Take(sizeof(T)); if (p != null) *p = default; return p; } }
	class Program
	{
		static void Rev<T>(Span<T> s) { for (int i < s.Length / 2) { let j = s.Length - 1 - i; let t = s[i]; s[i] = s[j]; s[j] = t; } }
		static int Len(char8* p) { var p; int n = 0; while (*(p++) != 0) n++; return n; }
		static int[4] Make(int a) { int[4] r = ?; for (var v in ref r) v = a + @v.Index; return r; }
		public static int RunAll()
		{
			Header h = default; h.mTag = .(1, 2, 3, 4); h.mTag[1]++; Header* p = &h; p.mKind = 9; (*p).mSize = 77; if (h.mKind != 9 || p.mTag[1] != 3 || h.mSize != 77) return 1;
			Ring<int, 3> r = .(); for (int i < 5) r.Push(i); if (r.Len != 3 || r.Cap != 3 || r.Pop().Value != 0 || !r.Push(8)) return 2; int acc = 0; while (r.Pop() case .Ok(let v)) acc = acc * 10 + v; if (acc != 128) return 3;
			Conv c; c.mU = 0; c.mF = 1.0f; if (c.mU != 0x3F800000) return 4; float f = 2; if (*(uint32*)&f != 0x40000000) return 5;
			int[] a = scope .(1, 2, 3, 4, 5); Rev<int>(a); Rev<int>(.(a, 1, 3)); if (a[0] != 5 || a[1] != 2 || a[3] != 4) return 6; Span<int> sp = .(a, 2); if (sp.Length != 3 || sp[^1] != 1 || a[1...2].Length != 2) return 7;
			if (Len("hello") != 5) return 8; let m = Make(3); var m2 = m; m2[0] = 0; if (m[0] != 3 || m2[3] != 6 || m.Count != 4) return 9;
			let ar = scope Arena(64); let x = ar.New<Header>(), y = ar.New<int>(); *y = 5; x.mSize = 4; if (*y != 5 || ar.Take(100) != null) return 10;
			int* q = scope int[3]*; q[0] = 7; q[1] = 8; q[2] = 9; int* e = q + 2; if (*e != 9 || e - q != 2 || q[1] != 8 || e < q) return 11; int** pp = &q; **pp = 1; if (q[0] != 1) return 12;
			uint8[] raw = new uint8[4](1, 0, 0, 0); defer delete raw; if (*(int32*)&raw[0] != 1) return 13; int[,] g = scope int[2, 3]; g[1, 2] = 6; if (g.GetLength(0) != 2 || g[1, 2] != 6 || g.Count != 6) return 14;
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
		if (P7.Program.RunAll() != 0) { Console.WriteLine("P7: {}", P7.Program.RunAll()); return 7; }
		if (P8.Program.RunAll() != 0) { Console.WriteLine("P8: {}", P8.Program.RunAll()); return 8; }
		if (P9.Program.RunAll() != 0) { Console.WriteLine("P9: {}", P9.Program.RunAll()); return 9; }
		if (P10.Program.RunAll() != 0) { Console.WriteLine("P10: {}", P10.Program.RunAll()); return 10; }
		return 0;
	}
}
