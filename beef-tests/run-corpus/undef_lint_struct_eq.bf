// expect: 0
// N10: values the undef lint used to find. A struct with no `operator==`
// compares memberwise (`List<Pt>.IndexOf` over it used to branch on
// `undef`), `default` of a struct is all zeros (it was `undef`), and
// `T x = ?;` stores nothing, then the fields written are read back.
struct Pt { public int32 x; public int32 y; public float f; }
struct Outer { public Pt a; public int64 n; }
class Program {
	static Pt Zero() { return default; }
	public static int32 Main() {
		int32 bad = 0;
		Pt p = .{ x = 1, y = 2, f = 0.5f };
		Pt q = .{ x = 1, y = 2, f = 0.5f };
		Pt r = .{ x = 1, y = 3, f = 0.5f };
		if (!(p == q)) { bad += 1; }
		if (p == r) { bad += 2; }
		if (!(p != r)) { bad += 4; }
		Outer o1 = .{ a = p, n = 7 };
		Outer o2 = .{ a = q, n = 7 };
		if (o1 != o2) { bad += 8; }
		let l = scope List<Pt>();
		l.Add(r);
		l.Add(p);
		if (l.IndexOf(q) != 1) { bad += 16; }
		if (!l.Contains(r)) { bad += 32; }
		Pt z = Zero();
		if (z.x != 0 || z.y != 0 || z.f != 0) { bad += 64; }
		Pt u = ?;
		u.x = 5;
		u.y = 6;
		if (u.x + u.y != 11) { bad += 128; }
		return bad;
	}
}
