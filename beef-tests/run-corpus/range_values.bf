// expect: 0
// N31: ranges as values. `a..<b` and `a...b` outside a `for` are corlib
// `Range` / `ClosedRange` values: `.Contains` (an index or another range),
// fields, parameters, locals, `Length`/`Start`/`End`, `ToString`, and a
// `for` over a range value or its `Reversed`.
using System;
class Holder { public Range mR = 2..<5; public ClosedRange mC; }
class Program {
	static int Sum(ClosedRange r) { int t = 0; for (int i in r) t += i; return t; }
	static int Len(Range r) => r.Length;
	public static int32 Main() {
		int32 bad = 0;
		if ((1...3).Contains(0) || !(1...3).Contains(3) || (1...3).Contains(4)) bad |= 1;
		if ((1..<3).Contains(0) || !(1..<3).Contains(2) || (1..<3).Contains(3)) bad |= 2;
		if (!(1...3).Contains(1...3) || (1...3).Contains(1...4) || !(1...3).Contains(2..<4) || (1...3).Contains(2..<5)) bad |= 4;
		if ((1..<3).Contains(1...3) || !(1..<3).Contains(1..<3)) bad |= 8;
		if (Sum(1...4) != 10) bad |= 16;
		if (Len(3..<10) != 7) bad |= 32;
		Holder h = scope .();
		h.mC = 4...6;
		if (h.mR.Start != 2 || h.mR.End != 5 || h.mC.Length != 2) bad |= 64;
		int total = 0;
		Range rr = 1..<4;
		for (int i in rr) total += i;
		for (int i in rr.Reversed) total += i * 10;
		if (total != 6 + 60) bad |= 128;
		var str = scope String();
		(2...7).ToString(str);
		if (str != "2...7") bad |= 256;
		int32 a = 2; int32 b = 9;
		var r2 = a..<b;
		if (r2.Length != 7) bad |= 512;
		return bad;
	}
}
