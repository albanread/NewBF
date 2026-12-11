// expect: 71
// N7: GetHashCode / Equals on the primitives (corlib Int32 … Boolean),
// String (content) and a class without its own (Object: the reference).
class K { public int32 v; }
class Program {
	public static int32 Main() {
		int32 x = 5;
		int64 y = 7;
		float f = 2.0f;
		int32 r = (int32)x.GetHashCode() + (int32)y.GetHashCode();     // 12
		if (x.Equals(5)) { r += 10; }                                  // 22
		if (f.GetHashCode() == (2.0f).GetHashCode()) { r += 10; }      // 32
		String a = scope String("ab");
		String b = scope String("ab");
		if (a.GetHashCode() == b.GetHashCode() && a.Equals(b)) { r += 10; } // 42
		K k1 = scope K();
		K k2 = scope K();
		if (k1.Equals(k1) && !k1.Equals(k2)) { r += 10; }             // 52
		if (k1.GetHashCode() != k2.GetHashCode()) { r += 10; }         // 62
		bool t = true;
		r += (int32)t.GetHashCode() + (int32)(3).GetHashCode() + 5;    // 1 + 3 + 5 → 71
		return r;
	}
}
