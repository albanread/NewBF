// expect: 0
// N38: run-time reflection: GetFields, GetField, GetMethods, FieldInfo's
// GetValue and SetValue, MethodInfo.Invoke, Variant, BaseType, GetGenericArg.
using System;
using System.Collections;
using System.Reflection;

enum Shade { Light, Dark }
struct Wide { public int a, b, c; public this(int x) { a = x; b = x + 1; c = x + 2; } }

class Shape
{
	public int32 mSides = 3;
	public String mName = "shape";
	public float mScale = 1.5f;
	public Shade mShade = .Dark;
	public Wide mWide = .(7);
	public int* mRaw;
	public static int sMade;

	public virtual int Area(int32 a) { return a * 10; }
	public int Add(int a, int32 b, float c) { return a + b + (int)c + mSides; }
	public void Rename(String name) { mName = name; }
	public static double Half(ref int32 n, double by) { n += 1; return n / by; }
	public Wide Widen(Wide w) { return .(w.c); }
	public Shade Flip(Shade s) { return s == .Dark ? .Light : .Dark; }
	public void Poke(int* p) { }
}

class Square : Shape
{
	public int mEdge = 4;
	public override int Area(int32 a) { return a * a; }
}

struct Point
{
	public int32 x;
	public int32 y;
	public this(int32 ax, int32 ay) { x = ax; y = ay; }
	public int32 Sum(int32 more) { return x + y + more; }
	public void Move(int32 by) mut { x += by; }
}

[Reflect]
class Marked { public int mOne = 1; public char8 mTwo = 'b'; }
class Plain { public int mOne; }

class Program
{
	static int Fields()
	{
		let sq = scope Square();
		let sh = scope Shape();
		String names = scope String();
		for (let f in typeof(Shape).GetFields()) names.AppendF("{} ", f.Name);
		if (names != "mSides mName mScale mShade mWide mRaw sMade ") return 1;

		FieldInfo f = typeof(Shape).GetField("mSides").Value;
		if (f.FieldType != typeof(int32) || f.DeclaringType != typeof(Shape)) return 2;
		if (f.GetValue(sh).Value.Get<int32>() != 3) return 3;
		int32 n;
		if (f.GetValue(sq, out n) case .Err || n != 3) return 4;
		if (f.SetValue(sh, (int32)8) case .Err || sh.mSides != 8) return 5;
		if (f.SetValue(sh, 8.0f) case .Ok) return 6;
		if (f.GetValue(scope Plain()) case .Ok) return 7;
		if (f.GetValue(null) case .Ok) return 8;

		f = typeof(Shape).GetField("mName").Value;
		String str;
		if (f.GetValue(sh, out str) case .Err || str != "shape") return 9;
		if (f.SetValue(sh, "other") case .Err || sh.mName != "other") return 10;
		f = typeof(Shape).GetField("mShade").Value;
		if (f.FieldType != typeof(Shade)) return 11;
		f = typeof(Shape).GetField("mWide").Value;
		Variant v = f.GetValue(sh).Value;
		if (v.Get<Wide>().c != 9 || v.VariantType != typeof(Wide)) return 12;
		v.Dispose();
		if (typeof(Shape).GetField("mRaw").Value.GetValue(sh) case .Ok) return 13;
		if (typeof(Shape).GetField("none") case .Ok) return 14;

		int count = 0;
		for (let g in (scope Marked()).GetType().GetFields()) count++;
		if (count != 2 || (scope Plain()).GetType().GetFields().Length != 0) return 15;
		return 0;
	}

	static int Methods()
	{
		let sh = scope Shape();
		let sq = scope Square();
		String names = scope String();
		for (let m in typeof(Shape).GetMethods()) names.AppendF("{}/{} ", m.Name, m.ParamCount);
		if (names != "Add/3 Area/1 Flip/1 Half/2 Poke/1 Rename/1 Widen/1 ") return 21;

		MethodInfo m = typeof(Shape).GetMethod("Area").Value;
		if (m.ReturnType != typeof(int) || m.GetParamType(0) != typeof(int32) || m.GetParamType(1) != null) return 22;
		if (m.Invoke(sh, (int32)6).Value.Get<int>() != 60) return 23;
		if (m.Invoke(sq, (int32)6).Value.Get<int>() != 36) return 24;
		if (!(m.Invoke(sh) case .Err(.ParamCount))) return 25;
		if (m.Invoke(sh, 6.0f) case .Ok) return 26;
		if (m.Invoke(null, (int32)6) case .Ok) return 27;
		if (m.Invoke(scope Plain(), (int32)6) case .Ok) return 28;

		m = typeof(Shape).GetMethod("Add").Value;
		if (m.Invoke(sh, 100, (int32)20, 3.5f).Value.Get<int>() != 126) return 29;
		m = typeof(Shape).GetMethod("Rename").Value;
		if (m.ReturnType != null || m.Invoke(sq, "box") case .Err || sq.mName != "box") return 30;

		m = typeof(Shape).GetMethod("Half").Value;
		Object n = scope box (int32)9;
		if (!m.IsStatic || m.Invoke(null, n, 4.0).Value.Get<double>() != 2.5 || (int32)n != 10) return 31;

		m = typeof(Shape).GetMethod("Widen").Value;
		Variant w = m.Invoke(sh, Wide(5)).Value;
		if (w.Get<Wide>().b != 8) return 32;
		w.Dispose();
		m = typeof(Shape).GetMethod("Poke").Value;
		if (m.Invoke(sh, 5) case .Ok) return 33;
		m = typeof(Shape).GetMethod("Flip").Value;
		if (m.ReturnType != typeof(Shade) || m.GetParamType(0) != typeof(Shade)) return 34;
		return 0;
	}

	static int Structs()
	{
		Type t = typeof(Point);
		if (t.GetFields().Length != 2 || t.GetFields()[1].Name != "y") return 41;
		Object p = scope box Point(3, 4);
		if (t.GetField("y").Value.GetValue(p).Value.Get<int32>() != 4) return 42;
		if (t.GetMethod("Sum").Value.Invoke(p, (int32)10).Value.Get<int32>() != 17) return 43;
		if (t.GetMethod("Move").Value.Invoke(p, (int32)5) case .Err || ((Point)p).x != 8) return 44;
		return 0;
	}

	static int Types()
	{
		Type t = typeof(Dictionary<String, float>);
		if (t.GenericParamCount != 2 || t.GetGenericArg(0) != typeof(String) || t.GetGenericArg(1) != typeof(float)) return 51;
		if (typeof(List<Point>).GetGenericArg(0) != typeof(Point) || typeof(Point).IsGenericType) return 52;
		if (typeof(Square).BaseType != typeof(Shape) || typeof(Shape).BaseType != typeof(Object)) return 53;
		if (typeof(Object).BaseType != null) return 54;
		if (typeof(List<Shade>).GetGenericArg(0) != typeof(Shade)) return 55;
		return 0;
	}

	static int32 Main()
	{
		int r = Fields();
		if (r == 0) r = Methods();
		if (r == 0) r = Structs();
		if (r == 0) r = Types();
		return (int32)r;
	}
}
