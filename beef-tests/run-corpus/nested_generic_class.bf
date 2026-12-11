// expect: 2
// N13: a generic class nested in a type is monomorphized (its auto-property
// is a storable place: `a.test++`).
class Outer {
	class GenClass<T> { public int test { get; set; }; }
	public static int B(GenClass<int> a) { return a.test++; }
	public static int Run() { GenClass<int> g = scope .(); B(g); B(g); return g.test; }
}
class Program {
	public static int32 Main() { return (int32)Outer.Run(); }
}
