// expect: 0
// N17: a lambda captures the locals named in an interpolated string
// (`$"{j},"`, Delegates.bf:194) and in a lambda nested in its body; the
// nested lambda gets its signature from its declared local type.
using System;
class Program {
	public static int32 Main() {
		int32 bad = 0;
		String s = scope .();
		for (int i = 0; i < 3; i++) {
			int j = i * 2;
			Action a = scope () => { s.Append($"{j},"); };
			a();
		}
		if (s != "0,2,4,") { bad |= 1; }
		int k = 5;
		Func<int> outer = scope () => {
			Func<int> inner = scope () => k + 1;
			return inner() * 10;
		};
		if (outer() != 60) { bad |= 2; }
		return bad;
	}
}
