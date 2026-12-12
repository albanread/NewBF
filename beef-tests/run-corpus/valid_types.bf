// expect: 0
// N40: ordinary programs that were refused: constants as array lengths, tuples, nullables, generic mixins, functions in tables.
using System.Collections;
using System;

namespace P1
{
	class Program
	{
		const int8 cLow = -128;
		const uint8 cHigh = 0xFF;
		const int16 cMask = 0x7FFF;
		const uint32 cBig = 0xFFFFFFFF;
		const uint64 cHuge = 0xFFFFFFFFFFFFFFFF;
		const int64 cMin = -0x7FFFFFFFFFFFFFFF - 1;
		const int cSize = 4 * 3;
		const char8 cA = 'a';
		const float cPi = 3.14159f;
		const double cE = 2.718281828;

		static int32 Wrap(uint8 b) { return b; }
		static int64 Widen(int32 a) => a;
		static float ToF(int32 i) => i;

		public static int Run()
		{
			int8 a = 127;
			a = -1;
			uint8 b = 255;
			int16 c = -32768;
			uint16 d = 65535;
			int32 e = 0x7FFFFFFF;
			uint32 f = 4000000000;
			int64 g = 9223372036854775807;
			uint64 h = 18446744073709551615;
			char8 ch = 'z';
			char16 w = 'z';
			char32 u = 'z';
			b += 2;
			if (b != 1) return 1;
			a--;
			if (a != -2) return 2;
			c = (int16)(c + 1);
			if (c != -32767) return 3;
			d &= 0xFF;
			if (d != 255) return 4;
			d <<= 4;
			if (d != 4080) return 5;
			if (e + 1 > 0 && (int64)e + 1 < 0) return 6;
			if (f / 2 != 2000000000) return 7;
			if (g != int64.MaxValue || h != uint64.MaxValue) return 8;
			if (cLow != int8.MinValue || cHigh != uint8.MaxValue) return 9;
			if (cMin != int64.MinValue) return 10;
			if (Wrap(cHigh) != 255 || Widen(e) != 2147483647) return 11;
			if (ch - 'a' != 25) return 12;
			ch = 'a' + 3;
			if (ch != 'd') return 13;
			ch += 1;
			if (ch != 'e') return 14;
			if ((int)w != (int)u) return 15;
			int[cSize] arr = .();
			arr[cSize - 1] = 5;
			if (arr.Count != 12 || arr[11] != 5) return 16;
			float q = 1;
			q += 2;
			q *= 0.5f;
			if (q != 1.5f) return 17;
			double dd = q;
			dd = dd + 1;
			if (dd != 2.5) return 18;
			if (ToF(3) != 3) return 19;
			int32 sh = 1 << 4;
			sh |= 3;
			sh ^= 1;
			if (sh != 18) return 20;
			uint8 m = (uint8)(sh % 7);
			if (m != 4) return 21;
			if ((cA + 1) != 'b') return 22;
			int8 neg = -(int8)5;
			if (neg != -5) return 23;
			uint8 inv = ~(uint8)0x0F;
			if (inv != 0xF0) return 24;
			return 0;
		}
	}
}

namespace P2
{
	interface IShape { float Area { get; } void Scale(float by); StringView Name => "shape"; }
	struct Square : IShape
	{
		public float mSide;
		public this(float side) { mSide = side; }
		public float Area => mSide * mSide;
		public void Scale(float by) mut { mSide *= by; }
		public StringView Name => "square";
	}
	class Disc : IShape
	{
		public float mR;
		public this(float r) { mR = r; }
		public float Area { get { return 3 * mR * mR; } }
		public void Scale(float by) { mR *= by; }
	}
	static class Shapes
	{
		public static float Total<T>(Span<T> items) where T : IShape
		{
			float sum = 0;
			for (let s in items)
				sum += s.Area;
			return sum;
		}
		public static void Grow<T>(ref T s, float by) where T : IShape, struct { s.Scale(by); }
		public static T Largest<T>(List<T> l) where T : IShape
		{
			T best = default;
			float most = -1;
			for (var s in l)
			{
				let a = s.Area;
				if (a > most) { most = a; best = s; }
			}
			return best;
		}
	}
	class Program
	{
		public static int Run()
		{
			Square[3] sq = .(.(1), .(2), .(3));
			if (Shapes.Total(Span<Square>(&sq[0], 3)) != 14) return 1;
			Shapes.Grow(ref sq[1], 4);
			if (sq[1].mSide != 8) return 2;
			let l = scope List<IShape>();
			l.Add(scope Disc(2));
			l.Add(scope Disc(5));
			if (Shapes.Largest(l).Area != 75) return 3;
			IShape d = l[0];
			d.Scale(2);
			if (d.Area != 48) return 4;
			if (d.Name != "shape" || sq[0].Name != "square") return 5;
			List<Square> ls = scope .();
			for (let s in sq) ls.Add(s);
			if (Shapes.Largest(ls).mSide != 8) return 6;
			return 0;
		}
	}
}

