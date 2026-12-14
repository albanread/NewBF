// expect: 0
// N44: which of several methods or constructors is called: by what an array or
// a pointer is of, by `Span` beside an interface, by what `where` asks.
using System;
using System.Collections;

interface ISized { int Size { get; } }
struct Coin : ISized { public int Size => 3; }
struct Plain { public int mA = 3; }
class Fresh { public int mA = 1; }
class Asks { public int mA; public this(int a) { mA = a; } }

class Pick {
	public int mWhich;
	public this(int8[] a) { mWhich = 1; }
	public this(int32[] a) { mWhich = 2; }
	public this(void* a) { mWhich = 3; }
	public this(Span<int> a) { mWhich = 4; }
}
class Below : Pick {
	public this(int32[] a) : base(a) { }
	public this(int8[] a, int n) : base(a) { }
}

class Kind<T> {
	public int Of() => 1;
	public int Of() where T : struct => 2;
	public int Of() where T : class => 3;
	public int Of() where T : class, new => 4;
}

class Program {
	static int Arr(int8[] a) => 1;
	static int Arr(int32[] a) => 2;
	static int Arr(void* a) => 3;
	static int Ptr(int* a) => 1;
	static int Ptr(char8* a) => 2;
	static int Ptr(int[] a) => 3;
	static int View(Span<int> s) => s.Length;
	static int View(ISized s) => 10;
	static int View(Fresh f) => 20;
	static int Fn(delegate int(int) f) => 1;
	static int Fn(function int(int) f) => 2;
	static int Same(int a) => a;

	static T Make<T>() where T : struct, new { return T(); }
	static T Make<T>() where T : class, new { return new T(); }
	static T Make<T>() { return default; }
	static int What<T>() => 1;
	static int What<T>() where T : struct => 2;
	static int What<T>() where T : class => 3;
	static int What<T>() where T : class, new => 4;

	static int Main() {
		int8 b = 1;
		int n = 2;
		char8 c = 'a';
		if (Arr(scope int8[1]) != 1 || Arr(scope int32[1]) != 2 || Arr(&b) != 3) return 1;
		if (Ptr(&n) != 1 || Ptr(&c) != 2 || Ptr(scope int[1]) != 3) return 2;
		int[] many = scope .(1, 2, 3);
		int[2] two = .(1, 2);
		if (View(many) != 3 || View(scope int[4]) != 4 || View(two) != 2 || View(Coin()) != 10 || View(scope Fresh()) != 20) return 3;
		function int(int) f = => Same;
		delegate int(int) d = scope => Same;
		if (Fn(f) != 2 || Fn(d) != 1) return 4;
		if ((scope Pick(scope int8[1])).mWhich != 1 || (scope Pick(scope int32[1])).mWhich != 2 || (scope Pick(&b)).mWhich != 3 || (scope Pick(Span<int>(many))).mWhich != 4) return 5;
		if ((scope Below(scope int32[1])).mWhich != 2 || (scope Below(scope int8[1], 1)).mWhich != 1) return 6;
		if ((scope Kind<int>()).Of() != 2 || (scope Kind<Fresh>()).Of() != 4 || (scope Kind<Asks>()).Of() != 3) return 7;
		if (What<int>() != 2 || What<Fresh>() != 4 || What<Asks>() != 3) return 8;
		let made = Make<Fresh>();
		defer delete made;
		if (Make<Plain>().mA != 3 || made.mA != 1 || Make<int>() != 0) return 9;
		return 0;
	}
}
