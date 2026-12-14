// expect: 0
// N44: an enum whose cases have no values as an interface: assigned, passed,
// boxed, in generic code; with the interface's own bodies; and its own
// members by their bare names.
using System;
using System.Collections;

interface IS { int Size(); int More(int n) => Size() + n; int Wide { get; } }
interface IG<T> { T Get(T x); }
interface IM { void Next() mut; static Self First(); }
enum En : IS, IM {
	A, B, C;
	public int Size() => One() + (int)Underlying;
	int One() => 1;
	int Ten => 10;
	public int Wide => Ten * Size();
	public void Next() mut { this = .C; }
	public static En First() => .B;
}
enum Other : uint8, IS, IG<int> { X, Y = 4; public int Size() => 50; public int Wide => 60; public int Get(int x) => x + (int)this; }
enum Late { P, Q }
extension Late : IS { public int Size() => (int)this + 100; public int Wide => 0; }
class Hold<T> where T : IS { public T[] mA = new T[2] ~ delete _; public int Sum() { int n = 0; for (let x in mA) n += x.Size(); return n; } }

class Program {
	static int Of<T>(T t) where T : IS => t.Size() * 100 + t.More(3) + t.Wide;
	static int Face(IS i) => i.Size() * 100 + i.More(3) + i.Wide;
	static int Over(IS i) => 1;
	static int Over(int i) => 2;
	static void Go<T>(ref T t) where T : IM { t.Next(); }
	static int First<T>() where T : IM, IS => T.First().Size();
	static int Many(params Span<IS> a) { int n = 0; for (let x in a) n = n * 10 + x.Size(); return n; }
	static En Get() => .C;
	static IS Make() => new box En.B;

	static int Main() {
		IS i = En.B;
		if (i.Size() != 2 || i.More(3) != 5 || i.Wide != 20) return 1;
		if (Of(En.B) != 225 || Face(En.B) != 225 || Of(Other.Y) != 5113 || Face(Other.Y) != 5113) return 2;
		i = Get();
		if (i.Size() != 3 || !(i is En) || i is Other || (En)i != .C) return 3;
		Object o = scope box En.A;
		if (let s = o as IS) { if (s.Size() != 1) return 4; } else return 5;
		IG<int> g = Other.Y;
		if (g.Get(3) != 7 || Late.Q.Size() != 101) return 6;
		i = Late.Q;
		if (i.Size() != 101 || Over(En.A) != 1 || Over(3) != 2) return 7;
		let h = scope Hold<En>();
		h.mA[1] = .B;
		if (h.Sum() != 3 || Many(En.A, Other.X, En.C) != 603) return 8;
		En e = .A;
		Go(ref e);
		if (e != .C || First<En>() != 2) return 9;
		let m = Make();
		defer delete m;
		let t = scope String();
		m.ToString(t);
		t.AppendF(" {} {}", m, m.GetType());
		if (t != "B B En") return 10;
		return 0;
	}
}
