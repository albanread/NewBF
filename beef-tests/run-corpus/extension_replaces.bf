// expect: 42
// N41: a method or property that an extension declares again, with the same
// parameters, is the extension's for the whole program (`new` only says that
// it is meant), and `base.M` in the extension is the one it hides.
using System;

interface IShape { int Sides(); }

class Counter
{
	public int mN = 1;
	public int Next() { return mN++; }
	public int Twice() { return Next() + Next(); }
	public static int Scale(int x) { return x; }
	public int Pick<T>(T v) { return 1; }
	public int Size { get { return mN; } }
}

extension Counter
{
	public new int Next() { return base.Next() * 10; }
	public new static int Scale(int x) { return x * 3; }
	public new int Pick<U>(U v) { return 2; }
	public int Pick<U>(U v, int more) { return 3; }
	public new int Size { get { return base.Size + 100; } }
}

abstract class Shape : IShape
{
	public abstract int Area();
	public virtual int Weight() { return 1; }
	public int Sides() { return 4; }
	public override void ToString(String s) { s.Append("shape"); }
}

extension Shape
{
	public override int Area() { return 9; }
	public override int Weight() { return base.Weight() + 10; }
	public new int Sides() { return base.Sides() + 1; }
	public override void ToString(String s) { base.ToString(s); s.Append("+"); }
}

class Square : Shape { }

// One extension after another: the last that says `new`.
class Root { public virtual int V() { return 1; } public int P() { return 1; } }
extension Root { public override int V() { return base.V() + 10; } public new int P() { return base.P() + 10; } }
extension Root { public new override int V() { return base.V() + 100; } public new int P() { return base.P() + 100; } }
class Leaf : Root { public override int V() { return base.V() + 1000; } }

class Heavy : Shape
{
	public override int Weight() { return base.Weight() + 100; }
	public override void ToString(String s) { base.ToString(s); s.Append("!"); }
}

class Cell<T>
{
	public T mValue;
	public int Kind() { return 1; }
	public int Of(T v) { return 1; }
}
extension Cell<U> { public new int Of(U v) { return 2; } }
// Only where the argument is a shape.
extension Cell<T> where T : IShape { public new int Kind() { return 2; } }

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Counter c = scope .();
		if (c.Next() != 10) bad++;
		if (c.Twice() != 50 || c.mN != 4) bad++;
		if (Counter.Scale(5) != 15 || c.Pick("a") != 2 || c.Pick(1, 1) != 3) bad++;
		if (c.Size != 104) bad++;

		Shape s = scope Square();
		Shape h = scope Heavy();
		IShape i = s;
		if (s.Area() != 9 || s.Weight() != 11 || h.Weight() != 111) bad++;
		if (i.Sides() != 5 || s.Sides() != 5) bad++;
		String t = scope $"{s} {h}";
		if (t != "shape+ shape+!") bad++;

		Root r = scope Leaf();
		if (r.V() != 1111 || scope Root().V() != 111 || r.P() != 111) bad++;

		if (scope Cell<int>().Kind() != 1 || scope Cell<Square>().Kind() != 2) bad++;
		if (scope Cell<int>().Of(3) != 2 || scope Cell<String>().Of("") != 2) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
