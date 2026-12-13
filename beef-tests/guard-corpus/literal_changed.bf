// N40's mend: a text in quotes is the program's own. Whatever would change it
// stops the program; what leaves it as it is does not. Which case runs is put
// in place of the 0 by the test.
using System;
class Program {
	static void Test(int which) {
		String s = "Beef pie ";
		switch (which) {
		case 0: s.ToUpper();
		case 1: s.ToLower();
		case 2: s.Replace('e', 'a');
		case 3: s.Replace("Beef", "Fish");
		case 4: s.Trim();
		case 5: s.TrimEnd();
		case 6: " x".TrimStart();
		case 7: s.Clear();
		case 8: s.Set("x");
		case 9: s.Set(StringView(s).Substring(0, 4));
		case 10: s.Append('x');
		case 11: s.Remove(0, 1);
		case 12: s.Insert(0, "x");
		case 13: s[0] = 'F';
		default:
			"BEEF".ToUpper(); "beef".ToLower(); "pie".Trim(); "pie".Replace('x', 'y'); "".Clear(); s.Set(s);
			Console.WriteLine("unchanged {}", s);
		}
	}
	public static int32 Main() {
		Test(0);
		return 0;
	}
}
