// expect: 0
// N20: `struct E : D` inherits D's fields (first, as upstream lays them out)
// and methods; an `E` converts to a `D`. A `D*` reads properties through the
// pointer; `D* p = scope .()` takes D from the declared type; `D*[2]`
// elements are `D*`s (upstream's Properties.bf).
class Program {
	struct D {
		public int mA = 5;
		public int Val => 123;
		public int Get() { return mA + 1; }
	}
	struct E : D { public int mB; }
	struct F : E { public int8 mC; }
	public static int32 Main() {
		int bad = 0;
		E e = default;
		e.mA = 3;
		e.mB = 4;
		if (e.Val != 123) { bad |= 1; }
		if (e.Get() != 4) { bad |= 2; }
		if (e.mA + e.mB != 7) { bad |= 4; }
		if (sizeof(E) != 16) { bad |= 8; }
		E* p = &e;
		if (p.Val != 123 || p.mB != 4) { bad |= 16; }
		D d = e;
		if (d.mA != 3) { bad |= 32; }
		F f = default;
		f.mA = 1; f.mB = 2; f.mC = 3;
		if (f.Get() + f.mB + f.mC != 7) { bad |= 64; }
		D* s = scope .();
		if (s.mA != 5 || s.Val != 123) { bad |= 128; }
		D*[2] arr = .(s, s);
		if (arr[0].Val + arr[1].Val != 246) { bad |= 256; }
		return (int32)bad;
	}
}
