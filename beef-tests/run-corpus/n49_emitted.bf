// expect: 33
// N49: a `[Comptime]` method writes directives too.
using System;
struct CountedAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		Compiler.EmitTypeBody(type, """
			#if DEBUG
			public static int32 Made() => 11;
			#elif RELEASE
			public static int32 Made() => 12;
			#endif
			#if NO
			this is nothing
			#endif
			""");
	}
}
[Counted]
class One { }
namespace Deep
{
	class Outer<T>
	{
		[Counted]
		public class Inner { }
	}
}
class Program
{
	[Comptime]
	static int32 Eleven()
	{
#if DEBUG
		return 11;
#else
		return 13;
#endif
	}

	public static int32 Main() => One.Made() + Deep.Outer<int>.Inner.Made() + Eleven();
}
