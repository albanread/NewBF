// guard: a leaked closure. A `new` capturing lambda that is never deleted
// leaves its env live; the `leakcheck` runner exits 42 and names the
// lambda's site (`Program.Main @ closure_leak.bf:9`).
using System;
class Program {
	public static int32 Main() {
		int k = 3;
		Func<int> f =
			new () => k + 1;
		return (int32)f();
	}
}
