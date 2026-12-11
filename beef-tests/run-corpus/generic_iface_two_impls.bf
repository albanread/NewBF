// expect: 357
// GI-T3 (generic-interfaces.md §4 #2): two implementers share ONE mono id
// `IFaceD$i16` and agree on its slot base.
interface IFaceD<T> {
	T GetVal();
}
class ClassD : IFaceD<int16> {
	public int16 GetVal() { return 123; }
}
class ClassE : IFaceD<int16> {
	public int16 GetVal() { return 234; }
}
class Program {
	public static int32 Main() {
		ClassD cd = new ClassD();
		ClassE ce = new ClassE();
		IFaceD<int16> a = cd;
		IFaceD<int16> b = ce;
		int32 r = (int32)a.GetVal() + (int32)b.GetVal();
		delete cd;
		delete ce;
		return r;
	}
}
