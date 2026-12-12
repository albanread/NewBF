// expect: 0
// N34: `Compiler.Mixin("text")` puts the text's statements where the call
// is; `Compiler.MixinRoot("text")` in a [Comptime] method puts them before
// the statement that calls the method.
using System;

class Gen {
	[Comptime]
	public static int Bump() {
		int a = 23;
		Compiler.Mixin("a += 100;");
		Compiler.MixinRoot(scope String("b += 200;"));
		return a;
	}

	[Comptime]
	public static int Note() {
		Compiler.MixinRoot("sNotes++; if (sNotes > 10) { sNotes = 10; }");
		return 1;
	}
}

class Program {
	static int sNotes;

	[Comptime]
	static int Five() {
		Compiler.Mixin("""
			int k = 2; // a comment
			for (int i < 3) { k++; }
			""");
		return k;
	}

	public static int32 Main() {
		int32 bad = 0;
		Compiler.Mixin("int val = 99; String text = \"q\\n\";");
		if (val != 99 || text.Length != 2) { bad |= 1; }

		int b = 34;
		if (Gen.Bump() != 123) { bad |= 2; }
		if (b != 234) { bad |= 4; }
		if (b == 234) {
			int c = Gen.Bump() + 1;
			if (c != 124 || b != 434) { bad |= 8; }
		}
		for (int i < 3) {
			int one = Gen.Note();
			if (one != 1) { bad |= 16; }
		}
		if (sNotes != 3) { bad |= 32; }
		if (Five() != 5) { bad |= 64; }
		return bad;
	}
}
