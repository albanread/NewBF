// expect: 42
// N47: `GetFuncPtr()` of a delegate.
using System;
delegate void Moved(void* w);
class Program {
	static Moved sM ~ delete _;
	static int gN;
	static void OnM(void* w) { gN += (int)w; }
	[CLink] static extern void qsort(void* p, uint n, uint sz, void* cmp);
	delegate int32 Cmp(void* a, void* b);
	static int32 ByVal(void* a, void* b) => *(int32*)a - *(int32*)b;
	static void Give(void* f, int n) { function void(void*) g = (.)f; g((void*)n); }
	public static int32 Main() {
		sM = new => OnM;
		Give(sM.GetFuncPtr(), 5);
		void* f = sM.GetFuncPtr();
		Give(f, 6);
		Cmp c = scope => ByVal;
		int32[4] a = .(4, 1, 3, 2);
		qsort(&a, 4, 4, c.GetFuncPtr());
		if (a[0] != 1 || a[3] != 4) return 1;
		int k = 3;
		Moved m2 = scope [&] (w) => { gN += k; };
		if (!(m2.GetFuncPtr() case .Err)) return 2;
		if (sM.GetTarget() != null) return 3;
		return (int32)(gN + 31);
	}
}