namespace P3
{
	class Program
	{
		static (int min, int max) Range(int[] a)
		{
			(int min, int max) r = (a[0], a[0]);
			for (int v in a)
			{
				if (v < r.min) r.min = v;
				if (v > r.max) r.max = v;
			}
			return r;
		}
		static int? Find(int[] a, int what)
		{
			for (let i < a.Count)
				if (a[i] == what)
					return i;
			return null;
		}
		static (String, int)? Pair(String s, bool give)
		{
			if (!give) return null;
			return (s, s.Length);
		}
		public static int Run()
		{
			int[] a = scope int[](5, 2, 8, 1);
			let r = Range(a);
			if (r.min != 1 || r.max != 8) return 1;
			(var lo, let hi) = Range(a);
			lo++;
			if (lo + hi != 10) return 2;
			int? i = Find(a, 8);
			if (!i.HasValue || i.Value != 2) return 3;
			if (Find(a, 7) != null) return 4;
			int j = Find(a, 7) ?? -1;
			if (j != -1) return 5;
			if (Find(a, 2) == 1 && i > 1) { } else return 6;
			int? sum = i + 3;
			if (sum != 5) return 7;
			sum = null;
			sum = sum + 1;
			if (sum.HasValue) return 8;
			let q = Pair("abcd", true);
			if (q == null || q.Value.1 != 4) return 9;
			var (x, y) = (3, "t");
			if (x != 3 || y.Length != 1) return 10;
			(int, float) t = (1, 2);
			t.1 += 0.5f;
			if (t.0 + t.1 != 3.5f) return 11;
			(int a, int b) sw = (1, 2);
			(sw.a, sw.b) = (sw.b, sw.a);
			if (sw.a != 2 || sw.b != 1) return 12;
			return 0;
		}
	}
}

namespace P4
{
	class Program
	{
		static mixin Swap<T>(T a, T b) where T : var { let t = a; a = b; b = t; }
		static mixin Max(var a, var b) { (a > b) ? a : b }
		static mixin Check(bool cond, int code) { if (!cond) return code; }
		static mixin Get(Dictionary<String, int> d, String k) { if (!d.TryGetValue(k, var v)) return -1; v }
		static int Look(Dictionary<String, int> d, String k)
		{
			int x = Get!(d, k);
			return x * 2;
		}
		static Result<int> Parse(StringView s)
		{
			int v = Try!(int.Parse(s));
			return v + 1;
		}
		public static int Run()
		{
			int a = 1, b = 2;
			Swap!(a, b);
			Check!(a == 2 && b == 1, 1);
			String s = "x", t = "y";
			Swap!(s, t);
			Check!(s == "y", 2);
			Check!(Max!(3, 4) == 4, 3);
			Check!(Max!(2.5f, 1) == 2.5f, 4);
			let d = scope Dictionary<String, int>();
			d["k"] = 21;
			Check!(Look(d, "k") == 42, 5);
			Check!(Look(d, "no") == -1, 6);
			if (Parse("41") case .Ok(let n)) Check!(n == 42, 7); else return 8;
			if (Parse("q") case .Ok) return 9;
			mixin Clamp(int v, int lo, int hi) { Math.Min(Math.Max(v, lo), hi) }
			Check!(Clamp!(50, 0, 10) == 10, 10);
			Check!(Clamp!(-5, 0, 10) == 0, 11);
			return 0;
		}
	}
}

