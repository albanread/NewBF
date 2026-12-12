// expect: 0
// N40: more forms of ordinary Beef, each once refused, wrong or untried; one program a namespace.
using System.Collections;
using System;

namespace P1
{
	// flow: nested conditions, loops with assignment on every way out
	class Program
	{
		static int Grade(int s)
		{
			String g;
			if (s >= 90) g = "A";
			else if (s >= 50) { if (s >= 70) g = "B"; else g = "C"; }
			else return 0;
			return g == "A" ? 3 : g == "B" ? 2 : 1;
		}
		static int First(int[] a, int want)
		{
			int at;
			repeat
			{
				at = 0;
				for (; at < a.Count; at++) if (a[at] == want) break;
			} while (false);
			return at;
		}
		static int Loop()
		{
			int x;
			while (true)
			{
				x = 5;
				break;
			}
			return x;
		}
		static int Sw(int k)
		{
			int r;
			switch (k)
			{
			case 0: r = 10;
			case 1, 2: r = 20;
			case 3: return -1;
			case 4: Runtime.FatalError();
			default: r = 30;
			}
			return r;
		}
		static int Fall(int k)
		{
			int r = 0;
			switch (k)
			{
			case 1: r += 1; fallthrough;
			case 2: r += 2;
			default:
			}
			return r;
		}
		static int OutBoth(bool b, out int v)
		{
			if (b) { v = 1; return 0; }
			v = 2;
			return 1;
		}
		static int Deep(int n)
		{
			int res;
			outer: for (int i = 0; ; i++)
			{
				for (int j = 0; j < 4; j++)
				{
					if (i * j == n) { res = i + j; break outer; }
					if (j > 2) continue outer;
				}
			}
			return res;
		}
		public static int Run()
		{
			if (Grade(95) != 3 || Grade(75) != 2 || Grade(55) != 1 || Grade(3) != 0) return 1;
			if (First(scope int[](4, 5, 6), 6) != 2) return 2;
			if (Loop() != 5) return 3;
			if (Sw(0) != 10 || Sw(2) != 20 || Sw(3) != -1 || Sw(9) != 30) return 4;
			if (Fall(1) != 3 || Fall(2) != 2 || Fall(5) != 0) return 5;
			int v;
			if (OutBoth(true, out v) != 0 || v != 1) return 6;
			if (OutBoth(false, out v) != 1 || v != 2) return 7;
			if (Deep(4) != 4) return 8;
			return 0;
		}
	}
}

namespace P2
{
	// constants and literals into every integer size
	class Program
	{
		const int8 cA = -128;
		const uint8 cB = 0xFF;
		const int16 cC = cA * 2;
		const uint16 cD = (uint16)cB << 8;
		const int32 cE = int32.MaxValue;
		const uint32 cF = 0xFFFFFFFF;
		const int64 cG = 1L << 40;
		const uint64 cH = 0xFFFFFFFFFFFFFFFF;
		const char8 cI = 'a' + 2;
		const int cJ = cB + cD;
		const float cK = 2;
		const double cL = 1 / 4.0;
		static int T8(int8 v) => v;
		static int T16(uint16 v) => v;
		static int TF(float v) => (int)v;
		public static int Run()
		{
			int8 a = 127; uint8 b = 200; int16 c = -32768; uint16 d = 65535;
			int32 e = -1; uint32 f = 4000000000; int64 g = -5; uint64 h = 5;
			a = 100; a -= 1; b += 5; c++; d--; e *= 3; f >>= 1; g <<= 2; h |= 0x10;
			if (a != 99 || b != 205 || c != -32767 || d != 65534 || e != -3 || f != 2000000000 || g != -20 || h != 0x15) return 1;
			if (cC != -256 || cD != 0xFF00 || cI != 'c' || cJ != 0xFFFF || cL != 0.25) return 2;
			if (T8(-1) != -1 || T16(0xFFFF) != 65535 || TF(3) != 3) return 3;
			int x = a + b; int64 y = e; int z = c; float w = a; double u = f; float q = 1 / 2.0f;
			if (x != 304 || y != -3 || z != -32767 || w != 99 || u != 2000000000 || q != 0.5f) return 4;
			int32 s = a * b; uint32 t = b * d;
			if (s != 99 * 205 || t != 205 * 65534) return 5;
			uint8 m = (uint8)(x & 0xFF); int8 n = (.)x;
			if (m != 48 || n != 48) return 6;
			int8[4] arr = .(1, 2, -3, 4);
			uint8[] bytes = scope .(0, 255, 0x7F);
			if (arr[2] != -3 || bytes[1] != 255) return 7;
			const int K = 12; uint8 k = K; char8 ch = (char8)(K + 48);
			if (k != 12 || ch != '<') return 8;
			int bin = 0b1010_1010; int hx = 0xAB_CD; int32 neg = -0x80000000;
			if (bin != 170 || hx != 43981 || neg != int32.MinValue) return 9;
			if (cE != 2147483647 || cF != 4294967295 || cG != 1099511627776 || cH != uint64.MaxValue || cK != 2) return 10;
			return 0;
		}
	}
}

