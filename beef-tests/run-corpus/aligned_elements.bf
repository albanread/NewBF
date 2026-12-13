// expect: 0
// An `[Align(16)]` struct lies at a multiple of 16 wherever it is kept, an array's
// elements too, though their count stands 8 bytes before them. On x86-64 a misplaced
// one stops the program. One in a `[Packed]` struct is read from where it is.
using System;
using System.Collections;

[Align(16)] struct V4
{
	public float x, y, z, w;
	public this(float a) { x = a; y = a + 1; z = a + 2; w = a + 3; }
}
struct Pair { public int32 mId; public V4 mV; }
[Packed, CRepr] struct Tight { public uint8 mTag; public V4 mV; }
class Body { public int32 mId; public V4 mPos = .(7); public V4[] mTrail = new .(V4(1), V4(2)) ~ delete _; }

class Program
{
	static int sBad;
	static V4[] sAll = new V4[2] ~ delete _;
	static void At(void* p) { if ((int)p % 16 != 0) sBad++; }
	static V4 Sum(params V4[] all) { V4 s = .(); for (let v in all) { s.x += v.x; s.w += v.w; } At(&all[0]); return s; }
	static float First<T>(T[] a) where T : struct { At(&a[0]); T b = a[0]; a[a.Count - 1] = b; return (float)sizeof(T); }

	public static int Main()
	{
		V4[] h = new V4[3]; h[2] = .(5); At(&h[0]); At(&h[2]);
		V4[] s = scope V4[3]; s[1] = h[2]; At(&s[1]);
		V4[] lit = scope .(V4(1), V4(2)); At(&lit[0]);
		V4[,] grid = new V4[2, 3]; grid[1, 2] = .(9); At(&grid[0, 0]); At(&grid[1, 2]);
		Pair[] pairs = new Pair[2]; pairs[1].mV = .(4); At(&pairs[0]); At(&pairs[1].mV);
		V4* one = new V4(3); At(one);
		V4* raw = new V4[2]*; raw[1] = .(6); At(raw); At(&raw[1]);
		V4[2] held = .(V4(1), V4(2)); At(&held);
		Body b = new Body(); At(&b.mPos); At(&b.mTrail[0]);
		sAll[1] = .(8); At(&sAll[0]);
		let l = scope List<V4>(); for (int i < 9) l.Add(.(i)); At(&l[0]);
		let d = scope Dictionary<int, V4>(); for (int i < 9) d[i] = .(i);
		First(h); First(pairs);
		for (int n = 1; n < 40; n++) { V4[] t = new V4[n]; t[n - 1] = .(n); At(&t[0]); if (t[n - 1].x != n || t.Count != n) sBad++; delete t; }
		Tight[] tight = scope Tight[3]; tight[1].mV = .(2); V4 got = tight[1].mV; tight[2] = tight[1];

		int bad = sBad;
		if (h[2].x != 0 || s[1].w != 8 || lit[1].x != 2 || grid[1, 2].y != 10 || grid.Count != 6) bad += 100;
		if (pairs[0].mV.x != 0 || one.w != 6 || raw[1].x != 6 || held[1].y != 3) bad += 200;
		if (b.mPos.x != 7 || b.mTrail[1].x != 2 || sAll[1].x != 8 || l[8].w != 11 || d[5].x != 5) bad += 400;
		if (got.w != 5 || tight[2].mV.x != 2 || Sum(V4(1), V4(2)).x != 3) bad += 800;
		delete h; delete grid; delete pairs; delete one; delete raw; delete b;
		if (bad != 0) Console.WriteLine("{} misplaced or wrong", bad);
		return bad;
	}
}
