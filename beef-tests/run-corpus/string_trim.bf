// expect: 751
// String.Trim / TrimStart / TrimEnd remove ASCII whitespace (space/tab/CR/LF)
// in place, as upstream does (N9; they used to return a new String).
//   "  hi  " Trim      = "hi"   (len 2)
//   "  hi  " TrimStart = "hi  " (len 4)
//   "  hi  " TrimEnd   = "  hi" (len 4)
//   "\t\nok\r " Trim   = "ok"   (len 2; [0] = 'o' = 111)
//   r = 2*100 + 4*100 + 4*10 + 111 = 200 + 400 + 40 + 111 = 751
class Program {
	public static int32 Main() {
		String a = scope String("  hi  ");
		a.Trim();
		String b = scope String("  hi  ");
		b.TrimStart();
		String c = scope String("  hi  ");
		c.TrimEnd();
		String d = scope String("\t\nok\r ");
		d.Trim();
		int32 r = (int32)(a.Length() * 100 + b.Length() * 100 + c.Length() * 10) + (int32)d[0];
		if (b[0] != 'h' || c[2] != 'h' || a != "hi") { r = 1; }
		return r;
	}
}
