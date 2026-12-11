// expect: 357
// GI-T3 (generic-interfaces.md §4 #3): a generic-interface-typed PARAMETER;
// the upcast at the call boundary is a no-op and the callee dispatches.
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
	static int32 F(IFaceD<int16> v) { return (int32)v.GetVal(); }
	public static int32 Main() {
		ClassD cd = new ClassD();
		ClassE ce = new ClassE();
		int32 r = F(cd) + F(ce);
		delete cd;
		delete ce;
		return r;
	}
}