namespace P3
{
	// char and enum arithmetic as upstream allows
	enum Day : uint8 { Mon = 1, Tue, Wed, Thu, Fri, Sat, Sun }
	enum Flags { None = 0, A = 1, B = 2, C = 4, All = A | B | C }
	class Program
	{
		static char8 Up(char8 c) => (c >= 'a' && c <= 'z') ? (char8)(c - 32) : c;
		static int Digit(char8 c)
		{
			if (c >= '0' && c <= '9') return c - '0';
			if (c >= 'A' && c <= 'F') return c - 'A' + 10;
			return -1;
		}
		static Day Next(Day d) => d == .Sun ? .Mon : d + 1;
		public static int Run()
		{
			if (Up('q') != 'Q' || Up('1') != '1') return 1;
			if (Digit('7') != 7 || Digit('C') != 12 || Digit('z') != -1) return 2;
			char8 c = 'a'; c++; c += 2; c = c + 1;
			if (c != 'e') return 3;
			int diff = 'z' - 'a';
			if (diff != 25) return 4;
			if (Next(.Mon) != .Tue || Next(.Sun) != .Mon) return 5;
			if ((int)Day.Sat != 6 || Day.Sat - Day.Mon != 5) return 6;
			Flags f = .A | .C;
			f |= .B; f &= ~.A;
			if (f != .B | .C || !f.HasFlag(.B) || f.HasFlag(.A)) return 7;
			f ^= .All;
			if (f != .A) return 8;
			Day d = (Day)3; d++;
			if (d != .Thu || d < .Mon || !(d > .Wed)) return 9;
			if ((f & .A) != 0) {} else return 10;
			int sum = 0;
			for (Day x = .Mon; x <= .Sun; x++) sum += (int)x;
			if (sum != 28) return 11;
			for (let v in Enum.GetValues<Day>()) sum -= (int)v;
			if (sum != 0) return 12;
			char32 w = 'A'; char16 h = 'B';
			if ((int)w + (int)h != 131) return 13;
			uint8 raw = (uint8)'x';
			if (raw != 120) return 14;
			int n = (int)'0' + 5;
			if ((char8)n != '5') return 15;
			return 0;
		}
	}
}

namespace P4
{
	// protected access through base, siblings and nested types
	abstract class Shape
	{
		protected int mId;
		protected static int sCount;
		protected this(int id) { mId = id; sCount++; }
		protected virtual int Weight() => mId;
		protected int Twice => Weight() * 2;
		public abstract int Area();
		public int Total() => Area() + Twice;
		protected struct Info { public int mX; }
		protected Info mInfo;
	}
	class Sq : Shape
	{
		int mSide;
		public this(int id, int side) : base(id) { mSide = side; mInfo.mX = side; }
		protected override int Weight() => base.Weight() + 1;
		public override int Area() => mSide * mSide;
		public int Same(Sq o) => mId == o.mId ? o.mSide : o.mId;
		public int Read(Shape s) { return s.[Friend]mId; }
		public class Tool
		{
			public int Look(Sq s) => s.mSide + s.mId + s.mInfo.mX;
		}
	}
	class Rc : Sq
	{
		public this() : this(9) {}
		public this(int id) : base(id, 2) {}
		public override int Area() => base.Area() + 1;
		public static int Count => sCount;
		public int Up() { Info i = mInfo; return i.mX + Twice; }
	}
	class Program
	{
		public static int Run()
		{
			let a = scope Sq(3, 4); let b = scope Rc();
			if (a.Total() != 16 + 8) return 1;
			if (b.Total() != 5 + 20) return 2;
			if (a.Same(b) != 9 || a.Same(a) != 4) return 3;
			if (a.Read(b) != 9) return 4;
			if (scope Sq.Tool().Look(a) != 11) return 5;
			if (Rc.Count != 2) return 6;
			if (b.Up() != 22) return 7;
			Shape s = b;
			if (s.Area() != 5) return 8;
			if (let r = s as Rc) { if (r.Up() != 22) return 9; } else return 10;
			if (s is Sq && !(a is Rc)) return 0;
			return 11;
		}
	}
}

