// expect: 0
// N19: `using static X;` brings X's static fields and methods into scope by
// their bare names (upstream's UsingStatic.bf). Locals, members and enclosing
// types still come first.
using static Tools.Counter;

namespace Tools
{
	class Counter
	{
		public static int sCount = 40;
		public static int Bump(int by) { sCount += by; return sCount; }
		public static int Twice(int x) => x * 2;
	}
}

class Program
{
	static int sCount = 1;

	public static int32 Main()
	{
		int bad = 0;
		if (Bump(2) != 42) { bad |= 1; }
		if (Bump(0) != 42) { bad |= 2; }
		if (Twice(21) != 42) { bad |= 4; }
		// The enclosing type's own static wins over the imported one.
		if (sCount != 1) { bad |= 8; }
		return (int32)bad;
	}
}
