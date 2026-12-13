// guard: the error of a `Result` that nobody takes stops the program, as
// upstream's debug build does. Each test's program is this file with one value
// for `Test`; 0 to 2 go on. N41.
using System;

class Program {
	static Result<int, String> Half(int n) {
		if (n % 2 == 1) { return .Err("odd"); }
		return n / 2;
	}
	static int Test(int which) {
		switch (which) {
		case 0: int.Parse("12"); Half(4); return 0;
		case 1: int.Parse("twelve").IgnoreError(); return 0;
		case 2: let r = Half(3); return r case .Err ? 0 : 1;
		case 3: int.Parse("twelve"); return 0;
		case 4: Half(3); return 0;
		default: return 0;
		}
	}

	public static int32 Main() {
		return (int32)Test(0);
	}
}
