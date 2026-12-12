// expect: 0
// N35: `params xs` gives an array, a list or a span as the whole `params`
// argument, also through a delegate type with a `params` tail.
using System;
using System.Collections;
class Program {
	static int A(int a, params Span<int> xs) { int t = a; for (int x in xs) t += x; return t; }
	static int B(int a, params int[] xs) => A(a, params xs);
	static int L(params List<int> xs) => A(0, params xs);
	static T F<T>(params Span<T> s) { return s[0]; }
	static int G<T>(params Span<T> s) { return s.Length; }
	public static int32 Main() {
		List<int> l = scope .(); l.Add(3); l.Add(4);
		int[] arr = scope .(5, 6, 7);
		if (A(1, params l) != 8) return 1;
		if (A(1, params arr) != 19) return 2;
		if (B(1, 2, 3) != 6) return 3;
		if (B(1, params arr) != 19) return 4;
		if (F(params l) != 3) return 5;
		if (F<int>(params l) != 3) return 6;
		if (G(params l) != 2) return 7;
		if (G(params arr) != 3) return 8;
		if (F(8, 9) != 8) return 9;
		delegate int(int, params Span<int>) d = scope (a, xs) => A(a, params xs);
		if (d(1, 2, 3) != 6) return 10;
		if (d(1) != 1) return 11;
		if (d(1, params l) != 8) return 12;
		String s = scope .();
		delegate void(String, params Span<Object>) e = scope (errStr, args) => { s.AppendF(errStr, params args); };
		e("none");
		if (s != "none") return 13;
		return 0;
	}
}