namespace P5
{
	// partial initialisation, structs assigned field by field, out of structs
	struct P { public int x; public int y; }
	struct Q { public P a; public P b; public int n; }
	struct R
	{
		public int a, b;
		public this(int v) { a = v; b = v + 1; }
		public this(int v, bool c) : this(v) { if (c) b = 0; }
		public this(P p) { this = default; a = p.x; }
	}
	class Program
	{
		static void Fill(out P p) { p.x = 1; p.y = 2; }
		static void Fill2(out P p) { p = .(); p.y = 4; }
		static void Set(ref int v) { v++; }
		static bool TryBoth(int n, out int a, out int b)
		{
			a = ?;
			b = 0;
			if (n == 0) return false;
			a = n; b = n * 2;
			return true;
		}
		public static int Run()
		{
			P p;
			p.x = 3;
			p.y = p.x + 1;
			if (p.x + p.y != 7) return 1;
			Q q;
			q.a = p; q.b.x = 5; q.b.y = 6; q.n = q.b.x;
			let q2 = q;
			if (q2.b.y != 6 || q2.a.y != 4) return 2;
			P o; Fill(out o);
			if (o.y != 2) return 3;
			Fill2(out o);
			if (o.x != 0 || o.y != 4) return 4;
			let r = R(5, true);
			if (r.a != 5 || r.b != 0) return 5;
			let r2 = R(p);
			if (r2.a != 3 || r2.b != 0) return 6;
			int[3] arr;
			for (int i < 3) arr[i] = i;
			if (arr[2] != 2) return 7;
			int[3] arr2 = ?;
			arr2[0] = 9;
			if (arr2[0] != 9) return 8;
			int u;
			if (arr[1] == 1) u = 4; else u = 5;
			Set(ref u);
			if (u != 5) return 9;
			if (TryBoth(3, let m, let n) && m + n == 9) {} else return 10;
			if (TryBoth(0, ?, let k) || k != 0) return 11;
			Q e = .() { n = 8 };
			e.a = .() { x = 1, y = 2 };
			if (e.n + e.a.y != 10) return 12;
			return 0;
		}
	}
}

namespace P6
{
	// defer in its forms
	class Log { public String mText = new .() ~ delete _; public void Add(StringView s) { mText.Append(s); } }
	class Program
	{
		static int Work(Log l, int n)
		{
			defer l.Add("z");
			defer { l.Add("y"); }
			if (n == 0) { defer l.Add("i"); return 1; }
			for (int i < n)
			{
				defer { l.Add("l"); }
				if (i == 1) continue;
				defer:: l.Add("m");
			}
			do { defer l.Add("d"); if (n > 1) break; l.Add("n"); }
			l.Add("e");
			return 2;
		}
		static int Value(Log l)
		{
			int v = 1;
			defer { v = 10; }
			v = 2;
			return v;
		}
		public static int Run()
		{
			let l = scope Log();
			if (Work(l, 0) != 1 || l.mText != "iyz") return 1;
			l.mText.Clear();
			if (Work(l, 2) != 2 || l.mText != "lldemyz") { Console.WriteLine(l.mText); return 2; }
			if (Value(l) != 2) return 3;
			let list = new List<String>();
			defer { DeleteContainerAndItems!(list); }
			list.Add(new String("a"));
			defer delete:null (Object)null;
			String s = new .("q"); defer delete s;
			return 0;
		}
	}
}

