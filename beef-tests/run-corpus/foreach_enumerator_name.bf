// expect: 0
// N38: `@x` in a `for (let x in …)` is its enumerator: `.Index` everywhere,
// `.Remove()` on a List and a Dictionary. `in ref` binds the element itself.
using System;
using System.Collections;

class Program {
	static int Order(List<int> l) {
		int r = 0;
		for (let x in l) { r = r * 10 + x; }
		return r;
	}

	static int32 Main() {
		int32 bad = 0;
		int[3] a = .(1, 2, 3);
		int[] h = scope int[3] (4, 5, 6);
		List<int> l = scope .();
		for (int i < 8) { l.Add(i); }
		int sum = 0;
		for (let x in a) { sum += @x.Index * x; }
		for (let x in h) { sum += @x.Index * x; }
		for (let x in l) { sum += @x.Index * x; }
		if (sum != 8 + 17 + 140) { bad |= 1; }
		for (let x in l) { if (x % 2 == 0) { @x.Remove(); } }
		if (Order(l) != 1357) { bad |= 2; }
		for (let x in l) { if (x == 3) { @x.RemoveFast(); } }
		if (Order(l) != 175) { bad |= 4; }
		for (var x in ref l) { x += 1; }
		for (var x in ref h) { x *= 2; }
		for (var x in ref a) { x = 9; }
		if (Order(l) != 286 || h[2] != 12 || a[1] != 9) { bad |= 8; }
		for (var x in l) { if (x == 8) { @x.Current = 5; } }
		if (Order(l) != 256) { bad |= 16; }

		Dictionary<int, int> d = scope .();
		for (int i < 20) { d[i] = i * i; }
		for (let kv in d) { if (kv.key % 3 != 0) { @kv.Remove(); } }
		if (d.Count != 7 || d.ContainsKey(4) || d[18] != 324) { bad |= 32; }
		for (var kv in ref d) { *kv.valueRef += 1; }
		if (d[9] != 82) { bad |= 64; }
		int seen = 0;
		for (let x in l) {
			delegate int() f = scope () => @x.Index * 100 + x;
			seen += f();
		}
		if (seen != 313) { bad |= 128; }
		return bad;
	}
}
