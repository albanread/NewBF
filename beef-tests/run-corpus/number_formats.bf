// expect: 0
// N37: the number formats `F`, `N`, `P`, `E` and the patterns `0.00`,
// `#,##0.##` (all but `F` were ignored), rounded half away from zero as
// upstream; `Console.Write` of a number, and null objects as `null`.
using System;

class Named { public override void ToString(String s) { s.Append("named"); } }

class Program
{
	static int32 sBad = 0;
	static void T<A>(StringView want, StringView fmt, A a)
	{
		String s = scope .();
		s.AppendF(scope String(fmt), a);
		if (s != scope String(want)) { sBad++; Console.WriteLine("BAD {} gives {}, not {}", fmt, s, want); }
	}

	static int32 Main()
	{
		T("1.56", "{:F2}", 1.555);
		T("3", "{:F0}", 2.5);
		T("-0.13", "{:F2}", -0.125);
		T("0.1", "{:F1}", 0.05);
		T("10.00", "{:F2}", 9.999);
		T("0.00", "{:F2}", 0.0);
		T("0.1000000", "{:F7}", 0.1f);
		T("7.0", "{:F1}", 7);
		T("12,345.68", "{:N}", 12345.678);
		T("-1,234,567", "{:N0}", -1234567);
		T("999", "{:N0}", 999);
		T("1,000.0", "{:n1}", 999.96);
		T("50.00 %", "{:P}", 0.5);
		T("12.3 %", "{:P1}", 0.1234);
		T("1.23E+004", "{:E2}", 12345.678);
		T("1.500000e-003", "{:e}", 0.0015);
		T("1.50", "{:0.00}", 1.5);
		T("007", "{:000}", 7);
		T("-007.50", "{:000.00}", -7.5);
		T("3", "{:0}", 2.7);
		T("1.5", "{:0.##}", 1.5);
		T("2", "{:0.##}", 2.0);
		T(".5", "{:#.##}", 0.5);
		T("1,234,567.9", "{:#,##0.#}", 1234567.89);
		T("0,001,234", "{:0,000,000}", 1234);
		T("00FF", "{:X4}", 255);
		T("-005", "{:D3}", -5);
		T("1.5", "{:G}", 1.5);
		T("  1.50|", "{,6:F2}|", 1.5);
		Named n = null;
		Object o = null;
		T("null null", "{0} {0}", n);
		T("null", "{}", o);
		n = scope Named();
		T("named", "{}", n);
		String s = scope .();
		s.Append(scope $"{1234.5:N1} {n} {7:00}");
		if (s != "1,234.5 named 07") { sBad++; Console.WriteLine(s); }
		Console.Write(4);
		Console.Write(2.5);
		Console.Write(true);
		Console.WriteLine(n);
		Console.WriteLine(o);
		StringView v = "view";
		Console.Write(v);
		Console.WriteLine(v);
		return sBad;
	}
}
