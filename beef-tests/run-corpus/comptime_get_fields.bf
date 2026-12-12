// expect: 0
// N32: comptime field reflection. In an `IComptimeTypeApply.ApplyToType`,
// `type.GetFields()` gives the type's declared fields in order: `Name`,
// `FieldType` (a distinct `Type` per primitive), `MemberOffset`,
// `IsInstanceField`, `DeclaringType`; `type.IsUnion`.
// The generator emits a `Serialize` built from them and adds an interface.
using System;
using System.Collections;

interface IDescribe
{
	void Describe(String s);
}

struct SerializableAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		Runtime.Assert(!type.IsUnion);
		String body = scope .();
		for (let field in type.GetFields())
		{
			if (!field.IsInstanceField || field.DeclaringType != type)
				continue;
			body.AppendF($"s.AppendF(\"{field.Name}={{}} \", {field.Name}); ");
		}
		Compiler.EmitTypeBody(type, scope $"public void Describe(String s) {{ {body}}}\n");
		Compiler.EmitAddInterface(type, typeof(IDescribe));
	}
}

struct LayoutAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		int n = 0;
		int ok = 0;
		for (let field in type.GetFields())
		{
			if (n == 0 && field.Name == "mA" && field.FieldType == typeof(int32) && field.MemberOffset == 0) ok |= 1;
			if (n == 1 && field.Name == "mB" && field.FieldType == typeof(double) && field.MemberOffset == 8) ok |= 2;
			if (n == 2 && field.Name == "sCount" && !field.IsInstanceField && field.FieldType != typeof(double)) ok |= 4;
			n++;
		}
		Compiler.EmitTypeBody(type, scope $"public static int Checked() => {ok * 10 + n};\n");
	}
}

struct CasesAttribute : Attribute, IComptimeTypeApply
{
	[Comptime]
	public void ApplyToType(Type type)
	{
		String names = scope .();
		for (let field in type.GetFields())
			names.Append(field.Name);
		bool union = type.IsUnion;
		Compiler.EmitTypeBody(type, scope $"public static String Names() => \"{names}\";\npublic static bool Union() => {union ? "true" : "false"};\n");
	}
}

[Serializable]
struct Point
{
	public int mX;
	public float mY;
	public static int sMade;
}

[Layout]
struct Rec
{
	public int32 mA;
	public double mB;
	public static int8 sCount;
}

[Cases, Union]
struct Either
{
	public int32 mI;
	public float mF;
}

class Program
{
	static void Show(IDescribe d, String s) => d.Describe(s);

	public static int32 Main()
	{
		int32 bad = 0;
		Point p = .() { mX = 3, mY = 1.5f };
		String s = scope .();
		p.Describe(s);
		if (s != "mX=3 mY=1.5 ") bad |= 1;
		s.Clear();
		Show(p, s);
		if (s != "mX=3 mY=1.5 ") bad |= 2;
		if (Rec.Checked() != 73) bad |= 4;
		if (Either.Names() != "mImF" || !Either.Union()) bad |= 16;
		return bad;
	}
}
