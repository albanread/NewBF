// expect: 0
// N40: ordinary programs that the checks must take.
using System.Collections;
using System;

namespace P1
{
	// flow: nested conditions, switch with when and fallthrough, labels, initialisation by every path
	class Program
	{
		enum Op { Add, Sub, Mul, Neg }
		static int Eval(Op op, int a, int b)
		{
			int r;
			switch (op)
			{
			case .Add: r = a + b;
			case .Sub: r = a - b;
			case .Mul: r = a * b;
			case .Neg: r = -a;
			}
			return r;
		}
		static StringView Size(int n)
		{
			switch (n)
			{
			case 0: return "none";
			case 1, 2, 3: return "few";
			case let x when x < 0: return "minus";
			case 4: fallthrough;
			case 5: return "some";
			default:
			}
			return "many";
		}
		static bool Find(int[,] m, int want, out int row, out int col)
		{
			for (row = 0; row < m.GetLength(0); row++)
				for (col = 0; col < m.GetLength(1); col++)
					if (m[row, col] == want)
						return true;
			row = -1; col = -1;
			return false;
		}
		static int Count(StringView s)
		{
			int vowels = 0;
			for (char8 c in s.RawChars)
			{
				switch (c)
				{
				case 'a', 'e', 'i', 'o', 'u': vowels++;
				case ' ': continue;
				case '!': break;
				default: if (c == '.') return vowels;
				}
			}
			return vowels;
		}
		public static int RunAll()
		{
			if (Eval(.Add, 2, 3) != 5 || Eval(.Sub, 2, 3) != -1 || Eval(.Mul, 2, 3) != 6 || Eval(.Neg, 2, 0) != -2) return 1;
			if (Size(0) != "none" || Size(2) != "few" || Size(-4) != "minus" || Size(4) != "some" || Size(9) != "many") return 2;
			let m = scope int[2, 3]; m[1, 2] = 7;
			if (!Find(m, 7, let r, let c) || r != 1 || c != 2) return 3;
			if (Find(m, 8, var r2, ?) || r2 != -1) return 4;
			if (Count("a quick! one. more") != 5) return 5;
			int n = 0;
			Outer: for (int i < 10)
			{
				for (int j < 10)
				{
					if (j == 3) continue Outer;
					if (i == 2) break Outer;
					n++;
				}
			}
			if (n != 6) return 6;
			int k; int step = 0;
			repeat { k = step; step++; } while (step < 4);
			if (k != 3) return 7;
			int w;
			if (n > 3) { if (k == 3) w = 1; else w = 2; } else { w = 3; }
			bool big = n > 5 && (k < 4 || n == 0);
			int z = big ? (w == 1 ? 10 : 20) : 30;
			if (z != 10) return 8;
			do { if (z == 10) break; return 9; }
			while (true) { z--; if (z < 5) break; }
			return z - 4;
		}
	}
}

namespace P2
{
	// classes: virtual, abstract, override, base calls, protected access, sealed, static constructor
	abstract class Shape
	{
		protected int mSides;
		protected static int sMade;
		protected this(int sides) { mSides = sides; sMade++; }
		public abstract float Area { get; }
		public virtual void Name(String s) { s.Append("shape"); }
		public int Sides => mSides;
		protected virtual int Weight() => mSides * 10;
		public int Total() { return Weight() + 1; }
		public static int Made => sMade;
	}
	class Rect : Shape
	{
		protected float mW, mH;
		public this(float w, float h) : base(4) { mW = w; mH = h; }
		public override float Area => mW * mH;
		public override void Name(String s) { base.Name(s); s.Append("/rect"); }
		protected override int Weight() { return base.Weight() + 5; }
		public bool Wider(Rect other) { return mW > other.mW && other.mSides == mSides; }
	}
	sealed class Square : Rect
	{
		public this(float a) : base(a, a) { }
		public override void Name(String s) { s.Append("square<"); base.Name(s); s.Append(">"); }
		public new int Sides => 4 + mSides - mSides;
		public int Both(Rect r) => Weight() + (int)r.Area;
	}
	class Config
	{
		public static int sA;
		public static readonly int sB = 3;
		static this() { sA = sB * 2; }
		static ~this() { sA = 0; }
	}
	class Program
	{
		public static int RunAll()
		{
			Shape[2] all = .(scope Rect(2, 3), scope Square(2));
			float sum = 0;
			for (let s in all) sum += s.Area;
			if (sum != 10) return 1;
			let n = scope String();
			all[1].Name(n);
			if (n != "square<shape/rect>") return 2;
			if (all[0].Total() != 46 || all[1].Sides != 4) return 3;
			if (!((Rect)all[0]).Wider((Rect)all[1]) && Shape.Made == 2) {} else return 4;
			if (let q = all[1] as Square) { if (q.Both(q) != 49) return 5; } else return 6;
			if (all[0] is Square || !(all[1] is Rect)) return 7;
			if ((all[0] as Square) != null) return 8;
			if (Config.sA != 6) return 9;
			Object o = all[0];
			if (o.GetType() != typeof(Rect) || o.GetType() == typeof(Shape)) return 10;
			return 0;
		}
	}
}

