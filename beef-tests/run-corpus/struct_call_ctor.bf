// expect: 0
// N8: a value struct called by its type name constructs it, as upstream:
// `Pt(1, 2)` is `Pt p = .(1, 2)` — as an expression, an argument, a return
// value and an initializer, with and without an explicit constructor.
struct Pt {
	public int32 x;
	public int32 y;
	public this(int32 x, int32 y) { this.x = x; this.y = y; }
	public int32 Sum() { return x + y; }
}
struct Size {
	public int32 w = 0;
	public int32 h = 0;
}
class Program {
	static int32 Dot(Pt a, Pt b) { return a.x * b.x + a.y * b.y; }
	static Pt Mid(Pt a, Pt b) { return Pt((a.x + b.x) / 2, (a.y + b.y) / 2); }
	public static int32 Main() {
		int32 bad = 0;
		Pt p = Pt(1, 2);
		if (p.x != 1 || p.y != 2) { bad += 1; }
		if (Dot(Pt(2, 3), Pt(4, 5)) != 23) { bad += 2; }
		let m = Mid(Pt(0, 0), Pt(10, 20));
		if (m.x != 5 || m.y != 10) { bad += 4; }
		if (Pt(3, 4).Sum() != 7) { bad += 8; }
		var s = Size();
		if (s.w != 0 || s.h != 0) { bad += 16; }
		return bad;
	}
}
