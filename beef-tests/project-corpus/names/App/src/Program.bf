// expect: 63
// N49: each project's files have the names that its own settings say.
using System;
[Say]
class InApp { }
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if DEBUG && APP_OWN && EVERYWHERE && ON_ONE && !NOT_NOW
		r |= 1;
#endif
#if !LIB_OWN && !LIB_ALWAYS && !ONE_FILE && BF_DEPENDS_OWN_TESTS && BF_DEPENDS_BARE && BF_DEPENDS_LIB
		r |= 2;
#endif
		if (Lib.Seen() == 31) r |= 4;
		if (OneFile.Seen() == 1) r |= 8;
		if (Bare.Seen() == 1 && Own.Seen() == 1) r |= 16;
		if (InApp.Whose() == 1 && InLib.Whose() == 10) r |= 32;
		return r;
	}
}
