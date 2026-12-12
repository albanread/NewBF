// expect: 0
// N33: `Compiler.EmitTypeBody` into a plain enum. An `[OnCompile]`
// generator declared in the enum, and an `IComptimeTypeApply` attribute on
// one (also with a trailing comma after the last case, and with
// `type.GetFields()` reading the cases), add members to the enum; before
// N33 the text was dropped without a word.
using System;
using System.Collections;

namespace Paint
{
	enum Color
	{
		Red, Green, Blue;

		[OnCompile(.TypeInit), Comptime]
		static void Gen()
		{
			Compiler.EmitTypeBody(typeof(Self), "public static int Count() => 3;\n");
			Compiler.EmitTypeBody(typeof(Color), "public int Next() => ((int)this + 1) % 3;\n");
		}
	}
}

struct TwiceAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		Compiler.EmitTypeBody(type, "public int Twice() => (int)this * 2;\n");
	}
}

struct NamesAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		String body = scope .();
		for (let field in type.GetFields())
			body.AppendF($"if (this == .{field.Name}) return \"{field.Name}\"; ");
		Compiler.EmitTypeBody(type, scope $"public String Name() {{ {body}return \"?\"; }}\n");
	}
}

[Twice]
enum Shade { Light, Dark, }

[Names]
enum Size { Small, Large }

class Program
{
	static int32 Main()
	{
		int32 bad = 0;
		if (Paint.Color.Count() != 3) { bad |= 1; }
		Paint.Color c = .Blue;
		if (c.Next() != 0) { bad |= 2; }
		Shade s = .Dark;
		if (s.Twice() != 2) { bad |= 4; }
		Size z = .Large;
		if (z.Name() != "Large") { bad |= 8; }
		return bad;
	}
}
