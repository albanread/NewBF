// expect: 16
// N47: `new:alloc` of a static allocator.
using System; using System.Collections;
class C { public int a; public ~this() { Program.sGone += a; } }
class Counted { public int mN; public void* Alloc(int size, int align) { mN++; return Internal.Malloc(size); } public void Free(void* p) { mN += 10; Internal.Free(p); } }
class Program {
	public static int sGone;
	static Counted sAlloc = new .() ~ delete _;
	static C sC;
	public static int32 Main() {
		sC = new:sAlloc C(); sC.a = 5; delete:sAlloc sC; // 11, 5
		return (int32)(sAlloc.mN + sGone);
	}
}
