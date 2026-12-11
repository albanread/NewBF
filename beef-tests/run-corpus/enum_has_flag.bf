// expect: 0
// N14: `e.HasFlag(f)` on an int-backed enum is `(e & f) == f`, with `f`
// (also `.B | .C`) resolved against `e`'s enum; `e.Underlying` is its value.
class Program {
	enum EnumN { A = 0, B = 1, C = 2, D = 4 }
	enum Other { B, C, D }
	public static int32 Main() {
		int32 bad = 0;
		EnumN value = .B;
		if (value.HasFlag(.A) != true) { bad += 1; }
		if (value.HasFlag(.B) != true) { bad += 2; }
		if (value.HasFlag(.B | .C) != false) { bad += 4; }
		if (value.HasFlag(.D)) { bad += 8; }
		if (value.Underlying != 1) { bad += 16; }
		value = .B | .C;
		if (!value.HasFlag(.B | .C)) { bad += 32; }
		return bad;
	}
}
