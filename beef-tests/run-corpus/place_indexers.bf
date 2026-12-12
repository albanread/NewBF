// expect: 0
// N37: `l[0].x = 7`, `l[0].Inc()`, `d[k].x = 1` change the element, not a copy
// (upstream's indexers return `ref T`); boxes, interfaces and captures beside.
using System;
using System.Collections;
struct P { public int x; public int y; public this(int a, int b) { x = a; y = b; } public void Inc() mut { x++; } public int Sum() => x + y; }
class Box<T> { public T mV; public this(T v) { mV = v; } public T Get() => mV; public ref T R => ref mV; }
interface IShape { int Area { get; } int Scale { get; set; } int Dbl(); }
class Sq : IShape { public int mS; public int mK = 1; public this(int s) { mS = s; } public int Area => mS * mS * mK; public int Scale { get { return mK; } set { mK = value; } } public int Dbl() => Area * 2; }
struct Rc : IShape { public int w, h, k; public this(int a, int b) { w = a; h = b; k = 1; } public int Area => w * h * k; public int Scale { get { return k; } set mut { k = value; } } public int Dbl() => Area * 20; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int ViaG<X>(X s) where X : IShape { return s.Area; }
	static int32 Main() {
		List<P> l = scope .(); l.Add(.(1, 2)); l.Add(.(3, 4));
		var c = l[0]; c.x = 100; T("copy", l[0].x == 1);
		l[0].x = 7; T("elem write", l[0].x == 7); l[1].Inc(); T("elem mut", l[1].x == 4);
		for (var e in l) { e.x = 50; } T("foreach copy", l[0].x == 7);
		l[0].x = 60; l[1].x = 60; T("foreach ref", l[0].x == 60 && l[1].x == 60);
		Box<P> b = scope .(.(5, 6)); b.mV.Inc(); T("box field", b.mV.x == 6); b.Get().Sum(); b.R.x = 9; T("ref prop", b.mV.x == 9);
		P[] arr = scope P[2]; arr[0] = .(1, 1); arr[1] = arr[0]; arr[1].x = 2; T("arr copy", arr[0].x == 1 && arr[1].x == 2);
		IShape i = scope Sq(3); ((Sq)i).mK = 2; T("iface prop", i.Area == 18); T("iface default", i.Dbl() == 36);
		T("gen iface", ViaG<Rc>(Rc(2, 3)) == 6); T("gen iface2", ViaG<Sq>(scope Sq(2)) == 4);
		Dictionary<int, P> d = scope .(); d[1] = P(1, 2); if (d.TryGetValue(1, var got)) { got.x = 99; } T("dict copy", d[1].x == 1);
		d[1].x = 5; T("dict write", d[1].x == 5);
		List<delegate int(int)> fs = scope .();
		for (int k < 3) { fs.Add(scope:: [=] (z) => z + k); }
		int tot = 0; for (var f in fs) tot = tot * 10 + f(1); T("loop capture", tot == 123);
		int cnt = 0; delegate void() inc = scope [&] () => { cnt++; }; inc(); inc(); T("ref capture", cnt == 2);
		int v = 5; delegate int() val = scope () => v; v = 6; T("val capture", val() == 5);
		P p1 = .(1, 2); P p2 = p1; p2.x = 9; T("struct copy", p1.x == 1); P* pp = &p1; pp.x = 4; T("ptr", p1.x == 4); (*pp).Inc(); T("ptr2", p1.x == 5);
		(int a, int b) tp = (1, 2); var tq = tp; tq.a = 5; T("tuple copy", tp.a == 1);
		List<List<int>> ll = scope .(); ll.Add(scope .() { 1, 2 }); ll[0].Add(3); T("nested", ll[0].Count == 3 && ll[0][2] == 3);
		l.Insert(0, .(0, 0)); T("insert", l.Count == 3 && l[0].x == 0 && l[1].x == 60); l.RemoveAt(0); T("removeat", l[0].x == 60);
		List<int> srt = scope .() { 3, 1, 2 };
		String s1 = "ab"; String s2 = scope $"a{'b'}"; T("str ==", s1 == s2); T("str ref", !(s1 === s2));
		T("sv", StringView("hello", 1, 3) == "ell");
		return sBad;
	}
}
