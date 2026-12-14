// expect: 42
// N45: `Compiler.Mixin` in a lambda and with a constant of the method in its
// text, a method with a constant and `params`, arrays that leave the rest, a
// `default(int)` that an operator takes, and a tuple as a `Result`.
using System;

struct Conv
{
	public int mV;
	public static operator Conv(int v) { Conv c = ?; c.mV = v + 1; return c; }
}

class Fields
{
	public Conv mA = default(int);
	public Conv mB = default;
	public int? mC = default(int);
	public int? mD = default(int?);
}

class Program
{
	static void Put<T>(T c, int a, String s) where T : const int
	{
		delegate void() d = scope () => { Compiler.Mixin(scope $"s.AppendF(\"{{}}-{{}}\", {c}, a);"); };
		d();
	}

	static Result<(float, int, String)> Three(int a) { return (a, 2, "x"); }

	static int Add<T>(T c, int a) where T : const int
	{
		int b = a;
		Compiler.Mixin(scope $"b += {c};");
		return b;
	}

	static void Show<T>(T c, String s) where T : const int
	{
		s.Append(scope $"{c} {{c}} {{{c}}}");
	}

	static int Sum<T>(T text, params Span<int> rest) where T : const String
	{
		int n = text.Length;
		for (int v in rest) n += v;
		return n;
	}

	static int sA = 4;
	static int sB = 5;
	static int*[3][2] sPtrs = .((&sA, &sB), (&sB, ), );
	const String[3][2] cNames = .(("A", "B"), ("C", "D"), );

	static int Main()
	{
		let s = scope String();
		Put(12, 4, s);
		if (s != "12-4") return 1;
		if (Add(12, 4) != 16 || Add(3, 4) != 7) return 2;
		s.Clear();
		Show(12, s);
		if (s != "12 {c} {12}") return 3;
		if (Sum("test", 1, 2, 3) != 10 || Sum("ab") != 2) return 4;
		if (*sPtrs[0][1] != 5 || *sPtrs[1][0] != 5 || sPtrs[1][1] != null || sPtrs[2][0] != null) return 5;
		if (cNames[1][0] != "C" || cNames[2][1] != null) return 6;
		int[2][2] b = .((1, 2), (3, ));
		int[3] c = (1, 2, );
		if (b[1][0] + b[1][1] != 3 || c[1] + c[2] != 2) return 7;
		int n = 3;
		delegate void() d = scope [&] () => { Compiler.Mixin("n += 4;"); };
		d();
		if (n != 7) return 8;
		Fields f = scope .();
		if (f.mA.mV != 1 || f.mB.mV != 0 || f.mC == null || f.mD != null) return 9;
		if (!(Three(4) case .Ok(let t)) || t.0 + t.1 != 6) return 10;
		return 42;
	}
}