namespace P7
{
	// generics with every sort of constraint
	interface INum { int Val { get; } static Self Make(int v); }
	struct N1 : INum { int m; public int Val => m; public this(int v) { m = v; } public static Self Make(int v) => .(v); }
	class C1 { public int mZ = 4; }
	class D1 : C1 { public this() { mZ = 6; } }
	class Pool<T> where T : C1, new, delete
	{
		List<T> mItems = new .() ~ DeleteContainerAndItems!(_);
		public T Get() { let t = new T(); mItems.Add(t); return t; }
		public int Sum() { int s = 0; for (let i in mItems) s += i.mZ; return s; }
	}
	class Program
	{
		static int Total<T>(Span<T> s) where T : INum { int t = 0; for (let v in s) t += v.Val; return t; }
		static T Mk<T>(int v) where T : INum => T.Make(v);
		static void Each<T, F>(List<T> l, F f) where F : delegate void(T item) { for (let v in l) f(v); }
		static List<R> Map<T, R, F>(List<T> l, F f, List<R> o) where F : delegate R(T v) { for (let v in l) o.Add(f(v)); return o; }
		static T Max<T>(T a, T b) where int : operator T <=> T => (a <=> b) > 0 ? a : b;
		static bool Eq<T>(T a, T b) where T : IEquatable<T> => a.Equals(b);
		static T Def<T>(T v) where T : class => v == null ? null : v;
		static int SizeOf<T>() where T : struct => sizeof(T);
		static void Swap<T>(ref T a, ref T b) { let t = a; a = b; b = t; }
		static T* First<T>(T[] a) where T : struct => &a[0];
		public static int Run()
		{
			let a = scope N1[](.(1), .(2), N1(3));
			if (Total<N1>(a) != 6) return 1;
			if (Mk<N1>(8).Val != 8) return 2;
			let l = scope List<int>() { 1, 2, 3 };
			int s = 0;
			Each(l, scope [&](v) => { s += v; });
			if (s != 6) return 3;
			let m = Map(l, scope (v) => v * 1.5f, scope List<float>());
			if (m[2] != 4.5f || m.Count != 3) return 4;
			if (Max(3, 4) != 4 || Max("b", "a") != "b") return 5;
			if (!Eq(4, 4) || Eq(1, 2)) return 6;
			if (Def("x") != "x" || SizeOf<int16>() != 2) return 7;
			int p = 1, q = 2; Swap(ref p, ref q);
			if (p != 2) return 8;
			let arr = scope int[](7, 8);
			if (*First(arr) != 7) return 9;
			let pool = scope Pool<D1>();
			pool.Get().mZ++; pool.Get();
			if (pool.Sum() != 13) return 10;
			return 0;
		}
	}
}

namespace P8
{
	// properties, indexers, static and computed, ref returning
	class Temp
	{
		private float mC;
		public float C { get => mC; set { mC = value; } }
		public float F { get { return mC * 9 / 5 + 32; } set { mC = (value - 32) * 5 / 9; } }
		public int Auto { get; set; } = 5;
		public int Ro { get; private set; }
		public static int Count { get; set; }
		public this() { Count++; Ro = 7; }
		public void Bump() { Ro++; Auto += 2; }
	}
	struct Grid
	{
		int[6] mV;
		public int this[int x, int y] { get => mV[y * 3 + x]; set mut => mV[y * 3 + x] = value; }
		public int this[int i] { get => mV[i]; }
		public int Sum { get { int s = 0; for (let v in mV) s += v; return s; } }
	}
	class Bag
	{
		int[] mD = new int[4] ~ delete _;
		public ref int this[int i] => ref mD[i];
		public ref int First => ref mD[0];
		public Span<int> All => mD;
	}
	interface IHas { int Size { get; } int W { get; set; } }
	class H : IHas { public int Size => 3; public int W { get; set; } }
	class Program
	{
		static int Use(IHas h) { h.W = 4; h.W += h.Size; return h.W; }
		public static int Run()
		{
			let t = scope Temp();
			t.C = 100;
			if (t.F != 212) return 1;
			t.F = 32; if (t.C != 0) return 2;
			t.C += 2.5f; t.C++;
			if (t.C != 3.5f) return 3;
			t.Bump();
			if (t.Auto != 7 || t.Ro != 8 || Temp.Count != 1) return 4;
			Temp.Count += 4;
			if (Temp.Count != 5) return 5;
			Grid g = .();
			g[1, 1] = 5; g[2, 0] += 3; g[1, 1]++;
			if (g[4] != 6 || g[2] != 3 || g.Sum != 9) return 6;
			let b = scope Bag();
			b[2] = 5; b.First = 3; b[2]++; b.First += b[2];
			if (b.First != 9 || b.All[2] != 6 || b.All.Length != 4) return 7;
			if (Use(scope H()) != 7) return 8;
			return 0;
		}
	}
}

