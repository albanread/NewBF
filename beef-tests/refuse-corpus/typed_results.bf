using System;
using System.Collections;

// N40: what a mixin, a local function, a method of a type parameter's
// interface, a comparison, an indexer and a character's property
// give has a type, so putting it into another is said.
class Program {
	static mixin Twice(int x) { x * 2 }
	static mixin Bump(int x) { x++; }
	interface IV { int V(); }
	static void G<T>(T t) where T : IV { String s = t.V(); } // refuse: cannot convert `int` to `String`
	public static int Main() {
		int x = 5;
		char8 c = 'a';
		String a = Twice!(x); // refuse: cannot convert `int` to `String`
		int b = Bump!(x); // refuse: cannot convert `void` to `int`
		int e = c.IsDigit; // refuse: cannot convert `bool` to `int`
		int g(int n) => n + 1;
		String h = g(4); // refuse: cannot convert `int` to `String`
		String i = x == 5; // refuse: cannot convert `bool` to `String`
		let l = scope List<int32>();
		int32 k = 0;
		String j = l[k]; // refuse: cannot convert `int32` to `String`
		String m = int32.Parse("4"); // refuse: cannot convert `Result<int32, ParseError>` to `String`
		return 0;
	}
}
class Null {
	public int mN = 3;
	public int K() => 4;
	static int Go(Null a, Result<int> r) {
		int n = a?.mN; // refuse: cannot convert `int?` to `int`
		if (a?.K() > 3) { n = a?.K() ?? 0; }
		return r ?? n; // refuse: `??` cannot follow a `Result<int>`, which is never null
	}
}

class Copies
{
	struct S { public int mX; }
	static S Get() => .();
	static void Take(params int32[] a) { }

	static void Run()
	{
		Get().mX = 4; // refuse: cannot assign to a field of `Get()`
		Get().mX++; // refuse: cannot change a field of `Get()`
		int[] a = scope .(1, 2);
		Take(params a); // refuse: `params` is given a `int[]` where the method takes `params int32[]`
	}
}

class Lambdas
{
	static void Run()
	{
		let f = scope () => 3; // refuse: cannot tell the type of this lambda
	}
}

class Spans
{
	static void Run()
	{
		char8[8] b = default;
		let s = Span<char8>(&b); // refuse: cannot convert `char8[8]*` to `char8[]`
		let t = Span<char8>(&b, 8);
	}
}
