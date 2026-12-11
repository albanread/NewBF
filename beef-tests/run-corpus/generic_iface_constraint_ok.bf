// expect: 11
// GI-T5 positive (generic-interfaces.md §4 #7): a generic-interface
// constraint `where T : IFaceD<int16>` is now classified and ENFORCED; a
// conforming arg is accepted (no false positive) and the call resolves by
// erasure (T = ClassD).
interface IFaceD<T> {
	T GetVal();
}
class ClassD : IFaceD<int16> {
	public int16 GetVal() { return 11; }
}
class Program {
	public static int32 Use<T>(T v) where T : IFaceD<int16> { return (int32)v.GetVal(); }
	public static int32 Main() {
		ClassD cd = new ClassD();
		int32 r = Use<ClassD>(cd);
		delete cd;
		return r;
	}
}
