// expect: 0
// The elements written of an array whose count is known only at run time.
using System;
class Program {
	static int N(int n) => n;
	static int Sum(int[] a) { int s = 0; for (let v in a) s += v; return s; }
	public static int32 Main() {
		int[] a = new int[N(3)](1, 2, 3); defer delete a;
		int[] b = scope int[N(5)](1, 2, 3, ?); b[3] = 0; b[4] = 4;
		int* p = new int[N(2)]*(1, 2); defer delete p;
		if (Sum(a) != 6 || Sum(b) != 10 || p[1] != 2) return 1;
		return 0;
	}
}
