// expect: 0
// N29: a `String` static initialized from a literal holds that string (it
// was left null), in a class and in an extension, with a `const`
// declared in an extension.
using System;

class Foo {
	public static String sW = "abcd";
	public static int Get() => K;
}

extension Foo {
	public const int K = 4;
	public static String sV = "abc";
}

class Program {
	public static int32 Main() {
		int32 bad = 0;
		if (Foo.sW.Length != 4 || Foo.sW != "abcd") { bad |= 1; }
		if (Foo.sV.Length != 3 || !Foo.sV.Contains('b')) { bad |= 2; }
		if (Foo.K != 4 || Foo.Get() != 4) { bad |= 4; }
		return bad;
	}
}
