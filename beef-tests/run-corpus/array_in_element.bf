// expect: 0
// N40: an array or a pointer reached through an element, a property, a tuple or a call.
using System;
using System.Collections;
class Holder { public int[] mA; public Holder mNext; public int[] Arr => mA; }
struct SH { public int[] mA; }
class Program
{
	static Holder Get(Holder h) => h;
	static int[] GetA(Holder h) => h.mA;
	static int Main()
	{
		int[] x = scope int[](7, 8, 9);
		List<int[]> l = scope .() { x };
		if (l[0][1] != 8) return 1;
		l[0][1] = 5;
		if (x[1] != 5 || l[0].Count != 3) return 2;
		l[0][2]++; l[0][2] += 2;
		if (x[2] != 12) return 3;
		let h = scope Holder() { mA = x };
		let lh = scope List<Holder>() { h };
		lh[0].mA[1] = 6;
		if (lh[0].mA[1] != 6) return 4;
		let d = scope Dictionary<String, int[]>();
		d["k"] = x;
		if (d["k"][0] != 7) return 5;
		d["k"][0] = 70;
		if (x[0] != 70) return 6;
		Get(h).mA[0] = 4;
		if (Get(h).mA[0] != 4 || GetA(h)[0] != 4) return 7;
		GetA(h)[0] = 3;
		if (x[0] != 3 || h.Arr[0] != 3) return 8;
		h.Arr[0] += 1;
		if (x[0] != 4) return 9;
		List<SH> ls = scope .();
		SH sh; sh.mA = x; ls.Add(sh);
		ls[0].mA[1] = 55;
		if (ls[0].mA[1] != 55) return 10;
		List<int[]>[] al = scope List<int[]>[](l);
		if (al[0][0][1] != 55) return 11;
		List<List<int[]>> ll = scope .() { l };
		ll[0][0][1] = 1;
		if (ll[0][0][1] != 1) return 12;
		(int[], int) tp = (x, 2);
		if (tp.0[1] != 1) return 13;
		List<int[,]> lm = scope .();
		int[,] m = scope int[2, 2]; m[1, 0] = 4; lm.Add(m);
		if (lm[0][1, 0] != 4) return 14;
		List<String[]> lss = scope .() { scope String[]("a", "bc") };
		if (lss[0][1].Length != 2 || lss[0][1][1] != 'c') return 15;
		for (let a in l) if (a[1] != 1) return 16;
		for (let v in l[0]) if (v == 99) return 17;
		List<int*> lp = scope .() { &x[0] };
		if (lp[0][1] != 1 || *lp[0] != 4) return 18;
		List<int[3]> l3 = scope .();
		l3.Add(.(1, 2, 3));
		if (l3[0][2] != 3) return 19;
		l3[0][2] = 9;
		if (l3[0][2] != 9) return 20;
		var f = l.Front;
		if (f[1] != 1 || l.Back[1] != 1) return 21;
		return 0;
	}
}