namespace P3
{
	// generics with constraints, operators in them, static members, nested instances
	interface IHasKey<K> { K Key { get; } }
	class Ent : IHasKey<int>, IHashable { public int mId; public this(int i) { mId = i; } public int Key => mId; public int GetHashCode() => mId; }
	struct Pair<A, B> { public A a; public B b; public this(A x, B y) { a = x; b = y; } public Pair<B, A> Flip() => .(b, a); }
	class Cache<K, V> where K : IHashable where V : class
	{
		Dictionary<K, V> mMap = new .() ~ DeleteDictionaryAndValues!(_);
		public int mHits;
		public void Put(K k, V v) { mMap[k] = v; }
		public V Get(K k) { if (mMap.TryGetValue(k, let v)) { mHits++; return v; } return null; }
	}
	static class Algo
	{
		public static T Max<T>(T a, T b) where bool : operator T < T { return a < b ? b : a; }
		public static T Sum<T>(params Span<T> all) where T : operator T + T { T t = default; for (let v in all) t = t + v; return t; }
		public static K KeyOf<T, K>(T t) where T : IHasKey<K> => t.Key;
		public static void Swap<T>(ref T a, ref T b) { T t = a; a = b; b = t; }
		public static bool Same<T>(T a, T b) where bool : operator T == T => a == b;
		public static R Fold<T, R>(List<T> l, R start, delegate R(R, T) f) { R r = start; for (let v in l) r = f(r, v); return r; }
		public static int Size<T>() => sizeof(T);
		public static T Make<T>() where T : new, class => new T();
	}
	class Plain { public int mN = 8; }
	class Ring<T, TCount> where TCount : const int { T[TCount] mData; int mAt; public void Add(T v) { mData[mAt++ % TCount] = v; } public T this[int i] => mData[i]; public int Cap => TCount; }
	class Program
	{
		public static int RunAll()
		{
			if (Algo.Max(3, 9) != 9 || Algo.Max(2.5f, 1f) != 2.5f || Algo.Max('a', 'c') != 'c') return 1;
			if (Algo.Sum(1, 2, 3) != 6 || Algo.Sum<float>(1.5f, 2) != 3.5f) return 2;
			let e = scope Ent(5);
			if (Algo.KeyOf<Ent, int>(e) != 5) return 3;
			int a = 1, b = 2; Algo.Swap(ref a, ref b); if (a != 2 || b != 1) return 4;
			let p = Pair<int, StringView>(7, "x").Flip();
			if (p.a != "x" || p.b != 7) return 5;
			Pair<Pair<int, int>, bool> deep = .(.(1, 2), true); if (deep.a.b != 2 || !deep.b) return 6;
			let c = scope Cache<int, String>(); c.Put(1, new String("one"));
			if (c.Get(1) != "one" || c.Get(2) != null || c.mHits != 1) return 7;
			if (!Algo.Same("a", "a") || Algo.Same(1, 2)) return 8;
			let l = scope List<int>() { 1, 2, 3 };
			if (Algo.Fold<int, int>(l, 10, scope (r, v) => r + v) != 16) return 9;
			if (Algo.Size<int16>() != 2 || Algo.Size<Pair<int32, int32>>() != 8) return 10;
			let m = Algo.Make<Plain>(); defer delete m; if (m.mN != 8) return 11;
			let r = scope Ring<int, const 3>(); for (int i < 5) r.Add(i);
			if (r[0] != 3 || r[2] != 2 || r.Cap != 3) return 12;
			return 0;
		}
	}
}

