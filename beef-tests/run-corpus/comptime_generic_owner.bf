// expect: 0
// N30: an [OnCompile] generator, and an IComptimeTypeApply attribute, on a
// generic type run for each of its instances and emit into the generic
// type, so every instance has the emitted members.
using System;

class Program
{
	struct TaggedAttribute : Attribute, IComptimeTypeApply
	{
		int32 mTag;
		public this(int32 tag) { mTag = tag; }

		[Comptime]
		public void ApplyToType(Type type)
		{
			Compiler.EmitTypeBody(type, scope $"public int32 Tag() => {mTag};");
		}
	}

	struct Box<T>
	{
		public T mV;

		[OnCompile(.TypeInit), Comptime]
		public static void Gen()
		{
			Compiler.EmitTypeBody(typeof(Self), "public int Extra() => 9;");
		}
	}

	[Tagged(31)]
	class Holder<T>
	{
		public T mItem;
	}

	public static int32 Main()
	{
		int32 bad = 0;
		Box<int> b = .();
		Box<float> c = .();
		if (b.Extra() != 9 || c.Extra() != 9) { bad |= 1; }
		Holder<int8> h = scope .();
		Holder<String> h2 = scope .();
		if (h.Tag() != 31 || h2.Tag() != 31) { bad |= 2; }
		return bad;
	}
}
