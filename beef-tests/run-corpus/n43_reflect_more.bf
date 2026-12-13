// expect: 42
// N43: objects made from their types, values put in objects, full names,
// what a type derives from, and attributes on the members of generic types.
// Also `.Make(…)` of a generic method where its type is wanted, and extension
// methods of a type that the receiver converts to.
using System;
using System.Collections;
using System.Reflection;

namespace Zoo
{
	interface INoise { void Make(String to); }
	interface ILoud : INoise {}

	abstract class Animal
	{
		public int legs = 4;
		public this() { legs++; }
		public abstract int Weight { get; }
	}

	class Dog : Animal, ILoud
	{
		public String name = new .("rex") ~ delete _;
		public override int Weight => legs * 10;
		public void Make(String to) { to.Append("woof"); }
	}

	class Cat : Animal
	{
		public override int Weight => 3;
	}

	class Named { public this(String s) {} }
	struct Point { public int x = 3; public int y; public double z = 0.5; }
	class Holder<T> { public T value; public int made = 7; }
}

[AttributeUsage(.Field | .Class | .Method)]
struct TagAttribute : Attribute
{
	public int n;
	public this(int n) { this.n = n; }
}

class Table<T>
{
	[Tag(3)] public T key;
	[Tag(4), Tag(5)] public int count;
	public int plain;
	[Tag(6)] public void Run() {}
}

struct Wrapped
{
	public int size;
	public static Wrapped Of<T>(T v) { Wrapped w = .(); w.size = sizeof(T); return w; }
}

static class Extend
{
	public static int Vowels(this StringView s)
	{
		int n = 0;
		for (let c in s.RawChars) if ("aeiou".Contains(c)) n++;
		return n;
	}
	public static double Half(this double d) => d / 2;
}

class Program
{
	static int sBad;
	static void Is(StringView have, StringView want, int line = Compiler.CallerLineNum)
	{
		if (have == want) return;
		Console.WriteLine("line {}: {} and not {}", line, have, want);
		sBad++;
	}
	static void Is(bool b, int line = Compiler.CallerLineNum)
	{
		if (b) return;
		Console.WriteLine("line {}", line);
		sBad++;
	}

	static int Main()
	{
		// A maker of animals by their names.
		let kinds = scope Dictionary<String, Type>();
		kinds["dog"] = typeof(Zoo.Dog);
		kinds["cat"] = typeof(Zoo.Cat);
		int weight = 0;
		for (let (name, type) in kinds)
		{
			if (type.CreateObject() case .Ok(let o))
			{
				let a = (Zoo.Animal)o;
				weight += a.Weight;
				if (let d = a as Zoo.Dog) Is(d.name, "rex");
				delete a;
			}
		}
		Is(weight == 53);
		Is(typeof(Zoo.Animal).CreateObject() case .Err);
		Is(typeof(Zoo.Named).CreateObject() case .Err);
		Is(typeof(Zoo.Point).CreateObject() case .Err);
		let h = typeof(Zoo.Holder<int>).CreateObject().Value;
		Is(((Zoo.Holder<int>)h).made == 7);
		Is(h.GetType().GetFullName(.. scope .()), "Zoo.Holder<int>");
		delete h;

		Type dog = typeof(Zoo.Dog);
		Is(dog.IsSubtypeOf(typeof(Zoo.Animal)) && dog.IsSubtypeOf(typeof(Object)) && !dog.IsSubtypeOf(typeof(Zoo.Cat)));
		Is(dog.ImplementsInterface(typeof(Zoo.INoise)) && dog.ImplementsInterface(typeof(Zoo.ILoud)));
		Is(!typeof(Zoo.Cat).ImplementsInterface(typeof(Zoo.INoise)));
		Is(dog.GetFullName(.. scope .()), "Zoo.Dog");
		Is(dog.GetName(.. scope .()), "Dog");

		Variant v = .Create(Zoo.Point());
		let held = v.GetBoxed().Value;
		Is(((Zoo.Point)held).z == 0.5 && ((Zoo.Point)held).x == 3);
		delete held;
		v.Dispose();
		v = .Create("text");
		Is(v.GetBoxed() case .Err);

		let text = scope String();
		for (let f in typeof(Table<int>).GetFields())
		{
			text.Append(f.Name);
			if (f.GetCustomAttribute<TagAttribute>() case .Ok(let a)) text.AppendF(" first {}", a.n);
			for (let a in f.GetCustomAttributes<TagAttribute>()) text.AppendF(" {}", a.n);
			text.Append("; ");
		}
		for (let m in typeof(Table<int>).GetMethods())
			if (m.HasCustomAttribute<TagAttribute>()) text.Append(m.Name);
		Is(text, "key first 3 3; count first 4 4 5; plain; Run");

		Wrapped w = .Of(5);
		Is(w.size == 8);
		w = .Of<int32>(5);
		Is(w.size == 4);
		Is("banana".Vowels() == 3 && scope String("you").Vowels() == 2 && 5.Half() == 2.5);
		return sBad == 0 ? 42 : 1;
	}
}
