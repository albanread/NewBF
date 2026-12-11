// expect: 1
[Reflect(.Methods)]
class Shape {
	public int32 Area()  { return 1; }
	public int32 Width() { return 2; }
}
class ShapeGen {
	[Comptime, EmitGenerator]
	public static void Generate() {
		// Emitted method binds a MethodInfo LOCAL (not a chained rvalue, R5),
		// re-derives Shape's first method name at RUNTIME, and StrEqs it against
		// the literal the generator read at COMPILE TIME — both must be "Area".
		// Shape's reflected set is the stable {Area, Width} (no generator on Shape,
		// and CMV2-T1.5 would exclude one anyway), so GetMethod(0) is "Area".
		String s = new String(
			"public bool FirstShapeMethodIsArea() { MethodInfo m = typeof(Shape).GetMethod(0); return Internal.StrEq(m.GetName(), \"");
		MethodInfo gm = typeof(Shape).GetMethod(0);	 // generator-side: bind a local too
		s.Append(gm.GetName());						 // Append(char8*) — reflected name "Area"
		s.Append("\"); }");
		Compiler.EmitTypeBody(s);
		delete s;
	}
}
class Program {
	public static int32 Main() {
		ShapeGen g = new ShapeGen();
		bool ok = g.FirstShapeMethodIsArea();
		delete g;
		return ok ? 1 : 0;
	}
}
