// expect: 876
// String.IndexOf(String) substring search + ToUpper/ToLower. IndexOf(String) is
// overload-resolved against IndexOf(char8) by the String argument. ToUpper and
// ToLower change the string in place, as upstream does (N9).
//   "Hello, World".IndexOf("World") = 7 ; .IndexOf("xyz") = -1
//   ToUpper()[0] = 'H' (72) ; ToLower()[0] = 'h' (104)
//   r = 7*100 + (-1 + 1) + 72 + 104 = 700 + 0 + 72 + 104 = 876
class Program {
	public static int32 Main() {
		String s = new String("Hello, World");
		int32 idx = (int32)s.IndexOf("World");
		int32 miss = (int32)s.IndexOf("xyz");
		String up = scope String(s);
		up.ToUpper();
		String lo = scope String(s);
		lo.ToLower();
		int32 r = idx * 100 + (miss + 1) + (int32)up[0] + (int32)lo[0];
		if (up != "HELLO, WORLD" || lo != "hello, world") { r = 1; }
		delete s;
		return r; // 876
	}
}
