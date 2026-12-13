// expect: 735
// corlib String: Replace(char8,char8) swaps each `from` for `to` in place (N40:
// as upstream's; it gave a new String); Count(char8) tallies occurrences; LastIndexOf(char8)
// scans from the end. "a.b.c.d" → Replace('.','-') = "a-b-c-d" (len 7), three
// dots, last dot at index 5.
class Program {
	public static int32 Main() {
		String s = new String("a.b.c.d");
		int32 dots = (int32)s.Count('.');         // 3
		int32 last = (int32)s.LastIndexOf('.');   // 5
		s.Replace('.', '-');
		if (s != "a-b-c-d") { delete s; return 1; }
		int32 result = (int32)s.Length * 100 + dots * 10 + last;  // 735
		delete s;
		return result;
	}
}
