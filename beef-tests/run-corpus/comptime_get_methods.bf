// expect: 0
// N33: comptime method reflection. In a `[Comptime]` generator,
// `((TypeInstance)typeof(T)).GetMethod(i)` gives `.Ok(method)` for each of
// T's declared methods in order and `.Err` past the end (upstream's
// Comptime.bf:354 shape: `if (x case .Ok(let method))`); `GetMethods()`
// iterates them; `GetMethod("Name")` finds one by name. `Name`,
// `ParamCount` and `IsStatic` describe each.
using System;
using System.Collections;

class MethodSource
{
	public static void Alpha() { }
	public static void Beta() { }
	public int Gamma(int a, int b) { return a + b; }
}

struct Lookup
{
	[OnCompile(.TypeInit), Comptime]
	static void Generate()
	{
		let source = (TypeInstance)typeof(MethodSource);
		int found = 0;
		int named = 0;
		for (int i < 64)
		{
			if (source.GetMethod(i) case .Ok(let method))
			{
				found++;
				if ((method.Name == "Alpha") || (method.Name == "Beta"))
					named++;
			}
		}
		int statics = 0;
		int nparams = 0;
		for (let m in typeof(MethodSource).GetMethods())
		{
			if (m.IsStatic)
				statics++;
			nparams += m.ParamCount;
		}
		int gamma = 0;
		if (source.GetMethod("Gamma") case .Ok(let g))
			gamma = g.ParamCount * 10 + (g.IsStatic ? 1 : 0);
		int missing = 0;
		if (source.GetMethod("Delta") case .Err(.NoResults))
			missing = 1;
		Compiler.EmitTypeBody(typeof(Self), scope $"""
			public const int cFound = {found};
			public const int cNamed = {named};
			public const int cStatics = {statics};
			public const int cParams = {nparams};
			public const int cGamma = {gamma};
			public const int cMissing = {missing};
			""");
	}
}

class Program
{
	static int32 Main()
	{
		int32 bad = 0;
		if (Lookup.cFound != 3) { bad |= 1; }
		if (Lookup.cNamed != 2) { bad |= 2; }
		if (Lookup.cStatics != 2) { bad |= 4; }
		if (Lookup.cParams != 2) { bad |= 8; }
		if (Lookup.cGamma != 20) { bad |= 16; }
		if (Lookup.cMissing != 1) { bad |= 32; }
		// Outside a generator `GetMethod` is still the run-time table:
		// MethodSource is not [Reflect(.Methods)], so it has none.
		if (typeof(MethodSource).GetMethodCount() != 0) { bad |= 64; }
		return bad;
	}
}
