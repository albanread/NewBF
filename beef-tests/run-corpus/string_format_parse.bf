// expect: 0
// N7: composite formatting as upstream (`{0}`, `{0:X}`, `{0,5}`, `{0,-5}`,
// `{{`), int/float ToString and Parse, String helpers. Returns the number of
// mismatches (0 = all good), printing each one.
class Vec {
	public int32 x;
	public int32 y;
	public void ToString(String s) { s.AppendF("({0}, {1})", x, y); }
}
class Plain { }
class Program {
	static int32 sBad = 0;
	static void Check(String got, String want) {
		if (!got.Equals(want)) {
			Console.WriteLine("got [{0}] want [{1}]", got, want);
			sBad += 1;
		}
	}
	public static int32 Main() {
		String s = scope String();
		s.AppendF("{0}|{1:X}|{2:x4}|{3,5}|{4,-5}|{{{5}}}", 42, 255, 10, "ab", 7, -3);
		Check(s, "42|FF|000a|   ab|7    |{-3}");
		s.Clear();
		int32 neg = -1;
		s.AppendF("{0:X}/{1:D3}/{2}/{3}", neg, 7, true, 'c');
		Check(s, "FFFFFFFF/007/True/c");
		s.Clear();
		s.AppendF("{0} {1} {2:F2} {3} {1}", 1.5, 0.1f, 3.14159, 100.0);
		Check(s, "1.5 0.1 3.14 100 0.1");
		Vec v = scope Vec();
		v.x = 3; v.y = -4;
		String f = String.Format("v={0} p={1}", v, scope Plain());
		Check(f, "v=(3, -4) p=Plain");
		delete f;

		s.Clear();
		int32 n = 1234;
		n.ToString(s);
		(2.5).ToString(s);
		uint64 big = 18446744073709551615;
		big.ToString(s);
		Check(s, "12342.518446744073709551615");

		switch (Int32.Parse("  -77 ")) {
		case .Ok(let p): if (p != -77) { sBad += 1; }
		case .Err: sBad += 1;
		}
		switch (Int32.Parse("12x")) {
		case .Ok: sBad += 1;
		case .Err(let e): if (e != .InvalidChar) { sBad += 1; }
		}
		if (Int32.Parse("99999999999") case .Ok) { sBad += 1; }
		if (int32.Parse("5").Value != 5) { sBad += 1; }
		if (Double.Parse("2.25").Value != 2.25) { sBad += 1; }

		String t = scope String("  Hello, World  ");
		String tr = new String(t);
		tr.Trim();
		Check(tr, "Hello, World");
		if (!tr.Contains("lo, W") || tr.Contains("xyz") || !tr.StartsWith("Hell")) { sBad += 1; }
		tr.Replace("World", "Beef");
		Check(tr, "Hello, Beef");
		String up = new String(tr);
		up.ToUpper();
		Check(up, "HELLO, BEEF");
		int n = 0;
		for (let p in tr.Split(',')) { if (n++ == 1) { Check(scope String(p), " Beef"); } }
		if (n != 2) { sBad += 1; }
		delete up;
		delete tr;
		return sBad;
	}
}
