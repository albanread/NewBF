// expect: 212
// N18: `delete` of a `T[]` field frees the array's block (its length header
// sits before the elements), both as `~ delete _` and as a bare
// `delete mArr` in a destructor; before, both were a wild free. And `.Case`
// assigned into an enum array element (a field, a fixed array in a struct,
// a local fixed array) is target-typed by the element type.
class Holder {
	public int32[] mItems = new int32[3];
	public ~this() { delete mItems; }
}
class Program {
	enum Col : uint8 { A, B, C }
	struct S { public Col[2] mC; }
	Col[] mArr = new Col[3] ~ delete _;
	public static int32 Main() {
		Holder h = scope .();
		h.mItems[2] = 5;
		if (h.mItems[2] != 5) { return 1; }
		Program p = scope .();
		p.mArr[2] = .C;
		S s = default;
		s.mC[1] = .B;
		Col[3] l = .(.A, .B, .C);
		int i = 1;
		l[i] = .C;
		return (int32)((int)p.mArr[2] * 100 + (int)s.mC[1] * 10 + (int)l[1]);
	}
}
