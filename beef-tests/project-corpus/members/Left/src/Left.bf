using System;

extension Shape
{
	public int32 mExtra = 10;
	public static int32 sCount = 3;
	private String mNote = new String("left") ~ delete _;

	public this(String name, int32 extra) { mName.Set(name); mExtra = extra; }

	public int32 Scale(int32 by) => mExtra * by;
	public int32 Scale(float by) => (int32)(mExtra * by) + 1000;
	public int32 Size { get => mExtra + 1; set { mExtra = value - 1; } }
	public virtual int32 Weight() => mExtra;
	public void Note(String s) { s.Append(mNote); }
	public static int32 Tell(int32 v) => 1;
	public int32 Units(int32 of) => 1;
}

extension Pair
{
	public int32 mB = 2;
	public int32 Sum() => mA + mB;
}

extension Box<T>
{
	public int32 mTag = 7;
	public int32 Tag() => mTag;
}

extension Plain
{
	public this() { mP += 10; }
}

class LeftShape : Shape
{
	public override int32 Weight() => base.Weight() + 1;
}

class LeftPlain : Plain
{
}

class LeftUse
{
	public static int32 Run()
	{
		Shape s = scope Shape("a", 20);
		s.mExtra += 2;
		s.Size = s.Size + 1;
		int32 n = s.mExtra; // 23
		function int32(Shape this, int32) f = => Shape.Scale;
		delegate int32() d = scope () => s.mExtra + Shape.sCount; // 26
		Shape w = scope LeftShape();
		Pair p = .() { mB = 40 };
		Box<int> b = scope .();
		b.mTag++;
		String t = scope .();
		s.Note(t);
		return n + s.Scale(2) + s.Scale(0.5f) + f(s, 1) + d() + w.Weight() + p.Sum() + b.Tag() + (t == "left" ? 10000 : 0);
		// 23 + 46 + 1011 + 23 + 26 + 11 + 41 + 8 + 10000
	}

	public static int32 Ask<T>(T v) where T : var => Shape.Tell(v);
	public static int32 Plains() => (scope Plain()).mP * 100 + (scope LeftPlain()).mP;
}
