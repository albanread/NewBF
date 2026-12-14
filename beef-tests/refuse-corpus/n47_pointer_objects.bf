// N47: a pointer is no object, whatever is written before it.
using System;

class Thing { public int mA; }

class Program {
	public static int32 Main() {
		int32 n = 1;
		void* p = &n;
		Thing t = (Thing)p; // refuse: cannot cast `void*` to `Thing`
		int[] a = (int[])p; // refuse: cannot cast `void*` to `int[]`
		return (int32)(t.mA + a.Count);
	}
}
