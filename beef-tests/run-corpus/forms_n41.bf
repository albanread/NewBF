// expect: 42
// N41: forms that ordinary programs use and NewBF refused: see each part.
using System;
using System.Collections;

class Tools
{
	public enum Align { Left, Right, Wide }
	public enum Side { Wide, Left }
}

class Pair<A, B> : IDisposable
{
	public static int sGone;
	public A mA;
	public B mB;
	public Pair<A, B> mNext;
	public void Dispose() { sGone++; }
}

class Box<T>
{
	public delegate bool Handler(ref T m);
	class Sub { public Handler mHandler ~ delete _; public T mLast; public Sub mNext ~ delete _; }
	Sub mFirst ~ delete _;
	public void Add(Handler h) { mFirst = new Sub() { mHandler = h, mNext = mFirst }; }
	public int Send(ref T m)
	{
		int n = 0;
		for (Sub s = mFirst; s != null; s = s.mNext)
		{
			if (s.mHandler(ref m)) n++;
			s.mLast = m;
		}
		return n;
	}
}

struct Said { public String mText; public int mCount; }

struct Spot { public int mA, mB; public this(int a, int b) { mA = a; mB = b; } }

struct Grid<C> where C : const int
{
	public int[C] mV;
	public int Times<K>() where K : const int { return K * 10 + C; }
	public Grid<K> To<K>(Grid<K> g) where K : const int { var g; g.mV[0] = C; return g; }
	public int Both<K>(Grid<K> g) where K : const int { return Times<K>() + g.Times<C>(); }
}

class Owner
{
	public String mName = "a";
	public int Number { get; set; }
}

class Program
{
	static int Aligned(Tools.Align a, Tools.Side s = .Left) { return (int)a * 10 + (int)s; }
	static int Asked(Spot s, delegate int(int) f) { return f(s.mA) + s.mB; }
	static Owner sOwner = new .() ~ delete _;
	static Result<Owner> Find(int i) { if (i < 0) return .Err; return sOwner; }
	static Result<int, (int at, String why)> Read(int n)
	{
		if (n < 0) return .Err((n, "less"));
		return n;
	}
	static int Rows(params int[][] rows) { int n = 0; for (let r in rows) n = n * 10 + r.Count; return n; }
	delegate int() mMaybe;
	delegate int() Maybe(bool b) { return b ? mMaybe : null; }

	public static int32 Main()
	{
		int bad = 0;
		// An enum declared in a class, by its full name.
		if (Aligned(.Right) != 11 || Aligned(.Wide, .Wide) != 20) bad++;

		// Local functions: lambdas given to them, `params`, defaults, enums, types of their own.
		{
			int Do(int a, function int(int) f) { return f(a); }
			int Sum(params int[] r) { int n = 0; for (let v in r) n += v; return n; }
			int Left(int a, int b = 7) { return a * 10 + b; }
			int Of(Tools.Align a, Tools.Side s) { return (int)a * 10 + (int)s; }
			bool Has(int16? n) { return n.HasValue; }
			int Len<T>(T t, delegate int(T) f) { return f(t); }
			int Second(Span<int> s) { return s[1]; }
			if (Do(3, (m) => m + 1) != 4 || Do(3, (m) => { return m * 2; }) != 6) bad++;
			if (Sum(1, 2, 3) != 6 || Sum() != 0 || Left(1) != 17 || Left(1, 2) != 12) bad++;
			if (Of(.Wide, .Wide) != 20 || Has(null) || !Has(3)) bad++;
			if (Len("abc", scope (s) => s.Length) != 3 || Second(scope int[](4, 5)) != 5) bad++;
		}

		// `for` and `using` with a type of two arguments.
		{
			Pair<int, String> a = scope .() { mA = 1, mNext = scope .() { mA = 2 } };
			int n = 0;
			for (Pair<int, String> p = a; p != null; p = p.mNext) n = n * 10 + p.mA;
			using (Pair<int, int> p = scope .()) { n += p.mA; }
			if (n != 12 || Pair<int, int>.sGone != 1) bad++;
		}

		// A delegate declared in a generic class, used in a class inside it, with `ref`s of two types.
		{
			Box<int> ints = scope .();
			Box<Said> said = scope .();
			ints.Add(new (m) => { m += 2; return true; });
			ints.Add(new (m) => { m *= 3; return false; });
			said.Add(new (m) => { m.mCount += m.mText.Length; return true; });
			int v = 4;
			Said s = .() { mText = "abc" };
			if (ints.Send(ref v) != 1 || v != 14 || said.Send(ref s) != 1 || s.mCount != 3) bad++;
		}

		// A lambda after a `.(…)`.
		if (Asked(.(3, 4), scope (v) => v * 10) != 34) bad++;

		// A tuple inside a case.
		int got = 0;
		for (int i in -2...1)
			switch (Read(i))
			{
			case .Ok(let v): got = got * 10 + v;
			case .Err((-1, let why)): got = got * 10 + why.Length;
			case .Err((let at, let why)): got = got * 10 - at;
			}
		if (got != 2401) { Console.WriteLine(got); bad++; }
		if (!(Read(-5) case .Err((-5, "less"))) || Read(-5) case .Err((-4, ?))) bad++;

		// What a returned `Result` refers to is no copy.
		Find(1).Value.Number = 5;
		Find(1).Value.Number += 2;
		if (sOwner.Number != 7) bad++;

		// `c ? aDelegate : null`
		Program p = scope .();
		p.mMaybe = scope () => 8;
		if (p.Maybe(false) != null || p.Maybe(true)() != 8) bad++;

		// Rows of `params`, the index of a pair, a `Type` as a key, and the rest.
		if (Rows(scope .(1, 2), scope .(3)) != 21) bad++;
		Dictionary<Type, int> sizes = scope .();
		sizes[typeof(int32)] = 4;
		sizes[typeof(Spot)] = 16;
		int all = 0;
		for (let (key, size) in sizes)
			all += size + @key.Value;
		if (sizes[typeof(Spot)] != 16 || sizes.ContainsKey(typeof(int8)) || all != 40) { Console.WriteLine(all); bad++; }
		if (!(Int.Parse("-12") case .Ok(-12)) || !(UInt.Parse("x") case .Err)) bad++;
		StringView t = "[[é]";
		t.Trim('[');
		t.TrimEnd(']');
		String q = scope .("xxaxx");
		q.TrimStart('x');
		q.TrimEnd((char32)'x');
		if (t != "é" || q != "a") bad++;
		t.Trim((char32)0xE9);
		if (!t.IsEmpty) bad++;

		// Const generic methods of const generic types.
		Grid<3> g3 = default;
		Grid<4> g4 = default;
		let g5 = g3.To<5>(default);
		if (g3.Times<2>() != 23 || g4.Times<2>() != 24 || g3.Both<4>(g4) != 43 + 34 || g5.mV.Count != 5 || g5.mV[0] != 3) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
