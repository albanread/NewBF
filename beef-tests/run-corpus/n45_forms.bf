// expect: 42
// N45: forms of the language that were refused: an enum's constructors, with
// and without payloads and in a generic enum, its static properties that are
// stored, tuples in tuples taken apart, and a member of a tuple just written.
using System;

enum Shape
{
	case Dot;
	case Circle(int r);
	case Box(int w, int h);

	public this(int r) : this(r, 1)
	{
		if (r == 100)
			this = .Dot;
	}

	public this(int w, int h)
	{
		if (h == 1)
		{
			this = .Circle(w);
			return;
		}
		this = .Box(w, h);
	}

	public this(String s) => this = .Circle(s.Length);

	public int Area
	{
		get
		{
			switch (this)
			{
			case .Dot: return 0;
			case .Circle(let r): return r * r;
			case .Box(let w, let h): return w * h;
			}
		}
	}
}

enum Opt<T>
{
	case None;
	case Some(T v);

	public this(T v) { this = .Some(v); }
	public T Get(T other)
	{
		if (this case .Some(let x))
			return x;
		return other;
	}
}

enum Color
{
	case Red, Green, Blue;

	public this(String s) { this = s == "g" ? .Green : .Blue; Made++; }

	public static int Made { get; set; }
	public static int Most { get; } = 4;
	public static bool Full => Made == Most;
}

class Holder
{
	public int mA;
}

class Program
{
	static Shape Make(int n) => .(n);
	static int AreaOf(Shape s) => s.Area;
	static ((int, int), (int, (String, char8))) Nested() => ((1, 2), (3, ("x", 'c')));
	static int sAsked = 0;
	static int Ask(int n) { sAsked++; return n; }

	static void Check(bool ok, int n)
	{
		if (!ok)
		{
			Console.WriteLine("wrong: {}", n);
			System.Environment.Exit(n);
		}
	}

	static int Main()
	{
		// Constructors of an enum.
		Check(Shape(3).Area == 9, 1);
		Check(Make(100).Area == 0, 2);
		Check(AreaOf(.(2, 5)) == 10, 3);
		Check(AreaOf(.("abcd")) == 16, 4);
		Opt<int> o = .(7);
		Check(o.Get(1) == 7, 5);
		let p = Opt<String>("hi");
		Check(p.Get("no") == "hi", 6);
		Check(Opt<int>.None.Get(8) == 8, 7);
		Shape[2] two = .(.(2), .(3, 3));
		Check(two[0].Area + two[1].Area == 13, 8);

		// Its stored static properties.
		Check(Color.Made == 0 && !Color.Full, 9);
		Color c = .("g");
		Check(c == .Green && Color("x") == .Blue, 10);
		Check(Color.Made == 2, 11);
		Color.Made += 1;
		Color.Made++;
		Check(Color.Made == 4 && Color.Full, 12);

		// Tuples in a tuple.
		var ((a, b), (d, (e, f))) = Nested();
		a += 5;
		Check(a + b + d == 11 && e == "x" && f == 'c', 13);
		let (_, (g, _)) = Nested();
		Check(g == 3, 14);
		let (h, (i, j)) = (1, (2, "abc"));
		Check(h + i + j.Length == 6, 15);
		int k = 0;
		int l = 0;
		String m = null;
		let holder = scope Holder();
		((holder.mA, k), (l, (m, _))) = Nested();
		Check(holder.mA == 1 && k == 2 && l == 3 && m == "x", 16);

		// A member of a tuple that is written there.
		Check((1, "ab").1.Length == 2, 17);
		Check((a: 1, b: "abc").b.Length == 3, 18);
		Check((Ask(1), Ask(5)).1 == 5 && sAsked == 2, 19);

		Console.WriteLine("enum constructors, static properties and tuples: good");
		return 42;
	}
}
