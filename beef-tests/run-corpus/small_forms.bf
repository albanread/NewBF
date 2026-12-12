// expect: 0
// N39: the forms the Beef book found missing: loops by reference and over
// text, case ranges and `case let`, tuple patterns, several names in one
// `var`, a property's value, slices of text, `is List<int> && …`.
using System;
using System.Collections;
class Auto {
	public int P { get; set; } = 8;
	public String Name { get; } = new String("n") ~ delete _;
	public static int Count { get; set; } = 3;
	public int Twice => P * 2;
	public static String Title { get; set; } = new String("t") ~ delete _;
	protected List<int> Items { get; } = new .() { 4, 5 } ~ delete _;
	public int Sum => Items[0] + Items[1];
	static int sGone = 0;
	public ~this() { sGone++; }
	public static int Gone => sGone;
}
struct Two {
	public int a, b;
	public this(int a, int b) { this.a = a; this.b = b; }
	public static Two operator+(Two x, Two y) => .(x.a + y.a, x.b + y.b);
}
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Band(int n) { switch (n) { case 0...5: return 1; case 6..<10, 20: return 2; case let q when q > 100: return q; case let q: return -q; } }
	static int Pair((int, int) t) { switch (t) { case (3, let z): return z; case (let a, 4) when a > 5: return a * 10; default: return 0; } }
	static StringView Grade(float f) { switch (f) { case 0.0f..<0.5f: return "low"; case 0.5f...1.0f: return "high"; default: return "out"; } }
	static int32 Main() {
		List<int> l = scope .() { 1, 2 };
		for (var x in ref l) x *= 2;
		for (var ref x in l) x += 1;
		for (ref int x in ref l) x *= 10;
		T("ref", l[0] == 30 && l[1] == 50);
		int sum = 0;
		for (let x in l) sum += @x.Index * x;
		T("index", sum == 50);
		String text = scope String("abc"); StringView view = text;
		int chars = 0;
		for (let c in text) chars += c - 'a';
		for (let c in view) chars += c - 'a';
		for (let c in text.RawChars) chars += c - 'a';
		T("chars", chars == 9);
		sum = 0;
		for (let x in int[](4, 5)) sum += x;
		for (let x in int[2](6, 7)) sum += x;
		T("literal", sum == 22);
		T("ranges", Band(0) == 1 && Band(5) == 1 && Band(6) == 2 && Band(9) == 2 && Band(20) == 2 && Band(10) == -10 && Band(101) == 101);
		T("tuples", Pair((3, 9)) == 9 && Pair((7, 4)) == 70 && Pair((5, 4)) == 0);
		T("fractions", Grade(0.25f) == "low" && Grade(1) == "high" && Grade(2) == "out");
		int n = 5;
		T("if case", (n case 0...5) && !(n case 0..<5) && (n case 5));
		if (n case let q && q > 3) T("case let", q == 5); else sBad++;
		var a = 1, b = 2.5;
		T("several", a + b == 3.5);
		let p = scope Auto();
		T("property", p.P == 8 && p.Name == "n" && p.Twice == 16 && Auto.Count == 3);
		p.P = 4; Auto.Count++;
		T("owned", Auto.Title == "t" && p.Sum == 9);
		T("set", p.P == 4 && Auto.Count == 4);
		T("slices", view[1...2] == "bc" && view[0..<2] == "ab" && text[1...] == "bc" && view[^1] == 'c' && text[^3] == 'a');
		Two t = .(1, 2) + .(3, 4);
		Two u = t + .(1, 1);
		T("dots", t.a == 4 && t.b == 6 && u.b == 7);
		Object o = l; bool ready = true;
		T("is", o is List<int> && ready && !(o is List<String> || !ready));
		int[] arr = scope .(1, 2, 3);
		arr[^2] = 9;
		T("from end", arr[^1] == 3 && arr[1] == 9);
		int* at = &arr[0];
		int s = *(at++); s += *(at++) * 10;
		T("post", s == 91);
		return sBad;
	}
}