namespace P9
{
	// operators and conversions
	struct V2 : IHashable
	{
		public float x, y;
		public this(float x, float y) { this.x = x; this.y = y; }
		public static V2 operator +(V2 a, V2 b) => .(a.x + b.x, a.y + b.y);
		public static V2 operator -(V2 a, V2 b) => .(a.x - b.x, a.y - b.y);
		public static V2 operator -(V2 a) => .(-a.x, -a.y);
		[Commutable] public static V2 operator *(V2 a, float k) => .(a.x * k, a.y * k);
		public static bool operator ==(V2 a, V2 b) => a.x == b.x && a.y == b.y;
		public static implicit operator V2((float, float) t) => .(t.0, t.1);
		public static explicit operator float(V2 a) => a.x + a.y;
		public void operator +=(V2 b) mut { x += b.x; y += b.y; }
		public int GetHashCode() => (int)(x * 31 + y);
	}
	struct Money
	{
		public int64 mC;
		public static implicit operator Money(int v) => .() { mC = v * 100 };
		public static implicit operator int64(Money m) => m.mC;
		public static int operator <=>(Money a, Money b) => a.mC <=> b.mC;
		public static Money operator ++(Money a) => .() { mC = a.mC + 100 };
	}
	class Program
	{
		static float Len(V2 v) => v.x * v.x + v.y * v.y;
		public static int Run()
		{
			V2 a = .(1, 2), b = .(3, 4);
			let c = a + b * 2 - -a;
			if (c != .(8, 12)) return 1;
			if (2 * a != .(2, 4)) return 2;
			a += b;
			if (a != .(4, 6)) return 3;
			a *= 2;
			if (a.x != 8) return 4;
			if ((float)b != 7 || Len((3, 4)) != 25) return 5;
			V2 d = (1.5f, 2);
			if (d.x != 1.5f) return 6;
			Money m = 5; int64 raw = m;
			if (raw != 500) return 7;
			Money n = 7;
			if (!(m < n) || m >= n || m == n) return 8;
			m++; ++m;
			if (m != n) return 9;
			let set = scope HashSet<V2>();
			set.Add(.(1, 1)); set.Add(.(1, 1));
			if (set.Count != 1 || !set.Contains(.(1, 1))) return 10;
			return 0;
		}
	}
}

namespace P10
{
	// extensions: of a class, a generic, an interface, a corlib type
	class Cat { public int mLives = 9; public int Lose() => --mLives; }
	extension Cat { public int mNaps; public void Nap() { mNaps++; } public bool Alive => mLives > 0; }
	extension String { public int Vowels() { int n = 0; for (let c in RawChars) if ("aeiou".Contains(c)) n++; return n; } }
	extension List<T> { public T LastOr(T d) => Count > 0 ? Back : d; }
	extension List<T> where T : String { public int AllLen() { int n = 0; for (let s in this) n += s.Length; return n; } }
	extension Int32 { public bool IsEven => ((int32)this) % 2 == 0; }
	interface IHi { String Name(); }
	extension IHi { public int NameLen() => Name().Length; }
	class Bob : IHi { public String Name() => "Bob"; }
	static
	{
		public static int Half(this int v) => v / 2;
		public static StringView Tail(this StringView s, int n) => s.Substring(s.Length - n);
	}
	class Program
	{
		public static int Run()
		{
			let c = scope Cat(); c.Nap(); c.Nap(); c.Lose();
			if (c.mNaps != 2 || !c.Alive || c.mLives != 8) return 1;
			if (scope String("banana").Vowels() != 3) return 2;
			let l = scope List<int>();
			if (l.LastOr(4) != 4) return 3;
			l.Add(6); if (l.LastOr(4) != 6) return 4;
			let sl = scope List<String>() { "ab", "cde" };
			if (sl.AllLen() != 5) return 5;
			int32 e = 4; if (!e.IsEven) return 6;
			IHi h = scope Bob();
			if (h.NameLen() != 3) return 7;
			if (10.Half() != 5 || l[0].Half() != 3) return 8;
			StringView sv = "hello"; if (sv.Tail(2) != "lo") return 9;
			return 0;
		}
	}
}

