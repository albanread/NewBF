// expect: 0
// N44: numbers as the interfaces that their structs list, the corlib's and
// those of the program's extensions; IEquatable.
using System;
using System.Collections;

interface ISized { int Size(); }
interface IScaled<T> { T Times(T x); }

namespace System {
	extension Int32 : ISized { public int Size() => (int)this + 1; }
	extension Float : ISized, IScaled<float> { public int Size() => 4; public float Times(float x) => this * x; }
	extension Char8 : ISized { public int Size() => (int)this - (int)'a'; }
	extension Boolean : ISized { public int Size() => this ? 1 : 0; }
	extension Int : ISized { public int Size() => this * 100; }
}

class Pair : IEquatable<Pair>, IEquatable {
	public int mX;
	public this(int x) { mX = x; }
	public bool Equals(Pair o) => mX == o.mX;
	public bool Equals(Object o) { if (let p = o as Pair) return p.mX == mX; return false; }
}

class Program {
	static void Show(String s, IFormattable f, String format) { f.ToString(s, format, null); s.Append(' '); }
	static void ShowT<T>(String s, T f) where T : IFormattable { f.ToString(s, "X", null); s.Append(' '); }
	static bool Same<T>(T a, T b) where T : IEquatable<T> => a.Equals(b);
	static int Of(ISized i) => i.Size();
	static int Sum(params Span<ISized> a) { int n = 0; for (let x in a) n = n * 10 + x.Size(); return n; }

	static int Main() {
		let s = scope String();
		IFormattable f = 5;
		Show(s, f, "D4");
		Show(s, 255, "X");
		Show(s, 1.5, "0.00");
		Show(s, (uint8)7, null);
		ShowT(s, 18);
		ShowT(s, (uint16)65535);
		s.AppendF("{} {}", f, f.GetType());
		if (s != "0005 FF 1.50 7 12 FFFF 5 int") { Console.WriteLine(s); return 1; }

		int32 k = 5;
		ISized i = k;
		if (i.Size() != 6 || !(i is int32) || i is float || (int32)i != 5) return 2;
		if (Of(1.5f) != 4 || Of('c') != 2 || Of(true) != 1 || Of(3) != 300) return 3;
		if (Sum(k, 'b', false, 2.0f) != 6104) return 4;
		IScaled<float> by = 1.5f;
		if (by.Times(4) != 6) return 5;
		i = scope box k;
		if (i.Size() != 6) return 6;

		IEquatable<float> e = 1.5f;
		if (!e.Equals(1.5f) || e.Equals(2)) return 7;
		let a = scope Pair(3), b = scope Pair(3);
		IEquatable<Pair> p = a;
		IEquatable q = a;
		if (!p.Equals(b) || !q.Equals(b) || q.Equals("3") || !Same(a, b) || !Same(1.5f, 1.5f)) return 8;
		Object o = 12;
		if (let g = o as IFormattable) { let t = scope String(); g.ToString(t, "", null); if (t != "12") return 9; } else return 10;
		return 0;
	}
}
