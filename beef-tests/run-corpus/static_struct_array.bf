// expect: 0
// N9: a static array of value structs can be indexed and stored through
// (`sArr[1].y = 42`), bare or as `Type.sArr`, from its own type or another.
using System;
struct P { public int32 x; public int32 y; }
class Store {
	public static P[] sPts = new P[2];
	public static void Put() { sPts[0].x = 11; }
}
class Program {
	static P[] sArr = new P[3];
	static int32 Sum() { int32 s = 0; for (int i = 0; i < sArr.Count; i++) s += sArr[i].x + sArr[i].y; return s; }
	public static int32 Main() {
		int32 bad = 0;
		sArr[1].y = 42;
		sArr[2].x = 5;
		Program.sArr[0].x += 3;
		if (sArr[1].y != 42) bad += 1;
		if (Sum() != 50) bad += 2;
		Store.Put();
		Store.sPts[1].y = 9;
		if (Store.sPts[0].x + Store.sPts[1].y != 20) bad += 4;
		delete sArr; delete Store.sPts;
		return bad;
	}
}