namespace P5
{
	class Matrix<T, N> where T : struct where N : const int
	{
		T[N * N] mData;
		public ref T this[int r, int c] => ref mData[r * N + c];
		public int Size => N;
	}
	class Cache<K, V> where K : IHashable where V : class, new, delete
	{
		Dictionary<K, V> mMap = new .() ~ { for (let v in _.Values) delete v; delete _; };
		public V Get(K key)
		{
			if (mMap.TryGetValue(key, let v)) return v;
			let n = new V();
			mMap.Add(key, n);
			return n;
		}
		public int Count => mMap.Count;
	}
	class Box { public int mN; public this() { mN = 7; } }
	struct Pair<A, B>
	{
		public A first; public B second;
		public this(A a, B b) { first = a; second = b; }
		public Pair<B, A> Flip() => .(second, first);
		public static Pair<A, B> Make(A a, B b) => Pair<A, B>(a, b);
	}
	class Program
	{
		static T Pick<T>(bool b, T x, T y) => b ? x : y;
		static bool Same<T>(T a, T b) where bool : operator T == T => a == b;
		static T Sum<T>(params T[] a) where T : operator T + T, struct
		{
			T s = default;
			for (let v in a) s = s + v;
			return s;
		}
		public static int Run()
		{
			let m = scope Matrix<int, const 3>();
			m[1, 2] = 5; m[1, 2] += 1;
			if (m[1, 2] != 6 || m.Size != 3) return 1;
			let c = scope Cache<String, Box>();
			c.Get("a").mN++;
			if (c.Get("a").mN != 8 || c.Get("b").mN != 7 || c.Count != 2) return 2;
			let p = Pair<int, String>.Make(3, "x").Flip();
			if (p.first != "x" || p.second != 3) return 3;
			if (Pick(false, 1, 2) != 2 || Pick(true, "a", "b") != "a") return 4;
			if (!Same(3, 3) || Same('a', 'b')) return 5;
			if (Sum(1, 2, 3) != 6 || Sum(0.5f, 0.25f) != 0.75f) return 6;
			return 0;
		}
	}
}

namespace P6
{
	function int Pick(int a, int b);
	public function T Same<T>(T a);

	class Arena
	{
		public int mCount;
		List<void*> mParts = new .() ~ { for (var p in _) Internal.Free(p); delete _; }
		public void* Alloc(int size, int align)
		{
			mCount++;
			let p = Internal.Malloc(size);
			mParts.Add(p);
			return p;
		}
		public void Free(void* p) {}
	}

	class Holder
	{
		public Arena mArena = new .() ~ delete _;
		public this<T>(T v) where T : var : this((int)v, 1) {}
		public this(int a, int b) { mSum = a + b; }
		public int mSum;
		public this() {}
	}

	struct Rect { public int x, y; public this(int x, int y) { this.x = x; this.y = y; } }

	class Outer { public struct Inner { public int v = 3; } public class C { public int w; } }

	class Program
	{
		static int Min(int a, int b) => a < b ? a : b;
		public static int Run()
		{
			int a = 1, b = 2;
			char8*[] names = scope char8*[3];
			names[0] = "x";
			names[2] = "zz";
			if (names.Count != 3 || names[1] != null || names[2][1] != 'z') return 1;
			Rect?[] rs = new Rect?[4];
			defer delete rs;
			if (rs[1] != null) return 2;
			rs[1] = .(1, 2);
			if (rs[1].Value.y != 2 || rs[0] != null) return 3;
			(int, int)[] ps = scope (int, int)[2];
			ps[1] = (4, 5);
			if (ps[1].1 != 5) return 4;
			int** pp = new int*[2]*;
			defer delete pp;
			pp[0] = &a; pp[1] = &b;
			if (*pp[1] != 2) return 5;
			let inn = scope Outer.Inner[2];
			inn[1].v = 8;
			if (inn[1].v != 8) return 6;
			let cs = scope Outer.C[2];
			cs[0] = scope Outer.C(); cs[0].w = 3;
			if (cs[0].w != 3 || cs[1] != null) return 7;
			Pick p = => Min;
			if (p(5, 3) != 3) return 8;
			function int(int, int)[] fs = scope function int(int, int)[2];
			fs[1] = => Min;
			if (fs[1](2, 9) != 2) return 9;
			let h = scope Holder();
			let x = new:(h.mArena) Rect(3, 4);
			if (x.y != 4 || h.mArena.mCount != 1) return 10;
			let h2 = scope Holder((int32)41);
			if (h2.mSum != 42) return 11;
			mixin Keep(int n) { scope:mixin int[n] }
			int[] kept = null;
			if (a == 1) { kept = Keep!:mixin(5); kept[4] = 6; }
			if (kept.Count != 5) return 13;
			return 0;
		}
	}
}

