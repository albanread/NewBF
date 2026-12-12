// expect: 0
// N35: `Compiler.Mixin(expr)` with text computed at compile time (the shape of
// upstream's Comptime.bf `ComputeMath`): per instance of a generic method,
// from const String parameters, given or inferred from a literal argument, and
// in an ordinary method, where the text declares locals.
using System;
using System.Collections;

class Program
{
	static Type MathType<T, T2>() { return typeof(T); }

	static String MathText<T, T2>(String expr)
	{
		if ((typeof(T) == typeof(float)) && (typeof(T2) == typeof(int)))
			return scope $"return a{expr}(T)b;";
		else
			return "return default;";
	}

	static comptype(MathType<T, T2>()) Compute<T, T2, TExpr>(T a, T2 b, TExpr expr) where TExpr : const String
	{
		Compiler.Mixin(MathText<T, T2>(expr));
	}

	static void Fields(int count, String into)
	{
		for (int i < count)
			into.AppendF("int v{0} = {1}; total += v{0};", i, (i + 1) * 10);
	}

	static String Locals(int count)
	{
		let s = new String();
		Fields(count, s);
		s.Append("Func<int, int> inc = scope (x) => x + 1; total = inc(total) - 1; List<int> made = scope .(); made.Add(total); ");
		return s;
	}

	class Sizes<T>
	{
		public static int Get()
		{
			int r = 0;
			Compiler.Mixin(scope $"r = {sizeof(T) * 2};");
			return r;
		}
	}

	public static int32 Main()
	{
		int32 bad = 0;
		float m = Compute(2.5f, 2, "*");
		if (m != 5.0f) { bad |= 1; }
		if (Compute<float, int, "+">(2.5f, 1, "+") != 3.5f) { bad |= 2; }
		if (Compute<int, int, "+">(2, 1, "+") != 0) { bad |= 4; }
		int total = 0;
		Compiler.Mixin(Locals(3));
		if (total != 60 || v2 != 30 || made[0] != 60) { bad |= 8; }
		if (Sizes<int32>.Get() != 8 || Sizes<int64>.Get() != 16) { bad |= 16; }
		return bad;
	}
}
