// expect: 42
// N46: GetParamCustomAttribute<A>(i); the FieldType that OnFieldInit sees.
using System;
using System.Reflection;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

[AttributeUsage(.Parameter, .ReflectAttribute)]
struct ParamAttrAttribute : Attribute {
	public int32 mA;
	public int32 mB;
	public this(int32 a) { mA = a; mB = 0; }
}
[Reflect(.Methods)]
struct SP {
	public int Method([ParamAttr(2)] int a, int b, [ParamAttr(3, mB = 5)] int c) { return a + b + c; }
	public int Method([ParamAttr(9)] int a) { return a; }
	public static void Other([ParamAttr(7)] String s) { }
}
class Program {
	[AttributeUsage(.Field, .ReflectAttribute)]
	struct OptAttribute : Attribute, IOnFieldInit {
		Object mV;
		public this(Object v) { mV = v; }
		[Comptime]
		public void OnFieldInit(FieldInfo fi, Self* prev) {
			Type d = mV.GetType();
			if (d.IsBoxed) d = d.UnderlyingType;
			String name = fi.FieldType.GetFullName(.. scope .());
			Compiler.EmitTypeBody(typeof(Self), scope $"public static String {fi.Name}Type => \"{name} {d == fi.FieldType}\";");
		}
	}
	class F {
		[Opt("123")] public String a;
		[Opt((int32)3)] public int32 b;
		[Opt((int32)3)] public int64 c;
	}
	static int32 Main() {
		for (let m in typeof(SP).GetMethods()) {
			Out.LineF("{} {}", m.Name, m.ParamCount);
			for (int i < m.ParamCount) {
				if (m.GetParamCustomAttribute<ParamAttrAttribute>(i) case .Ok(let a)) Out.LineF(" {} {} {}", i, a.mA, a.mB);
				else Out.LineF(" {} none", i);
			}
		}
		let m = typeof(SP).GetMethod("Other").Value;
		int32 first = m.GetParamCustomAttribute<ParamAttrAttribute>(0).Get().mA;
		Out.Line(first);
		Out.Line(m.GetParamCustomAttribute<ParamAttrAttribute>(1) case .Err);
		String[3] all = .(F.aType, F.bType, F.cType);
		for (String s in all) Out.Line(s);
		return Out.Is(
		"Method 3\n" +
		" 0 2 0\n" +
		" 1 none\n" +
		" 2 3 5\n" +
		"Method 1\n" +
		" 0 9 0\n" +
		"Other 1\n" +
		" 0 7 0\n" +
		"7\n" +
		"True\n" +
		"System.String True\n" +
		"int32 True\n" +
		"int64 False\n") ? 42 : 1;
	}
}
