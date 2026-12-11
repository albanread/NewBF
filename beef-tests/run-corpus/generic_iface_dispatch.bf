// expect: 123
// GI-T3 headline (generic-interfaces.md §4 #1): a class implementing a
// generic interface at a concrete arg (`IFaceD<int16>` -> mono `IFaceD$i16`)
// dispatches dynamically through an interface-typed value.
interface IFaceD<T> {
	T GetVal();
}
class ClassD : IFaceD<int16> {
	public int16 GetVal() { return 123; }
}
class Program {
	public static int32 Main() {
		ClassD cd = new ClassD();
		IFaceD<int16> ifd = cd;
		int32 r = (int32)ifd.GetVal();
		delete cd;
		return r;
	}
}
