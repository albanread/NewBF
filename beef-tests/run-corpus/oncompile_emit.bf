// expect: 0
// N28: upstream's emission spelling, `[OnCompile(.TypeInit), Comptime]` with
// `Compiler.EmitTypeBody(typeof(Self), text)`, adds members to its type, also
// to a nested type (spliced as `extension Outer.Inner`); `global::` names
// from the root.
using System;

class Program {
	struct Emitted {
		[OnCompile(.TypeInit), Comptime]
		static void Generate() => Compiler.EmitTypeBody(typeof(Self), "public float a; public float b; public int Sum() => (int)(a + b);");
	}

	public static int32 Main() {
		int32 bad = 0;
		if (sizeof(Emitted) != 8 || offsetof(Emitted, b) != 4) { bad |= 1; }
		Emitted e = default;
		e.a = 1.5f;
		e.b = 2.5f;
		if (e.Sum() != 4) { bad |= 2; }
		global::System.String s = scope .("x");
		if (global::Program.Twice(s.Length) != 2) { bad |= 4; }
		return bad;
	}

	static int Twice(int x) => x * 2;
}