namespace P11
{
	// nullable arithmetic, comparison, conditional access, coalescing
	class Node { public Node mNext; public int mV; public String mS; public int? Opt => mV > 0 ? mV : null; public int Get() => mV; }
	struct S { public int a; public int B => a + 1; }
	class Program
	{
		static int? Div(int a, int b) { if (b == 0) return null; return a / b; }
		public static int Run()
		{
			int? a = 3, b = null;
			int? c = a + 1;
			if (c != 4 || (a + b) != null || a == b || b != null) return 1;
			if (a < 5) {} else return 2;
			if (b < 5) return 3;
			int d = a ?? 7; int e = b ?? 7;
			if (d != 3 || e != 7) return 4;
			b ??= 2; if (b.Value != 2) return 5;
			Node n = scope .() { mV = 4, mNext = scope:: .() { mV = -1 } };
			Node z = null;
			if (n?.mV != 4 || z?.mV != null || (z?.mV ?? 8) != 8) return 6;
			if (n.mNext?.mNext?.mV != null || (n.mNext?.mV).Value != -1) return 7;
			if (n?.Get() != 4) return 8;
			if (n.Opt.Value != 4 || n.mNext.Opt.HasValue) return 9;
			if ((z?.mS ?? "none") != "none") return 10;
			if (Div(8, 2) != 4 || Div(1, 0) != null) return 11;
			S? s = S() { a = 2 };
			if (s.Value.a != 2 || s?.B != 3) return 12;
			s = null; if (s?.B != null) return 13;
			if (let v = Div(9, 3)) { if (v != 3) return 14; } else return 15;
			int? f = (int?)null; f = 9; int g = f.Value; int h = (int)f;
			if (g != h) return 16;
			float? x = 1.5f; x = x * 2; if (x != 3) return 17;
			bool? t = null; if (t == true) return 18; t = true; if (t != true) return 19;
			return f.GetValueOrDefault() - 9;
		}
	}
}

namespace P12
{
	// switch over payload enums, tuples, strings, ranges, `when`, types
	enum Shape { case None; case Circle(float r); case Rect(float w, float h); case Named(String n, int k);
		public float Area { get { switch (this) { case .None: return 0; case .Circle(let r): return 3 * r * r; case .Rect(let w, let h): return w * h; case .Named(?, let k): return k; } } } }
	class Program
	{
		static int Kind(Shape s)
		{
			switch (s)
			{
			case .Circle(1): return 1;
			case .Circle(let r) when r > 10: return 2;
			case .Circle: return 3;
			case .Named("x", ?): return 4;
			case .Named(let n, var k): k += n.Length; return k;
			default: return 0;
			}
		}
		static int Str(StringView s) { switch (s) { case "a", "b": return 1; case "long": return 2; default: return 3; } }
		static int Tup(int a, int b) { switch ((a, b)) { case (0, 0): return 1; case (0, let y): return y; case (let x, 0) when x > 5: return 50; default: return -1; } }
		static int Res(Result<int, String> r) { switch (r) { case .Ok(let v): return v; case .Err(let e): return -e.Length; } }
		static int Opt(int? v) { switch (v) { case null: return -1; case 3: return 30; default: return v.Value; } }
		static int Ch(char8 c) { switch (c) { case 'a'...'f': return 1; case '0'...'9': return 2; case '_': return 3; default: return 0; } }
		public static int Run()
		{
			if (Shape.Rect(2, 3).Area != 6 || Shape.Circle(1).Area != 3 || Shape.None.Area != 0) return 1;
			if (Kind(.Circle(1)) != 1 || Kind(.Circle(11)) != 2 || Kind(.Circle(2)) != 3 || Kind(.Named("x", 1)) != 4 || Kind(.Named("abc", 4)) != 7 || Kind(.None) != 0) return 2;
			if (Str("b") != 1 || Str("long") != 2 || Str("") != 3) return 3;
			if (Tup(0, 0) != 1 || Tup(0, 7) != 7 || Tup(6, 0) != 50 || Tup(2, 0) != -1) return 4;
			if (Res(5) != 5 || Res(.Err("bad")) != -3) return 6;
			if (Opt(null) != -1 || Opt(3) != 30 || Opt(4) != 4) return 7;
			if (Ch('c') != 1 || Ch('5') != 2 || Ch('_') != 3 || Ch('Z') != 0) return 8;
			return 0;
		}
	}
}

