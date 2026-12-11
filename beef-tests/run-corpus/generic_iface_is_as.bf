// expect: 1
// GI-T4 (generic-interfaces.md §4 #6, Seam F'): `is` / `as` against a
// generic-interface RHS resolve the mono id; a different arg is a different
// type (no variance).
interface IFaceD<T> {
	T GetVal();
}
class ClassD : IFaceD<int16> {
	public int16 GetVal() { return 123; }
}
class Other {
}
class Program {
	public static int32 Main() {
		ClassD cd = new ClassD();
		Other ot = new Other();
		int32 r = 0;
		if (cd is IFaceD<int16>) r = r + 1;
		if (ot is IFaceD<int16>) r = r + 10;
		if (cd is IFaceD<int32>) r = r + 100;
		IFaceD<int16> v = cd as IFaceD<int16>;
		if (v == null || v.GetVal() != 123) r = r + 1000;
		IFaceD<int16> w = ot as IFaceD<int16>;
		if (w != null) r = r + 10000;
		delete cd;
		delete ot;
		return r;
	}
}
