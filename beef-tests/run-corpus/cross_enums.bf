// expect: 0
// N37: payload enums through results, dictionaries and switches.
using System;
using System.Collections;
enum Sh { case Circle(float r); case Rect(int w, int h); case Pt; public int Area() { switch (this) { case .Circle(let r): return (int)(r * r * 3); case .Rect(let w, let h): return w * h; case .Pt: return 0; } } }
enum E8 : uint8 { A = 200, B, C = 255 }
enum Fl { None = 0, X = 1, Y = 2, Z = 4, XY = X | Y }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static Result<int> Parse(StringView s) { if (s == "42") return 42; return .Err; }
	static Result<int, String> Er(bool b) { if (b) return .Err("bad"); return 4; }
	static Result<void> V(bool b) { if (b) return .Err; return .Ok; }
	static Result<int> Chain(StringView s) { return .Err; }
	static int32 Main() {
		List<Sh> l = scope .(); l.Add(.Rect(2, 3)); l.Add(.Pt); l.Add(.Circle(2)); int t = 0; for (var s in l) t += s.Area(); T("enum list", t == 18);
		l[0] = .Rect(5, 5); if (l[0] case .Rect(let w, let h)) T("pat", w == 5 && h == 5); else T("pat", false);
		if (l[0] case .Rect(var w2, ?)) { w2 = 9; } T("pat copy", l[0].Area() == 25);
		T("eq", l[1] == .Pt); T("neq", l[0] != .Rect(5, 6)); T("eq2", l[0] == .Rect(5, 5));
		E8 e = .B; T("e8", (int)e == 201 && e > .A && e < .C); e++; T("e8++", (int)e == 202);
		Fl f = .X | .Z; T("flag", f.HasFlag(.X) && !f.HasFlag(.Y)); f &= ~.X; T("flag&", f == .Z); f |= .XY; T("flag|", (int)f == 7);
		int sw = 0; switch (e) { case .A: sw = 1; case .B: sw = 2; default: sw = 3; } T("switch", sw == 3);
		switch (5) { case 1, 5: sw = 10; fallthrough; case 2: sw += 1; default: sw = 0; } T("fall", sw == 11);
		String str = "two"; switch (str) { case "one": sw = 1; case "two": sw = 2; default: sw = 0; } T("str switch", sw == 2);

		T("parse", Parse("42") case .Ok(42)); T("parse err", Parse("x") case .Err);  T("chain err", Chain("q") case .Err);
		if (Er(true) case .Err(let m)) T("err s", m == "bad"); else T("err s", false); T("void", V(false) case .Ok); T("void2", V(true) case .Err);

		int? n1 = null; int? n2 = 5; T("??", (n1 ?? 3) == 3 && (n2 ?? 3) == 5);
		var n3 = n1 + n2; T("lift", !n3.HasValue);
		T("null cmp", !(n1 < n2));
		T("n==", n1 == null && n2 == 5);
		Dictionary<String, int> d = scope .(); d["a"] = 1; String k = scope .("a"); T("str key", d[k] == 1 && d.ContainsKey("a"));
		d["a"] += 5; T("d+=", d["a"] == 6);
		d.Remove("a"); T("rm", d.Count == 0);
		d.Add("q", 2); T("add", d.Count == 1); if (d.TryAdd("q", 3)) T("tryadd", false);  T("gv", d.GetValueOrDefault("z") == 0);
		HashSet<int> hs = scope .(); hs.Add(1); T("hs", !hs.Add(1) && hs.Contains(1) && hs.Count == 1);
		return sBad;
	}
}
