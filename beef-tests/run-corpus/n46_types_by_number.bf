// expect: 42
// N46: UnderlyingType, TypeId, TypeIdEnd, GetType(id), FieldCount, TypeCode,
// GetParamName; Compiler.IsComptime, IsBuilding, Assert.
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

class Foo { }
enum Mode { A, B = 4 }
enum Small : uint8 { A, B }
struct Trait<T> { }
interface I { }
enum P { case A(int a); case B; }
struct Sx { int a; }
[Reflect(.Methods)]
class Adder {
	public int Sum(int first, String second, int32 third) { return 0; }
	public static void Nothing() { }
}
class Program {
	[Comptime]
	static void Show(Type t) { if (t == null) Out.Line("null"); else Out.Line(t); }
		static void Code(Type t) { Out.LineF("{} {} {}", t, t.TypeCode, (int)t.TypeCode); }
	[Comptime]
	static int AtCompile() => typeof(Trait<int32>).GetTypeId();

	[Comptime]
	static int At() { return Compiler.IsComptime ? 1 : 2; }
	static int Two() { return Compiler.IsComptime ? 1 : 2; }
	const int cN = 5;
	static int32 Main() {
		Show(typeof(int*).UnderlyingType);
		Show(typeof(char8**).UnderlyingType);
		Show(typeof(Foo*).UnderlyingType);
		Show(typeof(Mode).UnderlyingType);
		Show(typeof(Small).UnderlyingType);
		Show(typeof(int32[3]).UnderlyingType);
		Show(typeof(int).UnderlyingType);
		Show(typeof(Foo).UnderlyingType);
		Show(typeof(Small*).UnderlyingType);
		int found = 0;
		for (int i < (int)Type.TypeIdEnd) {
			if (i > 10000) break;
			Type t = Type.[Friend]GetType((.)i);
			if (t != null && (int)t.TypeId == i) found++;
		}
		Out.Line(found > 10);
		Out.Line(Type.[Friend]GetType(typeof(Mode).TypeId) == typeof(Mode));
		Out.Line(typeof(StringView).FieldCount);
		{
			const int only = AtCompile();
			Type t = Type.[Friend]GetType((.)only);
			Out.Line(t == null);
			let r = typeof(Trait<uint8>);
			Out.Line(Type.[Friend]GetType(r.TypeId) == r);
		}

		Code(typeof(bool)); Code(typeof(int)); Code(typeof(uint8)); Code(typeof(char32)); Code(typeof(float)); Code(typeof(double));
		Code(typeof(Foo)); Code(typeof(I)); Code(typeof(Mode)); Code(typeof(P)); Code(typeof(Sx)); Code(typeof(int*)); Code(typeof(int[3])); Code(typeof(String)); Code(typeof(void)); Code(typeof(int[]));
		TypeCode c = .Int32;
		Out.Line(typeof(int32).TypeCode == c);
		Object o = scope box 3;
		Out.Line(o.GetType().IsBoxed);
		
		Compiler.Assert(cN == 5);
		Compiler.Assert(sizeof(int) == 8, "wide");
		const int a = At();
		Out.Line(a);
		Out.Line(At());
		Out.Line(Two());
		Out.Line(Compiler.IsBuilding);
		
		for (let m in typeof(Adder).GetMethods()) {
			Out.PutF("{}:", m.Name);
			for (int i < m.ParamCount) Out.PutF(" {}", m.GetParamName(i));
			Out.End();
		}
				return Out.Is(
		"int\n" +
		"char8*\n" +
		"Foo\n" +
		"int8\n" +
		"uint8\n" +
		"int32\n" +
		"null\n" +
		"null\n" +
		"Small\n" +
		"True\n" +
		"True\n" +
		"2\n" +
		"True\n" +
		"True\n" +
		"bool Boolean 9\n" +
		"int Int 28\n" +
		"uint8 UInt8 11\n" +
		"char32 Char32 34\n" +
		"float Float 35\n" +
		"double Double 36\n" +
		"Foo Object 43\n" +
		"I Interface 44\n" +
		"Mode Enum 46\n" +
		"P Enum 46\n" +
		"Sx Struct 45\n" +
		"int* Pointer 3\n" +
		"int[3] None 0\n" +
		"System.String Object 43\n" +
		"void None 0\n" +
		"int[] Object 43\n" +
		"True\n" +
		"False\n" +
		"1\n" +
		"1\n" +
		"2\n" +
		"True\n" +
		"Nothing:\n" +
		"Sum: first second third\n") ? 42 : 1;
	}
}
