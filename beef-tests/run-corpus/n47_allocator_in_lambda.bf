// expect: 7
// N47: `new:alloc` in a local function and in a lambda.
using System; using System.Collections;
class C { public int a; public ~this() { } }
class Program {
	public static int32 Main() {
		BumpAllocator tempAlloc = scope .();
		C Make(int n) { var c = new:tempAlloc C(); c.a = n; return c; }
		function int(int) zz = null; delegate int(int) f = scope (n) => { var c = new:tempAlloc C(); c.a = n; return c.a; };
		return (int32)(Make(3).a + f(4));
	}
}
