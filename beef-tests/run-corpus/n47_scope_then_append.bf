// expect: 16
// N47: a value made by `scope .()..Append(x)` has the type it is for.
using System;
class Program {
	static void Take(String s) { gN += s.Length; delete s; }
	static int gN;
	public static int32 Main() {
		StringView v = "xyz";
		String a = scope String()..Append(v);
		Take(new String()..Append(v));
		Take(new .()..Append(v));
		String b = scope .()..Append(v);
		String c = new .()..Append(v)..Append("!");
		gN += a.Length + b.Length + c.Length;
		delete c;
		return (int32)gN;
	}
}