namespace P7
{
	struct V { public int a; public this(int a) { this.a = a; } }
	class Program
	{
		static (int, String) Mk() => (3, "abc");
		public static int Run()
		{
			int n = 4; String s = scope .("ab"); uint8 b = 7;
			let t = (n, s);
			if (t.0 != 4 || t.1.Length != 2) return 1;
			let (p, q) = (s, V(5));
			if (p.Length != 2 || q.a != 5) return 2;
			var (x, y) = (3, "t");
			if (x != 3 || y.Length != 1) return 3;
			let u = (b, n + 1, s.Length, "q", 'c', 1.5f, V(3), true);
			if (u.0 != 7 || u.1 != 5 || u.2 != 2 || u.3.Length != 1 || u.4 != 'c' || u.5 != 1.5f || u.6.a != 3 || !u.7) return 4;
			let w = (name: s, size: n);
			if (w.name.Length != 2 || w.size != 4) return 5;
			let nest = ((1, s), n);
			if ((nest.0).1.Length != 2 || nest.1 != 4) return 6;
			var m = Mk();
			m = (n, s);
			if (m.1.Length != 2) return 7;
			int i = 1, j = 2;
			(i, j) = (j, i);
			if (i != 2 || j != 1) return 8;
			return 0;
		}
	}
}

namespace P8
{
	static { const int cG = 2; }
	class Lim { public const int cMax = 8; public const int cHalf = cMax / 2; }
	struct Buf { public uint8[Lim.cMax + 1] mData; public int32[Lim.cHalf][2] mG; }
	class Program
	{
		const int cSize = 4 * 3;
		static int[cSize] sTab;
		static int Sum(int[cSize] v) { int s = 0; for (let x in v) s += x; return s; }
		static int[cG] Two() => .(5, 6);
		public static int Run()
		{
			const int cL = 3;
			int[cSize] arr = .();
			arr[cSize - 1] = 5;
			int[cL] brr = .(1, 2,);
			int[?] crr = .(1, 2, 3);
			if (Sum(arr) != 5 || brr.Count != 3 || brr[1] != 2 || crr.Count != 3) return 1;
			sTab[11] = 4;
			if (Sum(sTab) != 4 || sizeof(Buf) != 9 + 3 + 32) return 2;
			if (Two()[1] != 6) return 3;
			int8 k = cSize;
			Buf b = default; b.mG[3][1] = 9;
			if (k != 12 || b.mG[3][1] != 9) return 4;
			int[cL]* p = &brr;
			if ((*p)[0] != 1) return 5;
			return 0;
		}
	}
}

namespace P9
{
	class Program
	{
		static bool Same<T>(T a, T b) where bool : operator T < T => a == b;
		static bool Less<T>(T a, T b) where bool : operator T < T { return a < b; }
		public static int Run()
		{
			if (!Same(3, 3) || Same<char8>('a', 'b')) return 5;
			if (!Less(3, 4)) return 6;
			return 0;
		}
	}
}

namespace P10
{
	struct Rect { public int x, y; public this(int x, int y) { this.x = x; this.y = y; } }
	class Outer { public struct Inner { public int v = 3; } public class C { public int w; } }
	class H { public Rect? mR; public Rect?[2] mS; }
	class Program
	{
		static int Min(int a, int b) => a < b ? a : b;
		public static int Run()
		{
			Rect?[] rs = scope Rect?[4];
			rs[1] = Rect(1, 2);
			if (rs[1].Value.y != 2 || rs[0] != null) return 3;
			rs[2] = .(1, 3);
			if (rs[2].Value.y != 3) return 4;
			Rect? q = .(5, 6);
			q = .(7, 8);
			let h = scope H();
			h.mR = .(3, 4);
			h.mS[1] = .(3, 5);
			if (q.Value.x != 7 || h.mR.Value.y != 4 || h.mS[1].Value.y != 5) return 5; int k = P2.Run(); if (k != 0) return 10 + k;
			return 0;
		}
	}
	enum Col { Red, Green }
	enum Sh { case A; case B(int n); }
	class P2 {
		static Col? F(bool b) { if (b) return .Green; return null; }
		static Sh? G(int n) { if (n > 0) return .B(n); return null; }
		static Rect? R(int n) { if (n > 0) return .(n, 1); return null; }
		static int Take(Rect? r) => r.HasValue ? r.Value.x : -1;
		public static int Run()
		{
			Col? c = .Red; c = .Green;
			if (c != .Green || F(true) != .Green || F(false) != null) return 1;
			if (G(0) != null) return 2;
			if (G(4) case .B(let n)) { if (n != 4) return 3; } 
			if (R(3).Value.x != 3 || R(0) != null) return 4;
			if (Take(.(9, 1)) != 9 || Take(null) != -1) return 5;
			Rect[2]? t = .(.(1, 2), .(3, 4));
			if (t.Value[1].x != 3) return 6;
			Rect? tt = c != .Red ? .(6, 1) : null;
			if (tt.Value.x != 6) return 7;
			return 0;
		}
	}
}

