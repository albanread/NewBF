// expect: 42
// N43: number formats with parts for negative numbers and zero, texts, `%`,
// an exponent, thousands; `G3` and `C`.
using System;

class Program
{
	static bool Is(StringView format, StringView want, params Object[] args)
	{
		let s = scope String();
		s.AppendF(format, params args);
		if (s == want) return true;
		Console.WriteLine("{} gave {}, not {}", scope String(format)..Replace("{", "(")..Replace("}", ")"), s, want);
		return false;
	}

	static int Main()
	{
		bool ok = true;
		ok &= Is("{:+0;-0} {:+0;-0} {:+0;-0}", "+5 -5 +0", 5, -5, 0);
		ok &= Is("{:0;(0);zero} {:0;(0);zero} {:0;(0);zero}", "5 (5) zero", 5, -5, 0);
		ok &= Is("{:0.0%} {:0%} {:0%}", "25.6% 50% 200%", 0.256, 0.5, 2);
		ok &= Is("{:'x'0} {:0.0E+0} {:0 'km'}", "x5 1.2E+4 7 km", 5, 12345.6, 7);
		ok &= Is("{:00:00} {:(000) 000-0000}", "12:34 (555) 123-4567", 1234, 5551234567);
		ok &= Is("{:0,,M} {:#,##0.00}", "1235M 1,234,567.89", 1234567890, 1234567.891);
		ok &= Is("{:G3} {:G3} {:G4} {:G5} {:G3}", "1.23E+03 1.23E-05 0.5 100 12", 1234.5, 0.00001234, 0.5, 100.0, 12);
		ok &= Is("{:C} {:C0}", "(\u{a4}12.50) \u{a4}1,234,567", -12.5, 1234567);
		ok &= Is("{} {} {:N0}", "-9223372036854775808 -128 -2,147,483,648", int64.MinValue, int8.MinValue, int32.MinValue);
		Console.WriteLine(int64.MinValue);
		Console.WriteLine(scope String()..Append(int.MinValue));
		let s = scope String();
		(0.125).ToString(s, "0.0%", null);
		ok &= s == "12.5%";
		Console.WriteLine($"{7:+0;-0} {-7:+0;-0} {s}");
		return ok ? 42 : 1;
	}
}
