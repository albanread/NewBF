// expect: 10
// N25: a generic method with a trailing `params Span<int>` infers its type
// arguments from the fixed arguments, a string literal infers `String`, and
// a generic method named like a class (`Test`) is a call, not a construction.
using System;

class Test {
	public int32 mX;
}

class Program {
	public static int Test<T>(T param1, params Span<int> param2) {
		int sum = 0;
		for (var v in param2) sum += v;
		return sum + Name(param1);
	}

	static int Name<T>(T v) { return 4; }
	static int Name(String v) { return v.Length; }

	public static int32 Main() {
		return (int32)Test("test", 1, 2, 3);
	}
}
