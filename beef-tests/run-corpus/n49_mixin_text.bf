// expect: 15
// N49: the text of a `Compiler.Mixin`, one that is there and one that is made,
// has the names of the file it is written in.
#define HERE
using System;
class Program
{
	[Comptime]
	static String Text(int n)
	{
		return new $"\n#if DEBUG\n\tr |= {n};\n#else\n\tr = 1{n}0;\n#endif\n";
	}

	public static int32 Main()
	{
		int32 r = 0;
		Compiler.Mixin("""
			#if DEBUG && BF_64_BIT
			r |= 1;
			#else
			r = 100;
			#endif
			""");
		Compiler.Mixin("#if NO\nr = 200;\n#endif\nr |= 2;");
		Compiler.Mixin(Text(4));
		// (What the file defines is the file's, and not the text's.)
		Compiler.Mixin("\n#if HERE\nr = 300;\n#else\nr |= 8;\n#endif\n");
		return r;
	}
}
