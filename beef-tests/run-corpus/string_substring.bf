// expect: 32
// String.Substring(start, len) is a view of `len` chars starting at `start`
// (N40: as upstream's; it was a new String, which the caller deleted).
//   s   = "abcdef"            (indices a=0 b=1 c=2 d=3 e=4 f=5)
//   sub = s.Substring(2, 3)   -> "cde"  (chars at 2,3,4), Length 3
// Pack the two checks into one int:
//   sub.Length * 10              = 3 * 10        = 30
//   sub[0] - 'a'                 = 'c' - 'a'      =  2   ('c'=99, 'a'=97)
//   total                                          = 32
class Program {
	public static int32 Main() {
		String s = new String("abcdef");
		StringView sub = s.Substring(2, 3);
		int32 r = (int32)(sub.Length * 10 + (sub[0] - 'a'));
		delete s;
		return r;
	}
}
