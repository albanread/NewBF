// expect: 0
// N37: `$"{x}"`, `AppendF("{}", x)`, `Append(x)` and `ToString` give a value
// the text of its type where the machine type alone does not say: the case of
// an enum, the number of a `uint8`, the character of a `char8` or a `char32`,
// `Case(a, b)` of a payload enum, `(a, b)` of a tuple, `null` of an empty T?.
using System;
using System.Collections;

enum Col { Red, Green = 5, Blue }
enum Dup { B = 1, A = 1 }
enum Own { A, B; public override void ToString(String s) { s.Append("own"); } }
enum Shape { case Circle(int r); case Sq(int a, Col c); case Str(String s, char8 c, uint8 b); case None; }

class Holder {
	public Col mC = .Blue;
	public uint8 mB = 200;
	public Col P { get { return .Green; } }
	public Col Get(int x) { return .Red; }
}

class Program {
	static uint8 sB = 65;
	static int32 sBad = 0;
	static int32 sAt = 0;
	static uint8 U() { return 66; }

	static void Is(String got, StringView want) {
		sAt++;
		if (got != want) {
			Console.WriteLine("{}: `{}`, not `{}`", sAt, got, want);
			sBad++;
		}
		got.Clear();
	}

	public static int32 Main() {
		String s = scope .();
		Col c = .Green;
		s.AppendF($"{c}");
		Is(s, "Green");
		s.AppendF("{} {}|{,6}|{,-6}|", c, 3, c, Col.Red);
		Is(s, "Green 3| Green|Red   |");
		s.Append(c);
		Is(s, "Green");
		c = (Col)77;
		Is(scope $"{c} {(Col)5}", "77 Green");
		Dup d = .A;
		Is(scope $"{d}", "B");
		Own o = .B;
		Is(scope $"{o}", "own");

		uint8 b = 65;
		char8 ch = 'A';
		char32 e = (char32)0xE9;
		Is(scope $"{b} {ch} {e} {sB} {U()} {(uint8)7}", "65 A \u{e9} 65 66 7");
		s.AppendF("{} {} {} {:X2}", b, ch, e, b);
		Is(s, "65 A \u{e9} 41");
		b.ToString(s);
		ch.ToString(s);
		e.ToString(s);
		s.Append(b);
		Is(s, "65A\u{e9}65");

		Holder h = scope .();
		Is(scope $"{h.mC} {h.mB} {h.P} {h.Get(1)}", "Blue 200 Green Red");
		Is(scope $"{(h.mB > 3 ? Col.Red : Col.Blue)}", "Red");

		List<Col> l = scope .() { .Red, .Blue };
		for (var x in l) { s.AppendF($"{x} "); }
		s.AppendF("{}", l[1]);
		Is(s, "Red Blue Blue");
		uint8[] bytes = scope uint8[](1, 2);
		for (let x in bytes) { s.AppendF("{} ", x); }
		s.AppendF("{}", bytes[1]);
		Is(s, "1 2 2");
		Dictionary<Col, uint8> dict = scope .();
		dict[.Blue] = 9;
		for (let (k, v) in dict) { s.AppendF($"{k} {v} "); }
		for (let kv in dict) { s.AppendF($"{kv.key} {kv.value}"); }
		Is(s, "Blue 9 Blue 9");

		Col? n = .Red;
		Is(scope $"{n} {n.Value}", "Red Red");
		n = null;
		Is(scope $"{n}", "null");
		int? ni = 4;
		s.AppendF("{}", ni);
		Is(s, "4");
		Result<Col> r = .Ok(.Green);
		Is(scope $"{r.Value}", "Green");

		delegate void() f = scope () => { s.AppendF($"{h.mC} {b} {ch} {dict[.Blue]}"); };
		f();
		Is(s, "Blue 65 A 9");

		Shape sh = .Sq(2, .Blue);
		Is(scope $"{sh}", "Sq(2, Blue)");
		sh = .Str("hi", 'c', 7);
		sh.ToString(s);
		Is(s, "Str(hi, c, 7)");
		Is(scope $"{Shape.None}", "None");
		(int a, Col c) t = (1, .Blue);
		Is(scope $"{t} {t.c}", "(1, Blue) Blue");
		s.AppendF("{}", (1, 2.5f, "a", 'c', true));
		Is(s, "(1, 2.5, a, c, True)");
		return sBad;
	}
}
