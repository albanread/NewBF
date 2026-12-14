using System;

extension Shape : ISized
{
	public int32 mExtra = 50;
	public static int32 sCount = 4;
	private String mNote = new String("right") ~ delete _;

	public this(String name, int32 extra) { mName.Set(name); mName.Append("!"); mExtra = extra * 2; }

	public int32 Scale(int32 by) => mExtra - by;
	public int32 Size { get => mExtra; set { mExtra = value * 2; } }
	public virtual int32 Weight() => mExtra * 2;
	public void Note(String s) { s.Append(mNote); }
	// For the interface too, though one of Left has the name.
	public int32 Units(int32 of) => of * mExtra;
	public static int32 Tell(float v) => 2;
	public static int32 Tell(RightOnly v) => 3;
}

struct RightOnly
{
	public int32 mR;
}

extension Pair
{
	public int32 mB = 3;
	public int32 Sum() => mA * mB;
}

extension Box<T>
{
	public int32 mTag = 8;
	public int32 Tag() => mTag * 2;
}

extension Plain
{
	public this() { mP += 20; }
}

class RightShape : Shape
{
	public override int32 Weight() => base.Weight() + 3;
}

class RightPlain : Plain
{
	public this() { mP++; }
}

class RightUse
{
	public static int32 Run()
	{
		Shape s = scope Shape("a", 20);
		s.mExtra += 2;
		s.Size = s.Size + 1;
		int32 n = s.mExtra; // 86
		delegate int32() d = scope () => s.mExtra + Shape.sCount; // 90
		Shape w = scope RightShape();
		Pair p = .() { mB = 40 };
		Box<int> b = scope .();
		b.mTag++;
		String t = scope .();
		s.Note(t);
		return n + s.Scale(2) + d() + w.Weight() + p.Sum() + b.Tag() + (t == "right" ? 10000 : 0) + (s.mName == "a!" ? 20000 : 0);
		// 86 + 84 + 90 + 103 + 40 + 18 + 30000
	}

	public static int32 Extra<T>(T v) where T : Shape => v.mExtra + 1;
	public static int32 Asked() => Extra(scope Shape()) + Shape.Via(scope Shape());
	public static int32 Ask<T>(T v) where T : var => Shape.Tell(v);
	public static int32 Plains() => (scope Plain()).mP * 100 + (scope RightPlain()).mP;
}
