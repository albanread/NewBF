// expect: 32
// CMV2-T1.5: a `[Comptime]` method is not part of its type's reflected method
// set — neither at runtime nor in the comptime sandbox. `Widget` reflects its
// methods and carries its own generator: the generator sees {Area, Width}
// (2, emitted into Count2), and at runtime the set is {Area, Count2, Width}
// (3) — never the generator. Returns sandbox * 10 + runtime + 9 = 32; with
// the generator counted it would be 3 * 10 + 4 + 9 = 43.
[Reflect(.Methods)]
class Widget {
	public int32 Area()  { return 1; }
	public int32 Width() { return 2; }

	[Comptime, EmitGenerator]
	public static void Generate() {
		int n = typeof(Widget).GetMethodCount();
		String s = new String("public int32 Count2() { return ");
		s.Append(n);
		s.Append("; }");
		Compiler.EmitTypeBody(s);
		delete s;
	}
}
class Program {
	public static int32 Main() {
		Widget w = new Widget();
		int32 ct = w.Count2();
		delete w;
		int32 rt = (int32)typeof(Widget).GetMethodCount();
		return ct * 10 + rt + 9;
	}
}
