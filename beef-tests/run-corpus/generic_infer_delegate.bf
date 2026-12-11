// expect: 0
// N22: inference from lambda and delegate arguments: a lambda for a bare
// `F` with `where F : delegate void()` (upstream FuncRefs, LambdaCaptureMarking),
// and `delegate void(T v)` given a delegate local (Generics.bf:129).
class Program {
	static int sHits;
	static int sLen;
	static void Wrap<F>(F action) where F : delegate void() { action(); action(); }
	static void CallGen<T>(delegate void(T v) dlg) { }
	static int Apply<T>(delegate int(T v) dlg, T val) { return dlg(val); }
	static void Inc(int v) { sHits += v; }
	static void StrM(String s) { sLen += s.Length; }
	class Holder {
		public int mN = 3;
		public void DoIt<TDlg>(TDlg dlg) where TDlg : delegate void() { dlg(); }
		public void Run() {
			DoIt(() => { mN += 10; });
		}
	}
	public static int32 Main() {
		int bad = 0;
		int local = 1;
		Wrap(() => { sHits++; });
		if (sHits != 2) { bad |= 1; }
		Wrap(scope [&] () => { local += 5; });
		if (local != 11) { bad |= 2; }
		delegate void(String v) dlg = scope => StrM;
		CallGen(dlg);
		dlg("abc");
		if (sLen != 3) { bad |= 4; }
		delegate int(int v) sq = scope (x) => x * x;
		if (Apply(sq, 7) != 49) { bad |= 8; }
		Holder h = scope .();
		h.Run();
		if (h.mN != 13) { bad |= 16; }
		return (int32)bad;
	}
}
