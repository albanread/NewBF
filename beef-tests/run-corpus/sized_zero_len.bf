// expect: 0
// N23: `int[0]` is an empty fixed-size array (upstream SizedArrays): it can be
// declared, initialized with `.()`, passed and returned, and its `Count`
// and `sizeof` are 0.
class Program {
	static int Count0(int[0] a) { return a.Count; }
	static int[0] Make() { return .(); }
	struct Holder {
		public int[0] mNone;
		public int mV;
	}
	public static int32 Main() {
		int bad = 0;
		int[0] empty = .();
		if (empty.Count != 0 || Count0(empty) != 0) { bad |= 1; }
		if (sizeof(int[0]) != 0) { bad |= 2; }
		int[0] e2 = Make();
		if (Count0(e2) != 0) { bad |= 4; }
		Holder h = .();
		h.mV = 5;
		if (h.mV != 5 || sizeof(Holder) != sizeof(int)) { bad |= 8; }
		return (int32)bad;
	}
}
