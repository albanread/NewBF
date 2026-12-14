// expect: 42
// N43: `.Big` and `.Of(2)`, a property and a method of the type wanted, also
// of an enum; `case A(int a), B, C(int c);`; a tuple's parts in a pattern.
using System;
using System.Collections;

enum Shape
{
	case Circle(float r), Dot, Box(float w, float h);
	case None;
	public static Shape Big => .Box(10, 10);
	public static Shape Round(float r) => .Circle(r);
	public static readonly Shape cNothing = .None;
	public float Area
	{
		get
		{
			switch (this)
			{
			case .Circle(let r): return r * r * 3;
			case .Box(let w, let h): return w * h;
			default: return 0;
			}
		}
	}
}
enum Level { Low, High; public static Level Usual => .High; }
struct Coin : this(int c) { public static Coin Of(int c) => .(c); public static Coin One => .(1); public Coin Twice() => .(c * 2); }

class Program
{
	static float Of(Shape s) => s.Area;
	static (int a, int b) Pair() => (1, 2);
	static Result<(int a, String b)> Named() => .Ok((3, "x"));

	static int Main()
	{
		if (Of(.Big) != 100 || Of(.Round(2)) != 12 || Of(.cNothing) != 0 || Of(.Dot) != 0) return 1;
		Shape s = .Big;
		s = .Round(1);
		Level level = .Usual;
		if (s != .Circle(1) || level != .High) return 2;
		let all = scope List<Shape>() { .Big, .Dot, .Round(1) };
		all.Add(.Big);
		float sum = 0;
		for (let a in all) sum += a.Area;
		if (sum != 203) return 3;
		Shape[2] two = .(.Big, .None);
		if (two[0].Area + Of(sum > 0 ? .Round(1) : .Big) != 103) return 4;

		Coin c = .Of(3);
		Coin d = Coin.Of(2).Twice();
		List<Coin> coins = scope .() { .Of(7), .One };
		(Coin, int) t = (.Of(5), 1);
		if (c.c != 3 || d.c != 4 || coins[0].c + coins[1].c != 8 || t.0.c != 5) return 5;

		String text = scope .();
		if (Pair() case (1, let z)) text.Append(z);
		if (Pair() case (let y, let z)) { text.Append(y); text.Append(z); }
		if (Pair() case (2, let z)) text.Append("no");
		if (Named() case .Ok((3, let n))) text.Append(n);
		if (text != "212x") return 6;
		return 42;
	}
}
