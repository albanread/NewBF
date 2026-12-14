// N45: `?:`, `??` and `??=` give each side as what is wanted: a box of its
// own type, a struct made by an operator, the characters of a text.
// expect: 42
using System;

enum Mode { case A = 3; case B = 4; case C = 5; }
function int Give();
interface IFace { int Get(); }
class Obj : IFace { public int mV = 9; public int Get() => mV; }
struct Conv { public int mV; public static operator Conv(int v) { Conv c; c.mV = v + 100; return c; } }

class Holder { public Object mO; public this(Object o) { mO = o; } }

class Program
{
	static bool gYes = true;
	static char8 gC = 'q';
	static Mode gMode = .B;
	static int M0() => 41;
	static int Sum(params char8*[] all)
	{
		int n = 0;
		for (let s in all)
			n += StringView(s).Length;
		return n;
	}

	static bool Is(Object o, StringView type, StringView text)
	{
		let t = scope String();
		o.GetType().GetFullName(t);
		let s = scope String();
		o.ToString(s);
		return t == type && s == text;
	}

	static int Main()
	{
		Object a = gYes ? gMode : default;
		if (!Is(a, "Mode", "B")) return 1;
		a = gYes ? 'x' : 5;
		if (!Is(a, "char8", "x")) return 2;
		a = gYes ? 2.5f : null;
		if (!Is(a, "float", "2.5")) return 3;
		Object none = null;
		a = none ?? gC;
		if (!Is(a, "char8", "q")) return 4;
		a = (Object)gMode;
		if (!Is(a, "Mode", "B")) return 5;
		let h = scope Holder(gC);
		if (!Is(h.mO, "char8", "q")) return 6;
		(Object, int) t = (gMode, 1);
		if (!Is(t.0, "Mode", "B")) return 7;

		Conv c = gYes ? 5 : default;
		if (c.mV != 105) return 8;
		let obj = scope Obj();
		IFace f = gYes ? obj : null;
		if (f.Get() != 9) return 9;
		f = null;
		f = f ?? obj;
		if (f.Get() != 9) return 10;

		String st = scope .("st");
		char8* p = !gYes ? null : st;
		if (StringView(p) != "st") return 11;
		p = gYes ? "lit" : default;
		if (StringView(p) != "lit") return 12;
		p = null;
		p ??= st;
		if (StringView(p) != "st") return 13;
		if (Sum(st, "abc", $"{1}{2}") != 7) return 14;

		int? maybe = null;
		int? same = maybe ?? null;
		if (same != null) return 15;
		maybe ??= 6;
		if (maybe != 6) return 16;

		function int() fn = gYes ? => M0 : null;
		if (fn() != 41) return 17;
		Span<int> span = gYes ? scope int[](1, 2, 3) : default;
		if (span.Length != 3) return 18;
		int[3] three = (1, 2, 3);
		if (three[2] != 3) return 19;

		// A lambda that gives a lambda.
		function Give() ff = () => () => 7;
		if (ff()() != 7) return 20;
		delegate Give() dg = scope () => { return () => 9; };
		if (dg()() != 9) return 21;
		Result<int?> res = maybe;
		maybe = null;
		Result<int?> res2 = maybe;
		if (res.Value != 6 || res2 case .Err || res2.Value != null) return 22;
		return 42;
	}
}
