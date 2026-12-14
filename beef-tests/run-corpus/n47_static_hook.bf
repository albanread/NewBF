// expect: 42
// N47: `[StaticHook]`: the static methods of a type can be called through
// fields that another type puts its own in, which call what was there.
using System;

static class Disc {
	[StaticHook]
	public static int Size(StringView name) { return name.Length; }
	[StaticHook]
	public static void Grow(ref int n, int by) { n += by; }
	[StaticHook]
	public static bool Find(StringView name, out int at) { at = 3; return name == "a"; }
	public static int Other() { return 1; }

	[StaticHook(typeof(SelfOuter))]
	public struct Hook { }
}

static class Packed {
	[StaticHook(typeof(Disc.Hook), typeof(Packed))]
	struct Under { }

	[StaticHook]
	public static int Size(StringView name) {
		if (name.StartsWith("zip/")) { return 10; }
		return Under.sSize(name);
	}
	[StaticHook]
	public static void Grow(ref int n, int by) { Under.sGrow(ref n, by * 2); }
}

class Program {
	public static int32 Main() {
		int r = Disc.Size("zip/file"); // 8: not through the hook
		r += Disc.Hook.Size("zip/file"); // 10
		r += Disc.Hook.Size("four"); // 4
		Disc.Hook.Grow(ref r, 5); // 10
		if (Disc.Hook.Find("a", var at)) { r += at; } // 3, which nobody hooked
		Disc.Hook.sSize = => Five;
		r += Disc.Hook.Size("anything"); // 5
		Disc.Hook.sSize = null;
		r += Disc.Hook.Size("ab"); // 2
		return (int32)r;
	}
	static int Five(StringView s) { return 5; }
}
