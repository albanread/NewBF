// expect: 0
// N44: deep and long expressions, read once each (each depth took twice the
// time of the one before); `(a) as T`; `var v;` of any local; `: base(.(…))`.
using System;
using System.Collections;

class Chain {
	public int mSum;
	public Chain Plus(int n) { mSum += n; return this; }
	public Chain Add(delegate int(int x) f) { mSum += f(1); return this; }
}

struct Rect { public int mW, mH; public this(int w, int h) { mW = w; mH = h; } }
class Shape { public int mArea; public String mName; public this(StringView name, Rect r) { mName = new .(name); mArea = r.mW * r.mH; } public ~this() { delete mName; } }
class Square : Shape { public this(int n) : base("square", .(n, n)) { } }
class Empty : Shape { public this() : base(.("empty", 2), .(0, 0)) { mArea--; } }

struct Holds { public int mN; public T Get<T>() => (T)(Object)"held"; }

class Program {
	static int One(int n) => n;
	static int One(String s) => s.Length;
	static Result<Holds> Make() => Holds();

	static int Main() {
		let c = scope Chain();
		int n = 99;
		if (c.Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).Plus(1).mSum != 40) return 1;
		if (c.Add(scope (x) => x + 0).Add(scope (x) => x + 1).Add(scope (x) => x + 2).Add(scope (x) => x + 3).Add(scope (x) => x + 4).Add(scope (x) => x + 5).Add(scope (x) => x + 6).Add(scope (x) => x + 7).Add(scope (x) => x + 8).Add(scope (x) => x + 9).Add(scope (x) => x + 10).Add(scope (x) => x + 11).Add(scope (x) => x + 12).Add(scope (x) => x + 13).Add(scope (x) => x + 14).Add(scope (x) => x + 15).Add(scope (x) => x + 16).Add(scope (x) => x + 17).Add(scope (x) => x + 18).Add(scope (x) => x + 19).Add(scope (x) => x + 20).Add(scope (x) => x + 21).Add(scope (x) => x + 22).Add(scope (x) => x + 23).Add(scope (x) => x + 24).Add(scope (x) => x + 25).Add(scope (x) => x + 26).Add(scope (x) => x + 27).Add(scope (x) => x + 28).Add(scope (x) => x + 29).Add(scope (x) => x + 30).Add(scope (x) => x + 31).Add(scope (x) => x + 32).Add(scope (x) => x + 33).Add(scope (x) => x + 34).Add(scope (x) => x + 35).Add(scope (x) => x + 36).Add(scope (x) => x + 37).Add(scope (x) => x + 38).Add(scope (x) => x + 39).mSum != 860) return 2;
		if (((((((((((((((((((((((((((((((((((((((((One(1) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) + One(1)) != 41) return 3;
		if ((n == 0 ? 0 : (n == 1 ? 1 : (n == 2 ? 2 : (n == 3 ? 3 : (n == 4 ? 4 : (n == 5 ? 5 : (n == 6 ? 6 : (n == 7 ? 7 : (n == 8 ? 8 : (n == 9 ? 9 : (n == 10 ? 10 : (n == 11 ? 11 : (n == 12 ? 12 : (n == 13 ? 13 : (n == 14 ? 14 : (n == 15 ? 15 : (n == 16 ? 16 : (n == 17 ? 17 : (n == 18 ? 18 : (n == 19 ? 19 : (n == 20 ? 20 : (n == 21 ? 21 : (n == 22 ? 22 : (n == 23 ? 23 : (n == 24 ? 24 : (n == 25 ? 25 : (n == 26 ? 26 : (n == 27 ? 27 : (n == 28 ? 28 : (n == 29 ? 29 : (n == 30 ? 30 : (n == 31 ? 31 : (n == 32 ? 32 : (n == 33 ? 33 : (n == 34 ? 34 : (n == 35 ? 35 : (n == 36 ? 36 : (n == 37 ? 37 : (n == 38 ? 38 : (n == 39 ? 39 : n)))))))))))))))))))))))))))))))))))))))) != 99) return 4;
		if (One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(One(1)))))))))))))))))))))))))))))))))))))))) != 1) return 5;

		Object o = scope Square(3);
		if (((o) as Square).mArea != 9 || !((o) is Shape) || (o) is String || ((Shape)o).mName != "square") return 6;
		let e = scope Empty();
		if (e.mName != "pty" || e.mArea != -1) return 7;
		Result<int> r = 4;
		if (!((r) case .Ok(4))) return 8;

		if (Make() case .Ok(let v)) {
			var v;
			v.mN++;
			if (v.Get<Object>().ToString(.. scope .()) != "held" || v.mN != 1) return 9;
		} else return 10;
		for (let k in int8[2](126, 127)) { var k; k++; if (k != (@k.Index == 0 ? 127 : -128)) return 11; }
		return 0;
	}
}
