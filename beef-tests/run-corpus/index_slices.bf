// expect: 0
// N32: indices and slices. `^n` is `Index.FromEnd(n)`; a range with an
// `^n` operand or an open end (`1...`, `...^2`, `...`, `..<^2`) is an
// `IndexRange`; a List, an array or a Span indexed by one gives a
// `Span<T>` (with `Reversed`); a two-integer range indexes too.
using System;
using System.Collections;
class Program {
	public static int32 Main() {
		int32 bad = 0;
		List<int> iList = scope .() { 10, 20, 30, 40, 50, 60, 70, 80, 90, 100 };
		int total = 0;
		int itr = 0;
		for (int i in iList[...]) { total += i; itr++; }
		if (total != 550 || itr != 10) bad |= 1;
		total = 0;
		itr = 0;
		for (int i in iList[...].Reversed) { if (itr == 0 && i != 100) bad |= 2; total += i; itr++; }
		if (total != 550) bad |= 2;
		total = 0;
		for (int i in iList[1...]) total += i;
		if (total != 540) bad |= 4;
		total = 0;
		for (int i in iList[...^2]) total += i;
		if (total != 450) bad |= 8;
		total = 0;
		for (int i in iList[..<^2]) total += i;
		if (total != 360) bad |= 16;
		total = 0;
		itr = 0;
		for (int i in iList[...^2][1...^2].Reversed)
		{
			if (itr == 1 && i != 70) bad |= 32;
			total += i;
			++itr;
		}
		if (total != 80+70+60+50+40+30+20) bad |= 32;
		String str = scope String();
		(2...^3).ToString(str);
		if (str != "2...^3") bad |= 64;
		str.Clear();
		(..<^1).ToString(str);
		if (str != "0..<^1") bad |= 64;
		int[] iEmptyArr = scope .();
		var emptySpan = iEmptyArr[...];
		for (var i in emptySpan.Reversed) bad |= 128;
		float[] fArr = scope .(1, 2, 3, 4);
		float ft = 0;
		for (float f in fArr[1..<^1]) ft += f;
		if (ft != 5) bad |= 256;
		total = 0;
		for (int i in iList[2..<4]) total += i;
		if (total != 70) bad |= 512;
		Index ix = ^3;
		if (ix.Get(10) != 7) bad |= 1024;
		IndexRange r = 1...^1;
		if (r.GetLength(10) != 9 || !r.IsClosed) bad |= 2048;
		Span<int> sp = iList[2...4];
		if (sp.Length != 3 || sp[0] != 30) bad |= 4096;
		total = 0;
		for (int i in ..<4) total += i;
		if (total != 6) bad |= 8192;
		return bad;
	}
}
