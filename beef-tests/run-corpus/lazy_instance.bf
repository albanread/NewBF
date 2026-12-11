// expect: 42
// N6: an instance (non-static) [Coroutine] generator of a class. The
// enumerator captures `this` (mThis); bare instance fields, `this.field`,
// an instance method call and a static all resolve through it. Fields are
// read at resume time, so a change made between two pulls is observed.
class Counter {
	public int32 mStep;
	public int32 mLimit;
	static int32 sBias = 1;

	int32 Scale(int32 v) { return v * this.mStep; }

	[Coroutine]
	public List<int32> Steps() {
		int32 i = 0;
		while (i < mLimit) {
			i = i + 1;
			if (i % 2 == 1)
				yield return Scale(i) + sBias;
		}
	}
}

class Program {
	public static int32 Main() {
		Counter c = new Counter();
		c.mStep = 2;
		c.mLimit = 6;
		int32 sum = 0;
		int32 n = 0;
		for (var v in c.Steps()) {
			sum += v;
			n += 1;
			if (n == 1) c.mStep = 4;   // later pulls see the new step
		}
		// i=1: 2+1=3 ; i=3: 12+1=13 ; i=5: 20+1=21  → 37 (+5 → 42)
		delete c;
		if (n != 3) { return -1; }
		return sum + 5;
	}
}
