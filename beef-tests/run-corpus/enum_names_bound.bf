// expect: 0
// N39: an enum prints its name wherever its value comes from: a pattern, an
// `if (let …)`, a tuple taken apart, an `out` argument, a delegate.
using System;
using System.Collections;
enum Colour { Red, Green }
enum Card { case Plain(Colour colour); case Joker; }
enum Both { case A(int x, Colour c, float y); case B(Colour c); }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, StringView got, StringView want) { if (got == want) return; sBad++; Console.WriteLine("BAD {}: {}", n, got); }
	static void Out(out Colour c) { c = .Green; }
	static Colour? Maybe(bool b) => b ? Colour.Green : null;
	static (int, Colour) Pair() => (1, .Green);
	static Result<int, Colour> Res(bool b) { if (b) return 1; return .Err(.Green); }
	static Result<Colour> ResC() => .Ok(.Green);
	static void Each<V>(V v, delegate void(V) d) { d(v); }
	static int32 Main() {
		String s = scope String();
		Card card = .Plain(.Green);
		if (card case .Plain(let c)) T("pattern", $"{c}", "Green");
		switch (card) { case .Plain(let q): s.AppendF("{}", q); T("switch", s, "Green"); case .Joker: }
		Both e2 = .A(1, .Green, 2);
		switch (e2) { case .A(let x, let c, let y): T("three", $"{x} {c} {y}", "1 Green 2"); case .B(let c): sBad++; }
		if (let m = Maybe(true)) T("if let", $"{m}", "Green"); else sBad++;
		let (i, col) = Pair();
		T("tuple", $"{i} {col}", "1 Green");
		var t = Pair();
		T("tuple field", $"{t.1}", "Green");
		Out(var oc);
		T("out var", $"{oc}", "Green");
		delegate Colour() d = scope () => .Green;
		T("delegate", $"{d()}", "Green");
		function Colour() f = () => .Green;
		s.Clear(); s.Append(f()); T("function", s, "Green");
		let r = d();
		T("its result", $"{r}", "Green");
		switch (Res(false)) { case .Ok(let v): sBad++; case .Err(let e): T("err", $"{e}", "Green"); }
		if (ResC() case .Ok(let e)) T("ok", $"{e}", "Green");
		T("value", $"{ResC().Value}", "Green");
		T("or", $"{Maybe(true) ?? .Red} {Maybe(false) ?? .Red}", "Green Red");
		List<Colour> l = scope .() { .Red, .Green };
		s.Clear(); for (let x in l) s.AppendF("{} ", x); T("foreach", s, "Red Green ");
		T("back", $"{l.Back}", "Green");
		Dictionary<int, Colour> dict = scope .();
		dict[1] = .Green;
		if (dict.TryGetValue(1, let found)) T("found", $"{found}", "Green"); else sBad++;
		for (let (k, v) in dict) T("entry", $"{k} {v}", "1 Green");
		Each(Colour.Green, scope (c) => { T("lambda", $"{c}", "Green"); });
		Object o = oc;
		T("boxed", $"{o}", "Green");
		let ch = "xyz"[1];
		T("char", $"{ch}", "y");
		return sBad;
	}
}