namespace P11
{
	class H {
	  public int[2] mA = .(3, 4);
	  public int[2] Get() => mA;
	  public int[2] P => mA;
	  public static int[2] S() => .(7, 8);
	}
	struct HS { public int[3] mB; public int[3] G() => mB; public int[3] Q { get { return mB; } } }
	class Program
	{
		public static int Run()
		{
			let h = scope H();
			if (h.Get()[1] != 4) return 1;
			if (h.P[1] != 4) return 2;
			if (H.S()[1] != 8) return 3;
			HS s = default; s.mB[2] = 6;
			if (s.G()[2] != 6 || s.Q[2] != 6) return 4;
			HS[] hs = scope .(s, s);
			if (hs[1].mB[2] != 6 || hs[1].Q[2] != 6) return 5;
			int[2][3] m = .(.(1, 2, 3), .(4, 5, 6));
			if (m[1][2] != 6) return 6;
			for (let r in m) if (r[0] != 1 && r[0] != 4) return 7;
			int[2]? n = .(1, 2);
			if (n.Value[1] != 2) return 8;
			let l = scope System.Collections.List<int[2]>();
			l.Add(.(5, 6));
			if (l[0][1] != 6) return 9;
			int t = 0;
			for (let e in l) t += e[0];
			if (t != 5) return 10;
			(int[2] a, int b) tp = (.(1, 2), 3);
			if (tp.a[1] != 2) return 11;
			return 0;
		}
	}
}

namespace P12
{
	delegate int Dg(int a);
	class K { public function int(int, int) mF; public function int(int, int)[2] mT; public List<function int(int, int)> mL = new .() ~ delete _; public delegate int(int)[] mD; public function int(int, int) P => mF; public Dg G() => mG; public Dg mG ~ delete _; }
	class Program
	{
		static int Min(int a, int b) => a < b ? a : b;
		static int Max(int a, int b) => a < b ? b : a;
		static function int(int, int) Get() => => Max;
		static function int(int, int)[2] sT = .(=> Min, => Max);
		public static int Run()
		{
			function int(int, int)[] fs = scope function int(int, int)[2];
			fs[1] = => Min;
			if (fs[1](2, 9) != 2) return 9;
			let k = scope K();
			k.mF = => Max; k.mT[1] = => Min; k.mL.Add(=> Max);
			if (k.mF(1, 2) != 2 || k.mT[1](1, 2) != 1 || k.mL[0](3, 4) != 4) return 1;
			if (Get()(5, 6) != 6) return 2;
			if (k.P(1, 7) != 7) return 3;
			k.mD = scope .(scope (a) => a + 1);
			if (k.mD[0](4) != 5) return 4;
			k.mG = new (a) => a * 2;
			if (k.mG(4) != 8 || k.G()(5) != 10) return 5;
			if (sT[0](3, 4) != 3) return 6;
			int n = 0;
			for (let f in sT) n += f(1, 2);
			if (n != 3) return 7;
			for (let f in k.mL) n += f(1, 2);
			if (n != 5) return 8;
			function int(int, int)[2] loc = .(=> Min, => Max);
			if (loc[1](3, 8) != 8) return 10;
			return 0;
		}
	}
}

namespace P13
{
	class Outer { public struct Inner { public int v = 3; } }
	class Program
	{
		public static int Run()
		{
			int b = 2;
			int*[] pp = scope int*[2];
			pp[1] = &b;
			let inn = scope Outer.Inner[2];
			inn[1].v = 8;
			return inn[1].v - 8;
		}
	}
}

