// NewBF corlib — the arguments of `static int32 Main(String[] args)` (N38),
// without the program's own name. The driver's entry makes them and deletes
// them after Main. Left out of a program that never says `String[]`.
static class ProgramArgs {
	[LinkName("newbf_program_arg")] static extern int32 Arg(int32 index, char8* buf, int32 cap);

	public static String[] Make() {
		int32 n = 0;
		while (Arg(n, null, 0) >= 0) { n++; }
		String[] args = new String[n];
		for (int32 i = 0; i < n; i++) {
			int32 len = Arg(i, null, 0);
			String s = new String();
			s.Reserve(len + 1);
			Arg(i, s.Ptr, len);
			s.Append(StringView(s.Ptr, len));
			args[i] = s;
		}
		return args;
	}

	public static void Delete(String[] args) {
		for (String s in args) { delete s; }
		delete args;
	}
}
