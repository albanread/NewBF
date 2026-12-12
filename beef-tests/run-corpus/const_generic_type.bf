// expect: 0
// N34: const generic types, `class A<T, C> where C : const int`: each value
// of C gives a type of its own. Integer expressions, a parameter passed on to
// another const generic type, enum cases, bools and strings; `comptype(F())`
// of a method that returns one type.
using System;
using System.Collections;

enum Mode { A, B, C }

class Sized<T, TSize> where TSize : const int {
	public T[TSize] mItems;
	public static int sMade;
	public this() { sMade++; }
	public int GetVal() { return TSize; }
	public T Sum() {
		T t = default;
		for (int i < TSize) { t += mItems[i]; }
		return t;
	}
}

class Val<T, TSize> where TSize : const int {
	public int GetVal() { return TSize; }
}

class Wrap<T, TSize> where TSize : const int8 {
	Val<T, TSize> mVal = new Val<T, const TSize>() ~ delete _;
	var mVal2 = new Val<T, const TSize * 2 + 100>() ~ delete _;
	public int GetVal() { return mVal.GetVal(); }
	public int GetVal2() { return mVal2.GetVal(); }
}

class Moded<TMode> where TMode : const Mode {
	public int Test() {
		Mode m = TMode;
		if (m == .A) { return 1; }
		return 0;
	}
}

class Named<TName, TOn> where TName : const String where TOn : const bool {
	public int Length() {
		String s = TName;
		return TOn ? s.Length : -1;
	}
}

class Gen<TDesc> where TDesc : const String {
	[OnCompile(.TypeInit), Comptime]
	static void Init() { Compiler.EmitTypeBody(typeof(Self), TDesc); }
}

class Scale<N> where N : const int {
	public typealias TA = comptype(GetVal(10, N));
	public const int cTimesTen = 10 * N;
	[Comptime]
	static Type GetVal(int a, int b) { return typeof(float); }
}

struct Row<W> where W : const int {
	public int[W] mCells;
	public int Width => W;
}

class Program {
	static int TakesRow(Row<2> r) { return r.mCells[0] * 10 + r.mCells[1]; }

	public static int32 Main() {
		int32 bad = 0;
		Sized<int32, const 3> s = scope .();
		for (int i < 3) { s.mItems[i] = (int32)i + 5; }
		if (s.GetVal() != 3 || s.Sum() != 18) { bad |= 1; }
		let t = scope Sized<int32, 4>();
		let u = scope Sized<int32, 2 + 2>();
		if (t.GetVal() != 4 || Sized<int32, 3>.sMade != 1 || Sized<int32, 4>.sMade != 2) { bad |= 2; }

		Wrap<float, const 12> w = scope .();
		if (w.GetVal() != 12 || w.GetVal2() != 124) { bad |= 4; }
		Wrap<float, const -45> w2 = scope .();
		if (w2.GetVal() != -45 || w2.GetVal2() != 10) { bad |= 8; }

		Moded<const Mode.A> ma = scope .();
		Moded<const Mode.C> mc = scope .();
		if (ma.Test() != 1 || mc.Test() != 0) { bad |= 16; }
		let n = scope Named<"four", true>();
		let n2 = scope Named<"four", false>();
		if (n.Length() != 4 || n2.Length() != -1) { bad |= 32; }

		Gen<"public int mA = 123;"> g = scope .();
		if (g.mA != 123) { bad |= 64; }
		Scale<7>.TA f = 2.5f;
		if (f * 2 != 5.0f || Scale<7>.cTimesTen != 70 || sizeof(decltype(f)) != 4) { bad |= 128; }

		List<Row<2>> rows = scope .();
		Row<2> r = .();
		r.mCells[0] = 4;
		r.mCells[1] = 2;
		rows.Add(r);
		if (TakesRow(rows[0]) != 42 || r.Width != 2) { bad |= 256; }
		return bad;
	}
}
