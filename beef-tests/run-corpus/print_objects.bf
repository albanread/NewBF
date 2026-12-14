// expect: 0
// N39: what prints of `null`, arrays, types, lists, and of a struct that an
// operator or a call gives.
using System;
using System.Collections;
struct Vec {
	public int x;
	public this(int x) { this.x = x; }
	public static Vec operator+(Vec a, Vec b) => .(a.x + b.x);
	public static Vec operator-(Vec a) => .(-a.x);
	public override void ToString(String s) { s.AppendF("<{}>", x); }
}
class Plain { }
class Named { public override void ToString(String s) { s.Append("named"); } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, StringView got, StringView want) { if (got == want) return; sBad++; Console.WriteLine("BAD {}: {}", n, got); }
	static Vec Make() => .(7);
	static int32 Main() {
		Vec v = .(1);
		String s = scope String();
		s.Append(v + v); s.Append(-v); s.Append(Make()); T("structs", s, "<2><-1><7>");
		s.Clear(); v.ToString(s); T("called", s, "<1>");
		T("in text", $"{v + v} {Make()}", "<2> <7>");
		s.Clear(); s.AppendF("{} {}", (Object)null, -v); T("null", s, "null <-1>");
		Object o = null; T("null object", $"{o}", "null");
		int[] a = scope .(1, 2, 3);
		T("array", $"{a}", "int[]");
		a = null;
		T("null array", $"{a}", "null");
		int[3] f = .(1, 2, 3); T("sized", $"{f}", "int[3]");
		List<String> l = scope .() { "a" }; T("list", $"{l}", "System.Collections.List<System.String>");
		T("type", $"{typeof(int)} {typeof(Plain)} {typeof(Dictionary<int, List<Vec>>)}", "int Plain System.Collections.Dictionary<int, System.Collections.List<Vec>>");
		Plain p = scope Plain(); T("class", $"{p} {p.GetType()} {scope Named()}", "Plain Plain named");
		o = v; T("box", $"{o}", "<1>");
		Console.WriteLine(v + v); Console.WriteLine(a); Console.WriteLine(l); Console.WriteLine(typeof(Vec));
		Console.WriteLine(p.GetType()); Console.WriteLine((Object)null); Console.Write(Make()); Console.WriteLine();
		return sBad;
	}
}
