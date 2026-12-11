// expect: 0
// N11: extension methods. `static R M(this T self, …)` is callable as
// `recv.M(…)`; `this ref T` gets the receiver's address and can modify a
// value struct, also through a `T*` receiver (upstream's Opaques.bf).
using System;
struct Pt { public int32 mX; public int32 mY; }
struct Opaque;
static class PtExt {
	public static int32 Sum(this Pt p) => p.mX + p.mY;
	public static void Shift(this ref Pt p, int32 dx, int32 dy = 10) { p.mX += dx; p.mY += dy; }
	public static int32 Twice(this int32 v) => v * 2;
	public static void Poke(this ref Opaque o, int32 v) {
		Opaque* op = &o;
		Pt* pp = (Pt*)(void*)op;
		pp.mX = v;
	}
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		Pt p = .() { mX = 1, mY = 2 };
		if (p.Sum() != 3) bad += 1;
		p.Shift(5);
		if (p.mX != 6 || p.mY != 12) bad += 2;
		Pt* pp = &p;
		pp.Shift(1, 1);
		if (p.mX != 7 || p.mY != 13) bad += 4;
		int32 n = 21;
		if (n.Twice() != 42) bad += 8;
		Opaque* o = (Opaque*)(void*)&p;
		o.Poke(99);
		if (p.mX != 99) bad += 16;
		return bad;
	}
}