namespace P4
{
	// constants and literals into every integer size; char and enum arithmetic
	class Program
	{
		enum Level : uint8 { Low = 1, Mid, High = 10, Top = High + 5 }
		enum Flags { None = 0, A = 1, B = _*2, C = _*2, AB = A | B, All = AB | C }
		const int8 cI8 = -128; const uint8 cU8 = 0xFF; const int16 cI16 = 1 << 14; const uint16 cU16 = 65535;
		const int32 cI32 = int32.MinValue; const uint32 cU32 = 0xFFFF_FFFF; const int64 cI64 = 0x7FFF_FFFF_FFFF_FFFF; const uint64 cU64 = uint64.MaxValue;
		const char8 cNext = 'a' + 1; const int cLen = 'z' - 'a' + 1;
		static void Take8(uint8 v, ref int sum) { sum += v; }
		static void Take16(int16 v, ref int sum) { sum += v; }
		public static int RunAll()
		{
			int sum = 0;
			Take8(200, ref sum); Take8(cU8 & 0x0F, ref sum); Take16(-5, ref sum); Take16(cI8, ref sum);
			if (sum != 200 + 15 - 5 - 128) return 1;
			uint8 b = 250; b += 10; if (b != 4) return 2;
			b = (uint8)(b * 100); if (b != 144) return 3;
			int16 s = 1000; s *= 2; s -= 1; s++; s >>= 1; if (s != 1000) return 4;
			int8 i8 = 100; i8 = (int8)(i8 + 100); if (i8 != -56) return 5;
			uint32 u = 5; int32 neg = -3; int64 mix = (int64)u + neg; if (mix != 2) return 6;
			u <<= 30; if (u != 0x4000_0000) return 7;
			uint64 big = cU64; big >>= 60; if (big != 15) return 8;
			char8 c = 'x'; c++; c -= 2; if (c != 'w') return 9;
			char8 up = (char8)(c - 'a' + 'A'); if (up != 'W') return 10;
			if (c >= 'a' && c <= 'z' && cNext == 'b' && cLen == 26) {} else return 11;
			int digit = '7' - '0'; if (digit != 7) return 12;
			char32 wide = 'é'; if ((int)wide != 0xE9) return 13;
			Level v = .Low; v++; if (v != .Mid) return 14;
			if (Level.Top != (Level)15 || v.Underlying != 2 || (int)Level.High - (int)v != 8) return 15;
			v = (Level)((uint8)v + 8); if (v != .High) return 16;
			Flags f = .A; f |= .C; if (f != (.A | .C) || !f.HasFlag(.C) || f.HasFlag(.B)) return 17;
			f &= ~.A; if (f != .C || (f & .AB) != 0 || Flags.All != (.A | .B | .C)) return 18;
			if (cI32 + 1 >= 0 || cI64 < 0 || cI16 != 16384 || (int)cU16 + 1 != 65536) return 19;
			float fl = 1; double d = 2; fl += 3; d *= fl; if (d != 8) return 20;
			d = 7 / 2; if (d != 3) return 21;
			d = 7 / 2.0; if (d != 3.5) return 22;
			int bin = 0b1011, oct = 0o17; if (bin != 11 || oct != 15) return 23;
			let t = true ? 1 : 2; uint8 pick = t == 1 ? 3 : 4; if (pick != 3) return 24;
			int[] arr = scope int[](1, 2, 3); uint8 ix = 1; if (arr[ix] + arr[ix + 1] != 5) return 25;
			return 0;
		}
	}
}

namespace P5
{
	// operators, conversions, indexers, custom enumerators, comparisons
	struct Vec : IEquatable<Vec>
	{
		public float x, y;
		public this(float x, float y) { this.x = x; this.y = y; }
		public this() { this = default; }
		public static Vec operator +(Vec a, Vec b) => .(a.x + b.x, a.y + b.y);
		public static Vec operator -(Vec a) => .(-a.x, -a.y);
		[Commutable] public static Vec operator *(Vec a, float k) => .(a.x * k, a.y * k);
		public static float operator |(Vec a, Vec b) => a.x * b.x + a.y * b.y;
		public static bool operator ==(Vec a, Vec b) => a.x == b.x && a.y == b.y;
		public static bool operator !=(Vec a, Vec b) => !(a == b);
		public static int operator <=>(Vec a, Vec b) => a.Len <=> b.Len;
		public void operator +=(Vec b) mut { x += b.x; y += b.y; }
		public static explicit operator float(Vec a) => a.Len;
		public static implicit operator Vec(int n) => .(n, n);
		public float Len => Math.Sqrt(x * x + y * y);
		public bool Equals(Vec o) => this == o;
		public float this[int i] { get => i == 0 ? x : y; set mut { if (i == 0) x = value; else y = value; } }
	}
	class Grid
	{
		int[12] mCells;
		public int this[int x, int y] { get { return mCells[y * 4 + x]; } set { mCells[y * 4 + x] = value; } }
		public int this[StringView name] => name.Length;
		public struct Walker : IEnumerator<int> { Grid mG; int mAt = -1; public this(Grid g) { mG = g; }
			public Result<int> GetNext() mut { if (++mAt >= 12) return .Err; return mG.mCells[mAt]; } }
		public Walker GetEnumerator() => .(this);
	}
	class Program
	{
		public static int RunAll()
		{
			Vec a = .(3, 4), b = .(1, 1);
			if ((a + b).x != 4 || (-a).y != -4 || (a * 2).x != 6 || (2 * a).y != 8 || (a | b) != 7) return 1;
			a += b; if (a != Vec(4, 5)) return 2;
			a = a + -b; if (!a.Equals(.(3, 4)) || (float)a != 5) return 3;
			if (!(b < a) || a <= b || a < b) return 4;
			Vec c = 2; if (c.y != 2) return 5;
			c[0] = 9; c[1] += 1; if (c.x != 9 || c[1] != 3) return 6;
			Vec z = .(); if (z != default || z.Len != 0) return 7;
			let g = scope Grid(); g[1, 2] = 5; g[1, 2]++; g[0, 0] -= 2;
			if (g[1, 2] != 6 || g["abc"] != 3) return 8;
			int sum = 0, n = 0; for (let v in g) { sum += v; n++; }
			if (sum != 4 || n != 12) return 9;
			Vec[] many = scope .[2](a, .(0, 1)); Array.Sort(many, scope (l, r) => l <=> r);
			if (many[0].y != 1 || many[1].x != 3) return 10;
			Vec? maybe = null; if (maybe.HasValue || maybe?.x != null) return 11;
			maybe = a; if (maybe.Value.x != 3 || maybe == null) return 12;
			return 0;
		}
	}
}

