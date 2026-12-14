// expect: 0
// N31: reflection, the first slice. `typeof(T).GetCustomAttribute<A>()` (also
// `typeof(Self)` and a local holding a `typeof`) builds the attribute written
// on T, named members included, as `Result<A>.Ok`, or gives `.Err`;
// `HasCustomAttribute<A>()` answers. `if (var a = result)` binds a Result's
// `Ok` payload. `obj.GetType()` formats as its name, and corlib types
// report upstream's namespace in `GetFullName`.
using System;
namespace Tests;
[AttributeUsage(.All)]
struct AddFieldAttribute : Attribute
{
	public Type mType;
	public String mName;
	public int mVal;
	public int32 mExtra;
	public int32 Extra { set mut { mExtra = value; } }
	public this(Type type, String name, int val) { mType = type; mName = name; mVal = val; mExtra = 0; }
}
struct OtherAttribute : Attribute { }
class MarkAttribute : Attribute { public int32 mV; public this(int32 v) { mV = v; } }
[AddField(typeof(Program), "D", 4, Extra=9)]
struct Marked { public int32 mA; }
[Mark(7)]
class Animal { }
class Dog : Animal { }
class Program {
	static int Probe() {
		if (var a = typeof(Self).GetCustomAttribute<AddFieldAttribute>())
			return a.mVal;
		return -1;
	}
	public static int32 Main() {
		int32 bad = 0;
		if (var a = typeof(Marked).GetCustomAttribute<AddFieldAttribute>()) {
			if (a.mName != "D" || a.mVal != 4 || a.mExtra != 9) bad |= 1;
			if (a.mType != typeof(Program)) bad |= 1;
		} else bad |= 2;
		let t = typeof(Marked);
		if (!t.HasCustomAttribute<AddFieldAttribute>() || t.HasCustomAttribute<OtherAttribute>()) bad |= 4;
		if (t.GetCustomAttribute<OtherAttribute>() case .Ok) bad |= 8;
		if (!(t.GetCustomAttribute<AddFieldAttribute>() case .Ok(let b)) || b.mVal != 4) bad |= 16;
		if (Probe() != -1) bad |= 32;
		if (typeof(Animal).GetCustomAttribute<MarkAttribute>() case .Ok(let m)) {
			if (m.mV != 7) bad |= 64;
			delete m;
		} else bad |= 64;
		Animal an = scope Dog();
		String s = scope .();
		s.AppendF($"{an.GetType()}");
		if (s != "Tests.Dog" || an.GetType() != typeof(Dog)) bad |= 128;
		if (typeof(String).GetFullName(.. scope .()) != "System.String") bad |= 256;
		if (typeof(List<int32>).GetFullName(.. scope .()) != "System.Collections.List<int32>") bad |= 512;
		if (typeof(Dog).GetFullName(.. scope .()) != "Tests.Dog") bad |= 1024;
		return bad;
	}
}
