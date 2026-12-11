// expect: 0
// N18: `=> M` of a value-struct instance method, unbound: a `function`
// whose first parameter is the struct (`S this`) takes the receiver by value;
// an enum's (`E this`) likewise. A `function` field called with `.(…)`
// arguments target-types them by its signature.
enum Shade : int32 {
	case Light, Mid, Dark;
	public int Code(int add) => (int)this * 10 + add;
}
struct Pair {
	public int mA, mB;
	public this(int a, int b) { mA = a; mB = b; }
	public int Sum(int add) => mA + mB + add;
	public Pair Swapped() => .(mB, mA);
}
struct SB {
	function SB Func(SB this, float f);
	int mA = 123;
	int mB = 234;
	public SB GetA3(float f) {
		SB sb = .();
		sb.mA = mA + 1000;
		sb.mB = mB + 2000 + (int)f;
		return sb;
	}
	public static int Test() {
		int bad = 0;
		SB sb = .();
		Func func0 = => GetA3;
		SB r = func0(sb, 100.0f);
		if (r.mA != 1123 || r.mB != 2334) { bad += 1; }
		function SB (SB this, float f) func1 = => GetA3;
		if (func0 != func1) { bad += 2; }
		r = func1(sb, 1.0f);
		if (r.mB != 2235) { bad += 4; }
		return bad;
	}
}
class Program {
	static Pair SwapPair(Pair p) => .(p.mB, p.mA);
	static function Pair(Pair p) sSwap = => SwapPair;
	function Pair(Pair p) mSwap = => SwapPair;
	public static int32 Main() {
		int bad = SB.Test();
		Pair p = .(3, 4);
		function int(Pair this, int add) f = => Pair.Sum;
		if (f(p, 10) != 17) { bad += 8; }
		function Pair(Pair this) g = => Pair.Swapped;
		Pair q = g(p);
		if (q.mA != 4 || q.mB != 3) { bad += 16; }
		Shade shade = .Dark;
		function int(Shade this, int add) fs = => Shade.Code;
		if (fs(shade, 3) != 23) { bad += 32; }
		Pair s1 = sSwap(.(9, 10));
		if (s1.mA != 10) { bad += 64; }
		Program pr = scope .();
		Pair s2 = pr.mSwap(.(1, 2));
		if (s2.mA != 2 || s2.mB != 1) { bad += 128; }
		return (int32)bad;
	}
}
