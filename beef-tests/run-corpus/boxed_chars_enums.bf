// expect: 0
// N37: a `char8` in an `Object` is a `char8`, not a `uint8`; a boxed payload
// enum or tuple has its text.
using System;

enum Shape { case Sq(int a, char8 c); case None; }

class Program {
	public static int32 Main() {
		int32 bad = 0;
		Object oc = 'x';
		Object ob = (uint8)65;
		Object ou = (char32)0xE9;
		if (!(oc is char8) || oc is uint8) { bad |= 1; }
		if (!(ob is uint8) || ob is char8) { bad |= 2; }
		if (!(ou is char32) || ou is uint32) { bad |= 4; }
		String s = scope .();
		oc.ToString(s);
		ob.ToString(s);
		ou.ToString(s);
		if (s != "x65\u{e9}") { bad |= 8; }
		if ((char8)oc != 'x' || (uint8)ob != 65) { bad |= 16; }
		Object os = Shape.Sq(2, 'b');
		Object ot = (1, true);
		s.Clear();
		os.ToString(s);
		ot.ToString(s);
		if (s != "Sq(2, b)(1, true)") { Console.WriteLine(s); bad |= 32; }
		return bad;
	}
}
