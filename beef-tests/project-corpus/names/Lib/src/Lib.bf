// N49: the names of this project are its own list's: no DEBUG, nothing of the
// App's, and nothing that another file of it defines.
using System;
public class Lib
{
	public static int32 Seen()
	{
		int32 r = 0;
#if LIB_OWN && LIB_ALWAYS
		r |= 1;
#endif
#if !DEBUG && !LIB_GONE && !LIB_RELEASE
		r |= 2;
#endif
#if EVERYWHERE && ON_ONE
		r |= 4;
#endif
#if LIB_MAC && BF_PLATFORM_MACOS && ON_MAC
		r |= 8;
#elif LIB_LINUX && BF_PLATFORM_LINUX && ON_LINUX
		r |= 8;
#elif LIB_WINDOWS && BF_PLATFORM_WINDOWS && ON_WINDOWS
		r |= 8;
#endif
#if !ONE_FILE && !APP_OWN && !BF_DEPENDS_LIB && BF_DEPENDS_CORLIB
		r |= 16;
#endif
		return r; // 31
	}
}

// Its text is of the project whose type it is written in.
public struct SayAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		Compiler.EmitTypeBody(type, """
			#if DEBUG && !LIB_OWN
			public static int32 Whose() => 1;
			#elif LIB_OWN
			public static int32 Whose() => 10;
			#else
			public static int32 Whose() => 100;
			#endif
			""");
	}
}

[Say]
public class InLib { }