namespace P14
{
	class Program
	{
		static mixin Twice<T>(T v) where T : var { v + v }
		static mixin First<T>(List<T> l) { if (l.Count == 0) return -1; l[0] }
		static mixin Put<T>(List<T> l, T v) where T : class { l.Add(v); }
		static int Use()
		{
			let l = scope List<int>();
			if (Twice!(4) != 8) return 1;
			l.Add(3);
			if (First!(l) != 3) return 2;
			let e = scope List<int>();
			return First!(e);
		}
		public static int Run()
		{
			mixin Add<T>(T q, T r) where T : var { q + r }
			if (Add!(2, 3) != 5) return 12;
			if (Add!(1.5f, 1) != 2.5f) return 13;
			if (Use() != -1) return 3;
			let sl = scope List<String>();
			Put!(sl, "q");
			if (sl[0] != "q") return 4;
			return 0;
		}
	}
}

namespace P15
{
	class G<T> where T : struct
	{
		public List<T> mL = new .() ~ delete _;
		public mixin Add(T v) { mL.Add(v); mL.Count }
		mixin Swap<U>(U a, U b) where U : var { U t = a; a = b; b = t; }
		public int Go(T x, T y) { var x, y; Swap!(x, y); Add!(x); return Add!(y); }
	}
	class Program
	{
		static mixin MaxOf<T>(T a, T b) where bool : operator T > T { a > b ? a : b }
		static mixin Sum<T>(T[] a) where T : var { T t = default; for (let v in a) t += v; t }
		static mixin Deref<T>(T* p) where T : struct { *p }
		static mixin Or<T>(T? v, T d) where T : struct { v.HasValue ? v.Value : d }
		static mixin Def<T>() where T : struct { default(T) }
		static mixin SetTo<T>(T dst, T v) where T : var { dst = v; }
		public static int Run()
		{
			if (MaxOf!(3, 9) != 9 || MaxOf!(2.5, 1.5) != 2.5) return 1;
			int[] a = scope .(1, 2, 3);
			if (Sum!(a) != 6) return 2;
			int n = 7;
			if (Deref!(&n) != 7) return 3;
			int? e = null;
			if (Or!(e, 4) != 4 || Or!((int?)5, 4) != 5) return 4;
			if (Def!<int32>() != 0) return 5;
			SetTo!(n, 11);
			if (n != 11) return 6;
			SetTo!(a[1], 12);
			if (a[1] != 12) return 7;
			let g = scope G<int>();
			if (g.Go(1, 2) != 2 || g.mL[0] != 2 || g.mL[1] != 1) return 8;
			if (MaxOf!<int>(3, 4) != 4) return 9;
			return 0;
		}
	}
}

class Program
{
	public static int Main()
	{
		if (P1.Program.Run() != 0) { Console.WriteLine("P1: {}", P1.Program.Run()); return 1; }
		if (P2.Program.Run() != 0) { Console.WriteLine("P2: {}", P2.Program.Run()); return 2; }
		if (P3.Program.Run() != 0) { Console.WriteLine("P3: {}", P3.Program.Run()); return 3; }
		if (P4.Program.Run() != 0) { Console.WriteLine("P4: {}", P4.Program.Run()); return 4; }
		if (P5.Program.Run() != 0) { Console.WriteLine("P5: {}", P5.Program.Run()); return 5; }
		if (P6.Program.Run() != 0) { Console.WriteLine("P6: {}", P6.Program.Run()); return 6; }
		if (P7.Program.Run() != 0) { Console.WriteLine("P7: {}", P7.Program.Run()); return 7; }
		if (P8.Program.Run() != 0) { Console.WriteLine("P8: {}", P8.Program.Run()); return 8; }
		if (P9.Program.Run() != 0) { Console.WriteLine("P9: {}", P9.Program.Run()); return 9; }
		if (P10.Program.Run() != 0) { Console.WriteLine("P10: {}", P10.Program.Run()); return 10; }
		if (P11.Program.Run() != 0) { Console.WriteLine("P11: {}", P11.Program.Run()); return 11; }
		if (P12.Program.Run() != 0) { Console.WriteLine("P12: {}", P12.Program.Run()); return 12; }
		if (P13.Program.Run() != 0) { Console.WriteLine("P13: {}", P13.Program.Run()); return 13; }
		if (P14.Program.Run() != 0) { Console.WriteLine("P14: {}", P14.Program.Run()); return 14; }
		if (P15.Program.Run() != 0) { Console.WriteLine("P15: {}", P15.Program.Run()); return 15; }
		return 0;
	}
}
