// expect: 0
// N40: the name of an enum's value held by an `Object`, after a call that gave
// a pointer to something else than characters (it was read as a String).
using System;
using System.Collections;

enum E { A, B }

class Program {
	static void Take(String s, int32* p) { *p += 1; }
	static int Main() {
		let l = scope List<Object>();
		l.Add(E.B);
		l.Add(2.5f);
		String s = scope .();
		for (var x in l) x.ToString(s);
		int32 n = 4;
		Take(s, &n);
		return s == "B2.5" && n == 5 ? 0 : 1;
	}
}
