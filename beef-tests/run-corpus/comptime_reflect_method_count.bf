// expect: 2
[Reflect(.Methods)]
class Widget {
	public int32 Area()  { return 1; }
	public int32 Width() { return 2; }
}
// The generator lives on a SEPARATE probe class so neither it (excluded by
// CMV2-T1.5) nor its emitted member is in Widget's reflected method set.
class Probe {
	[Comptime, EmitGenerator]
	public static void Generate() {
		// Reflect at COMPILE TIME the non-comptime method count of a DIFFERENT
		// type (Widget). typeof(Widget) is a Ref(Type) rvalue → GetMethodCount()
		// resolves directly (no value-struct chain). The Type global lives in the
		// sandbox. After CMV2-T1.5 the count excludes any [Comptime] method.
		int n = typeof(Widget).GetMethodCount();		// 2 (widened to int=i64)
		String s = new String("public int32 MethodCount() { return ");
		s.Append(n);									// "...return 2" (Append(int))
		s.Append("; }");								// literal auto-wraps to String
		Compiler.EmitTypeBody(s);					   // runtime String, NOT a literal
		delete s;									   // exactly once → no double-free
	}
}
class Program {
	public static int32 Main() {
		Probe p = new Probe();
		int32 r = p.MethodCount();					  // the EMITTED member returns 2
		delete p;
		return r;
	}
}