namespace P13
{
	interface INum { int Val { get; } static Self Make(int v); static int Zero => 7; static Self operator +(Self a, Self b); }
	struct N1 : INum { int m; public int Val => m; public this(int v) { m = v; } public static Self Make(int v) => .(v); public static Self operator +(Self a, Self b) => .(a.m + b.m); }
	class Program {
		static T Mk<T>(int v) where T : INum => T.Make(v);
		static T Add<T>(T a, T b) where T : INum { return a + b; }
		public static int Run() { 
			if (Mk<N1>(8).Val != 8) return 2;
			let q = N1.Make(3); 
			if (Add(q, q).Val != 6) return 3;
			return 0; } }
}

namespace P14
{
	extension List<T> where T : String { public int AllLen() { int n = 0; for (let s in this) n += s.Length; return n; } }
	class Program { public static int Run() { let sl = scope List<String>() { "ab", "cde" };
	return sl.AllLen() - 5; } }
}

namespace P15
{
	extension Int32 { public bool IsEven => ((int32)this) % 2 == 0; public int32 Dbl() => (int32)this * 2; }
	extension Float { public float Halfx => (float)this / 2; }
	extension Char8 { public bool IsDot => (char8)this == '.'; }
	class Program { public static int Run() { int32 e = 4; 
		if (e.Dbl() != 8) return 2;
		if (!e.IsEven) return 1;
		if ((3f).Halfx != 1.5f) return 4;
		char8 c = '.'; if (!c.IsDot) return 5;
		return 0; } }
}

namespace P16
{
	enum Day : uint8 { Mon = 1, Tue, Wed = 9 }
	class Program { 
		public static int Run() {
			int n = 0;
			for (let d in Enum.GetValues<Day>()) n += (int)d;
			if (n != 12) return 1;
			let s = scope String();
			for (let d in Enum.GetNames<Day>()) s.Append(d);
			if (s != "MonTueWed") return 2;
			for (let (k, v) in Enum.GetEnumerator<Day>()) { n -= (int)v; s.Append(k); }
			if (n != 0 || s.Length != 18) return 3;
			for (let e in Enum.GetEnumerator<Day>()) if (e.value == .Wed) return e.name == "Wed" ? 0 : 5;
			return 4; } }
}

namespace P17
{
	class Node { public Node mNext; public int mV; public String mS; public int? Opt => mV > 0 ? mV : null; public int Get() => mV; }
	class Program {
		public static int Run() { 
			Node n = scope .() { mV = 4, mNext = scope:: .() { mV = -1 } };
			Node z = null;
			if (z?.mV != null) return 1;
			if (n?.mV != 4) return 2;
			if ((z?.mV ?? 8) != 8) return 3;
			if (n.mNext?.mNext?.mV != null) return 4;
			if ((n.mNext?.mV).Value != -1) return 5;
			 return 0; } }
}

namespace P18
{
	interface IHi { String Name(); int Two() => 2; StringView Title => "t"; int Plus(int a) { return a + Name().Length; } }
	extension IHi { public int NameLen() => Name().Length; }
	class Bob : IHi { public String Name() => "Bob"; }
	class Kid : Bob, IHi { public int Two() => 5; }
	struct Sam : IHi { public int n; public String Name() => n == 4 ? "Four" : "Sam"; }
	class Program {
		static int Gen<T>(T t) where T : IHi => t.NameLen() * 100 + t.Two() * 10 + t.Plus(1);
		public static int Run() { 
			let b = scope Bob(); IHi h = b; 
			if (h.Two() != 2) return 1;
			if (h.NameLen() != 3) return 2;
			if (Gen(b) != 324) return 4;
			if (Gen(Sam() { n = 4 }) != 425) return 5;
			if (Gen(scope Kid()) != 354) return 6;
			 return 0; } }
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
		if (P16.Program.Run() != 0) { Console.WriteLine("P16: {}", P16.Program.Run()); return 16; }
		if (P17.Program.Run() != 0) { Console.WriteLine("P17: {}", P17.Program.Run()); return 17; }
		if (P18.Program.Run() != 0) { Console.WriteLine("P18: {}", P18.Program.Run()); return 18; }
		return 0;
	}
}
