// expect: 0
// N44: forms that were refused: `.Parse` and `.MaxValue` of the number that is
// wanted; one of several local functions as a value; named arguments of a
// mixin; an enum's conversion to a class or a struct; overloads told apart by
// the class or struct that `where` names.
using System;
using System.Collections;

class Name { public int mX; public this(int x) { mX = x; } }
struct Price { public int mN; }
enum Coin {
	One, Two;
	public static operator Name(Coin c) => new Name((int)c + 1);
	public static operator Price(Coin c) => .() { mN = (int)c * 10 };
	public static operator StringView(Coin c) => c == .One ? "one" : "two";
}
static class Help { public static mixin Over(int a, int b) { a / b } }

class Program {
	static int Two(function int(int) f) => f(1);
	static int Go(delegate int(int, int) f) => f(3, 4);
	static delegate int(int) Make() { int F(int a) => a + 1; int F(float a) => 4; return new => F; }
	static int32 Seven() { return .Parse("7"); }
	static int Len(StringView s) => s.Length;
	static Price Give(Coin c) => c;
	static mixin Sub(int a, int b = 2, int c = 0) { a - b - c }
	static mixin Set(var v, int to) { v = to; }
	static int Kind<T, U>(T t) where T : Span<U> { return t.Length; }
	static int Kind<T>(T t) where T : List<int> { return t.Count * 10; }
	static int Kind<T>(T t) where T : struct { return 7; }

	static int Main() {
		uint8 c = .Parse("7");
		float f = .Parse("1.5");
		int big = .MaxValue;
		c += .Parse("3");
		if (c != 10 || f != 1.5f || big != int.MaxValue || Seven() != 7 || c == .MaxValue) return 1;

		int k = 10;
		int F(int a) => a + k;
		int F(int a, int b) => a * b + k;
		int F(float a) => (int)(a * 2);
		delegate int(int) one = scope => F;
		delegate int(float) half = scope => F;
		if (one(3) != 13 || half(1.5f) != 3 || Go(scope => F) != 22) return 2;
		int G(int a) => a + 1;
		int G(bool a) => 9;
		function int(bool) g = => G;
		if (Two(=> G) != 2 || g(true) != 9) return 3;
		let made = Make();
		defer delete made;
		if (made(4) != 5) return 4;

		int n = 0;
		Set!(to: 5, v: n);
		if (Sub!(b: 3, a: n) != 2 || Sub!(a: 10) != 8 || Sub!(10, c: 1) != 7 || Help.Over!(b: 2, a: 9) != 4) return 5;

		Name name = Coin.Two;
		defer delete name;
		Price p = Coin.Two;
		StringView v = Coin.One;
		if (name.mX != 2 || p.mN != 10 || v != "one" || Len(Coin.Two) != 3 || Give(.One).mN != 0) return 6;

		int[3] a = .(1, 2, 3);
		Span<int> s = a;
		if (Kind(s) != 3 || Kind(scope List<int>() { 1, 2 }) != 20 || Kind(5) != 7) return 7;
		return 0;
	}
}
