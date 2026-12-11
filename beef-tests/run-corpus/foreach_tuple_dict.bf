// expect: 0
// N9: `for (var (k, v) in d)` decomposes each Dictionary entry into its key
// and value (and `let (k, v)` / `(k, _)` the same way).
using System;
using System.Collections;
class Program {
	public static int32 Main() {
		int32 bad = 0;
		let d = scope Dictionary<int32, int32>();
		d[1] = 10; d[2] = 20; d[3] = 30;
		int32 sum = 0;
		for (var (k, v) in d) sum += k * v;
		if (sum != 140) bad += 1;
		int32 keys = 0;
		for (let (k, _) in d) keys += k;
		if (keys != 6) bad += 2;
		let names = scope Dictionary<String, int32>();
		names["ab"] = 2; names["xyz"] = 3;
		int32 n = 0;
		for (var (name, len) in names) { if (name.Length == len) n++; }
		if (n != 2) bad += 4;
		return bad;
	}
}