namespace P6
{
	// defer, scopes, destructors, order of initialisation
	class Log { public static String sText = new .() ~ delete _; public static void Add(StringView s) { sText.Append(s); } public static bool Is(StringView s) { bool r = sText == s; if (!r) Console.WriteLine(sText); sText.Clear(); return r; } }
	class Part { int mN; public this(int n) { mN = n; Log.Add(scope $"+{n}"); } public ~this() { Log.Add(scope $"-{mN}"); } }
	class Whole { Part mA = new .(1) ~ delete _; Part mB ~ delete _; public this(bool two) { if (two) mB = new Part(2); Log.Add("w"); } public ~this() { Log.Add("~"); } }
	class Program
	{
		static int Early(int n)
		{
			defer Log.Add("d");
			if (n == 0) return 1;
			defer { Log.Add("e"); Log.Add("f"); }
			if (n == 1) return 2;
			for (int i < 3) { defer Log.Add("i"); if (i == 1) break; }
			return 3;
		}
		static void Args(int n) { int k = n; defer Show(k); k = 99; }
		static void Show(int n) { Log.Add(scope $"{n}"); }
		mixin Twice(var v) { v * 2 }
		mixin Guard(int v) { if (v < 0) return -1; v }
		static int Guarded(int n) { int r = Guard!(n); return r + Twice!(n); }
		public static int RunAll()
		{
			{ let w = scope Whole(true); Log.Add("."); }
			if (!Log.Is("+1+2w.~-2-1")) return 1;
			{ let w = new Whole(false); delete w; }
			if (!Log.Is("+1w~-1")) return 2;
			if (Early(0) != 1 || !Log.Is("d")) return 3;
			if (Early(1) != 2 || !Log.Is("efd")) return 4;
			if (Early(2) != 3 || !Log.Is("iiefd")) return 5;
			Args(7); if (!Log.Is("7")) return 6;
			if (Guarded(3) != 9 || Guarded(-2) != -1) return 7;
			if (true) { scope Part(5); Log.Add("x"); }
			if (!Log.Is("+5x-5")) return 8;
			Part p = scope .(6); p = null; Log.sText.Clear();
			int v = 0; { defer { v += 1; } v = 10; } if (v != 11) return 9;
			return 0;
		}
	}
}

