// expect: 0
// N29: a namespace's `static { }` block holds globals: by bare name from
// any file, as `Ns.Name` and `global::Ns.Name`, generic methods included;
// an [OnCompile] generator in the block emits into it (`extension Ns.{`).
using System;

namespace Other
{
	static
	{
		public const int sOther1 = 123;
		public static int Twice(int x) => x * 2;
	}
}

namespace OtherEmit
{
	static
	{
		[OnCompile(.TypeInit), Comptime]
		static void Generate()
		{
			Compiler.EmitTypeBody(typeof(Self), "public const int cOtherEmit = 456;");
			Compiler.EmitTypeBody(typeof(Self), "public static int OtherEmitMethod() => 567;");
			Compiler.EmitTypeBody(typeof(Self), "public static String sOtherEmitStr = \"abc\";");
		}
	}
}

namespace B
{
	static
	{
		public static int Init() { return 5; }
		public static int MethodT<T>() { return sizeof(T); }
	}
}

using Other;
using OtherEmit;

class Program {
	public static int32 Main() {
		int32 bad = 0;
		if (sOther1 != 123 || Twice(4) != 8 || Other.Twice(5) != 10) { bad |= 1; }
		if (cOtherEmit != 456) { bad |= 2; }
		if (OtherEmitMethod() != 567) { bad |= 4; }
		if (sOtherEmitStr.Length != 3 || !sOtherEmitStr.Contains('b')) { bad |= 8; }
		if (B.Init() != 5 || global::B.Init() != 5) { bad |= 16; }
		if (B.MethodT<float>() != 4 || global::B.MethodT<int16>() != 2) { bad |= 32; }
		return bad;
	}
}
