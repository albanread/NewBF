// expect: 42
// N41: shapes behind an interface with default methods, a visitor with generic results, sealed and virtual properties, and casts between interfaces.
using System;
using System.Collections;

interface IShape
{
	double Area { get; }
	StringView Name { get; }
	void Describe(String o) { o.AppendF("{}:{:0.00}", Name, Area); }
	R Visit<V, R>(V v) where V : IVisitor<R>;
}

interface IVisitor<R>
{
	R Circle(Circle c);
	R Box(Box b);
	R Group(Group g);
}

interface IScaled { void Scale(double by) mut; }

class Circle : IShape, IScaled
{
	public double mR;
	public this(double r) { mR = r; }
	public double Area => Math.PI_d * mR * mR;
	public StringView Name => "circle";
	public void Scale(double by) { mR *= by; }
	public R Visit<V, R>(V v) where V : IVisitor<R> => v.Circle(this);
}

class Box : IShape, IScaled
{
	public double mW, mH;
	public this(double w, double h) { mW = w; mH = h; }
	public virtual double Area => mW * mH;
	public virtual StringView Name => "box";
	public void Scale(double by) { mW *= by; mH *= by; }
	public R Visit<V, R>(V v) where V : IVisitor<R> => v.Box(this);
}

class Frame : Box
{
	public double mEdge;
	public this(double w, double h, double edge) : base(w, h) { mEdge = edge; }
	public override double Area => base.Area - (mW - mEdge * 2) * (mH - mEdge * 2);
	public override StringView Name => "frame";
}

class Group : IShape
{
	public List<IShape> mItems = new .() ~ { for (let i in _) delete i; delete _; };
	public double Area { get { double a = 0; for (let i in mItems) a += i.Area; return a; } }
	public StringView Name => "group";
	public void Describe(String o)
	{
		o.Append('(');
		for (let i in mItems) { if (@i.Index > 0) o.Append(' '); i.Describe(o); }
		o.Append(')');
	}
	public R Visit<V, R>(V v) where V : IVisitor<R> => v.Group(this);
}

class Widest : IVisitor<double>
{
	public double Circle(Circle c) => c.mR * 2;
	public double Box(Box b) => b.mW;
	public double Group(Group g)
	{
		double w = 0;
		for (let i in g.mItems)
		{
			if (let c = i as Circle) w = Math.Max(w, Circle(c));
			else if (let b = i as Box) w = Math.Max(w, Box(b));
			else if (let s = i as Group) w = Math.Max(w, Group(s));
		}
		return w;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Group g = scope .();
		g.mItems.Add(new Circle(1));
		g.mItems.Add(new Box(2, 3));
		Group inner = new .();
		inner.mItems.Add(new Frame(6, 5, 1));
		g.mItems.Add(inner);
		String o = scope .();
		g.Describe(o);
		if (o != "(circle:3.14 box:6.00 (frame:18.00))") { Console.WriteLine(o); bad++; }
		if (g.Visit<Widest, double>(scope .()) != 6) bad++;
		int scaled = 0;
		for (let i in g.mItems)
			if (let s = i as IScaled) { s.Scale(2); scaled++; }
		if (scaled != 2 || (g.mItems[1] as Box).mH != 6 || Math.Abs(g.Area - (Math.PI_d * 4 + 24 + 18)) > 1e-9) bad++;
		IShape f = inner.mItems[0];
		if (!(f is Frame) || !(f is Box) || f is Circle || !(f is IScaled) || f.Name != "frame") bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