namespace P7
{
	// tuples, named and default arguments, params, out of every kind, ref locals and returns
	struct Box { public int a; public int b; }
	class Program
	{
		static (int q, int r) Div(int a, int b) => (a / b, a % b);
		static int Opt(int a, int b = 5, StringView s = "xy", bool neg = false) { int r = a * b + s.Length; return neg ? -r : r; }
		static int Sum(params int[] v) { int s = 0; for (let x in v) s += x; return s; }
		static void Fill(out Box b) { b = .() { a = 1, b = 2 }; }
		static void Parts(out int a, out String s, String into) { a = 4; into.Append("in"); s = into; }
		static bool Half(int n, out int h) { if (n % 2 != 0) { h = 0; return false; } h = n / 2; return true; }
		static ref int Larger(ref int a, ref int b) { if (a > b) return ref a; return ref b; }
		static void Bump(ref Box b) { b.a++; b.b--; }
		static (int, (StringView, bool)) Deep() => (1, ("d", true));
		public static int RunAll()
		{
			let d = Div(17, 5); if (d.q != 3 || d.r != 2 || d.0 != 3) return 1;
			(int q, int r) = Div(9, 4); if (q != 2 || r != 1) return 2;
			var (x, y) = Div(8, 3); x += y; if (x != 4) return 3;
			(q, r) = (r, q); if (q != 1 || r != 2) return 4;
			let (n, rest) = Deep(); if (n != 1 || !rest.1 || rest.0 != "d") return 5;
			if (Opt(2) != 12 || Opt(2, 3) != 8 || Opt(2, neg: true) != -12 || Opt(1, s: "", b: 2) != 2) return 6;
			if (Sum() != 0 || Sum(4) != 4 || Sum(1, 2, 3) != 6 || Sum(params scope int[](5, 6)) != 11) return 7;
			Fill(let b1); Box b2; Fill(out b2); if (b1.b != 2 || b2.a != 1) return 8;
			Parts(var a, let s, scope String()); a++; if (a != 5 || s != "in") return 9;
			if (Half(10, let h) && h == 5 && !Half(3, ?)) {} else return 10;
			int m = 3, k = 8; Larger(ref m, ref k) = 0; if (k != 0 || m != 3) return 11;
			ref int big = ref Larger(ref m, ref k); big += 4; if (m != 7) return 12;
			Box[3] bs = .(); Bump(ref bs[1]); ref Box rb = ref bs[2]; rb.a = 6; Bump(ref rb);
			if (bs[1].b != -1 || bs[2].a != 7) return 13;
			let l = scope List<(int id, StringView name)>(); l.Add((1, "a")); l.Add((2, "bb"));
			int t = 0; for (let (id, name) in l) t += id * name.Length; if (t != 5) return 14;
			for (let e in l) t -= e.id; if (t != 2 || l[1].name != "bb") return 15;
			if ((1, 2) != (1, 2) || (1, 2) == (2, 1)) return 16;
			return 0;
		}
	}
}

namespace P8
{
	// interfaces: several, generic, explicit, with defaults, static members, on structs; boxing
	interface INamed { void GetName(String s); int Rank => 1; }
	interface IScored { int Score { get; set; } }
	interface IBoth : INamed { int Extra(); }
	interface IConv<T> { T To(); }
	interface IMaker { static Self Make(int n); }
	class Hero : IBoth, IScored, IConv<int>, IConv<String>
	{
		public int Score { get; set; }
		public void GetName(String s) { s.Append("hero"); }
		public int Extra() => Score + 1;
		int IConv<int>.To() => Score;
		String IConv<String>.To() => "as text";
		public int Rank => 7;
	}
	struct Dot : INamed, IScored, IMaker, IDisposable
	{
		int mS; public static int sFreed;
		public int Score { get { return mS; } set mut { mS = value; } }
		public void GetName(String s) { s.Append("dot"); }
		public static Dot Make(int n) { Dot d = default; d.mS = n; return d; }
		public void Dispose() { sFreed++; }
	}
	class Program
	{
		static int Grade<T>(T t) where T : INamed, IScored { let s = scope String(); t.GetName(s); return s.Length * 10 + t.Score; }
		static T New<T>(int n) where T : IMaker => T.Make(n);
		static int Conv(IConv<int> c) => c.To();
		static void Up(IScored s) { s.Score = s.Score + 1; }
		public static int RunAll()
		{
			let h = scope Hero() { Score = 3 };
			INamed n = h; IBoth b = h; IScored sc = h;
			Up(h); sc.Score += 2;
			if (h.Score != 6 || b.Extra() != 7 || n.Rank != 7) return 1;
			if (Grade(h) != 46 || Grade(New<Dot>(5)) != 35) return 2;
			if (Conv(h) != 6 || ((IConv<String>)h).To() != "as text") return 3;
			IScored boxed = scope box New<Dot>(2); Up(boxed); if (boxed.Score != 3) return 4;
			if (n is IScored && (n as IScored).Score == 6) {} else return 5;
			Object o = h; if (let q = o as INamed) { let s = scope String(); q.GetName(s); if (s != "hero") return 6; } else return 7;
			if (o is IDisposable) return 8;
			using (let d = New<Dot>(1)) { if (d.Score != 1) return 9; }
			if (Dot.sFreed != 1) return 10;
			INamed[2] all = .(h, scope box Dot()); int total = 0; for (let x in all) total += x.Rank; if (total != 8) return 11;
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
		return 0;
	}
}
