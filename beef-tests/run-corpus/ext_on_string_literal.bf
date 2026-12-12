// expect: 253
// N25: an extension method on `String` called on a string literal
// (`"Abc".Remove(1.2f, 2.3f)`, upstream's ExtensionMethods.bf).
using System;

static class E {
	public static int Remove(this String str, float val, float val2) { return 123 + str.Length; }
}

class Program {
	public static int32 Main() {
		String s = "Abc";
		int a = s.Remove(1.2f, 2.3f);
		int b = "Abcd".Remove(1.2f, 2.3f);
		return (int32)(a + b);
	}
}
