// expect: 0
// N44: what stands before a `.` is evaluated once, whatever is asked of it: a
// method of a number, a float, a character or an enum ran it three times.
using System;
using System.Collections;

enum Colour { Red, Green; public int Next => Underlying + 1; public int Plain() => 7; }
class Holder {
	public delegate int(int) mD ~ delete _;
	public Holder mOther;
	public int[] mNumbers = new .(1, 2) ~ delete _;
}

class Program {
	static int sN;
	static Holder sHolder = new .() { mD = new (a) => a + 2 } ~ delete _;
	static int sFailed;

	static int Int() { sN++; return 3; }
	static float Float() { sN++; return 2; }
	static char8 Char() { sN++; return 'a'; }
	static Colour Enum() { sN++; return .Green; }
	static int[3] Sized() { sN++; return .(1, 2, 3); }
	static int[] Array() { sN++; return sHolder.mNumbers; }
	static int[] None() { sN++; return null; }
	static Holder Object() { sN++; return sHolder; }
	static delegate int(int) Delegate() { sN++; return sHolder.mD; }
	static function int(int) Function() { sN++; return (a) => a + 1; }

	static void Once(int line, bool right) {
		if (sN != 1 || !right) { sFailed++; Console.WriteLine("{}: {} times, {}", line, sN, right); }
		sN = 0;
	}

	static mixin Text(var v) { v.ToString(.. scope:mixin .()) }

	static int Main() {
		Once(1, Int().ToString(.. scope .()) == "3");
		Once(2, Int().GetHashCode() == 3);
		Once(3, Float().ToString(.. scope .()) == "2");
		Once(4, !Float().IsNaN);
		Once(5, Char().ToUpper == 'A');
		Once(6, !Char().IsDigit);
		Once(7, Char().ToString(.. scope .()) == "a");
		Once(8, Enum().Next == 2);
		Once(9, Enum().Plain() == 7);
		Once(10, Enum().ToString(.. scope .()) == "Green");
		Once(11, Sized().Count == 3);
		Once(12, (Array()?.Count ?? 0) == 2);
		Once(13, (None()?.Count ?? 9) == 9);
		Once(14, Delegate()(1) == 3);
		Once(15, Delegate().Invoke(1) == 3);
		Once(16, (Delegate()?.Invoke(1) ?? 0) == 3);
		Once(17, (Function()?.Invoke(1) ?? 0) == 2);
		Once(18, Object().mD(1) == 3);
		Once(19, (Object()?.mD?.Invoke(1) ?? 0) == 3);
		Once(20, (Object()?.mOther?.mD?.Invoke(1) ?? 5) == 5);
		Once(21, (Object()?.mNumbers?.Count ?? 0) == 2);
		Once(22, Text!(Int()) == "3");
		Once(23, (Int() + 1).ToString(.. scope .()) == "4");
		let s = scope $"{Int().ToString(.. scope .())}{1}";
		Once(24, s == "31");
		int x = 5;
		if ((x++).GetHashCode() != 5 || x != 6) return 100;
		int[] a = scope .(4, 5, 6);
		int i = 0;
		if (a[i++].ToString(.. scope .()) != "4" || i != 1) return 101;
		if (a[++i].GetHashCode() != 6 || i != 2) return 102;
		return sFailed;
	}
}
