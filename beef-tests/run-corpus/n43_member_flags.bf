// expect: 42
// N43: `GetFields` and `GetMethods` list what a type declares in its order (the
// methods by name), then what its base does; and take flags.
using System;
using System.Reflection;

[Reflect(.All)]
class Base
{
	public int a1;
	private float a2;
	public static int aS;
	public int P { get; set; }
	protected int8 a3;
	public virtual void Am() { }
}

[Reflect(.All)]
class Derived : Base
{
	public int b1;
	public static int zS;
	public int b2;
	private static int cS;
	public override void Am() { }
	static void Bs() { }
}

class Program
{
	static int Main()
	{
		let s = scope String();
		for (let f in typeof(Derived).GetFields()) s.AppendF("{}.{} ", f.DeclaringType, f.Name);
		s.Append('\n');
		for (let m in typeof(Derived).GetMethods()) s.AppendF("{}.{} ", m.DeclaringType, m.Name);
		s.Append('\n');
		for (let f in typeof(Derived).GetFields(.Public | .Instance)) s.AppendF("{} ", f.Name);
		for (let f in typeof(Derived).GetFields(.Static | .NonPublic | .DeclaredOnly)) s.AppendF("{} ", f.Name);
		for (let m in typeof(Derived).GetMethods(.DeclaredOnly | .Public)) s.AppendF("{} {}", m.Name, m.IsPublic);
		Console.WriteLine(s);
		return s == "Derived.b1 Derived.zS Derived.b2 Derived.cS Base.a1 Base.a2 Base.aS Base.prop__P Base.a3 \nDerived.Am Derived.Bs Base.Am Base.get_P Base.set_P \nb1 b2 a1 cS Am True" ? 42 : 1;
	}
}
