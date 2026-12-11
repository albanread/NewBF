// expect: 42
// N10: `&local` is the local's address (it lowered to `undef`), and a field
// written through a struct pointer (`p.mA = 5`, `q.mA += 30`) is a storable
// place, as is `*ip = v` (upstream's Opaques.bf and MethodCalls.bf stopped here).
struct SA { public int32 mA; public int32 mB; }
class Program {
	static void Bump(SA* p, int32 n) { p.mB += n; }
	public static int32 Main() {
		SA s = .();
		SA* p = &s;
		p.mA = 5;
		Bump(p, 7);
		var q = &s;
		q.mA += 30;
		int32 k = 1;
		int32* ip = &k;
		*ip = 40;
		*ip += 2;
		if (k != 42) { return 1; }
		return s.mA + s.mB;
	}
}
