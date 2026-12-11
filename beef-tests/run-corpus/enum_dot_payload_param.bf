// expect: 0
// N13: a bare `.A` resolves against a payload's declared enum, as a case
// argument and through a `let` binding, and against a method's enum parameter.
enum EnumN { A, B, C, D = 4 }
enum EnumX { A, B }
enum EnumO { case None; case EnumN(EnumN n); case Two(EnumX x, EnumN n); }
class Program {
	static int F(EnumN e) { return (int)e; }
	static int G(int k, EnumX x) { return k + (int)x; }
	public static int32 Main() {
		int32 bad = 0;
		EnumO eo = .EnumN(.C);
		if (!(eo case .EnumN(let n)) || n != .C) { bad += 1; }
		eo = .Two(.B, .D);
		if (eo case .Two(let x, let n2)) { if (x != .B || n2 != .D) { bad += 2; } } else { bad += 4; }
		if (F(.D) != 4 || G(10, .B) != 11) { bad += 8; }
		return bad;
	}
}
