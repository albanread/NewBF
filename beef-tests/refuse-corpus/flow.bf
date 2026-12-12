// N39: a method that can end without its value, and a variable read before it
// has one.
using System;

enum Colour { Red, Green, Blue }
enum Shape { case Dot; case Line(int len); case Box(int w, int h); }
class Program {
	static int None() { } // refuse: must return a `int`
	static int Half(bool b) {
		if (b) return 1;
	} // refuse: must return
	static int Loop(int n) {
		while (n > 0) { return 1; }
	} // refuse: must return
	static int Pick(int n) {
		switch (n) {
		case 0: return 1;
		case 1: return 2;
		}
	} // refuse: must return
	static int Prop { get { } } // refuse: must return
	static void NoOut(out int n) { } // refuse: `out` parameter `n`
	static void HalfOut(bool b, out int n) {
		if (b) return; // refuse: `out` parameter `n`
		n = 3;
	}
	static void Empty(int n) { if (n > 0) return; }
	static int Wrong(int n) { if (n > 0) return; return 1; } // refuse: needs a value

	static int Name(Colour c) {
		switch (c) { // refuse: leaves out `.Blue`
		case .Red: return 1;
		case .Green: return 2;
		}
	}
	static int Area(Shape s) {
		int a = 0;
		switch (s) { // refuse: leaves out `.Box`
		case .Dot: a = 1;
		case .Line(let n): a = n;
		case .Box(1, let h): a = h;
		}
		return a;
	}

	public static int32 Main() {
		int a;
		int b = a; // refuse: `a` is read
		int c;
		if (b > 2) c = 1;
		b = c; // refuse: `c` is read
		int d;
		while (b > 5) { d = 1; b--; }
		b = d; // refuse: `d` is read
		int e;
		for (int i = 0; i < b; i++) e = i;
		b += e; // refuse: `e` is read
		String s;
		b = s.Length; // refuse: `s` is read
		int f;
		switch (b) { case 1: f = 1; case 2: f = 2; }
		b = f; // refuse: `f` is read
		int g;
		g++; // refuse: `g` is read
		int h;
		if (b > 3 && Int(out h)) b = h;
		b = h; // refuse: `h` is read
		return 0;
	}
	static bool Int(out int n) { n = 1; return true; }
}
