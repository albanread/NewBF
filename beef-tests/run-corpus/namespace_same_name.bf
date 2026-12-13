// expect: 0
// N21: two types with one name in two namespaces are two types. A name
// resolves from the current namespace outward, then through the `using`s of
// the enclosing namespace block; `Ns.Type` names either one.
namespace NsA {
	class Foo {
		public static int V() { return 1; }
		public int mX = 10;
	}
	class UseA {
		public static int Get() { Foo f = scope .(); return Foo.V() + f.mX; }
	}
}
namespace NsB {
	class Foo {
		public static int V() { return 2; }
		public int mX = 20;
		public static int sCount = 5;
	}
	struct Pt { public int mX; public this(int x) { mX = x; } }
	class UseB {
		public static int Get() { Foo f = scope .(); return Foo.V() + f.mX; }
	}
}
namespace NsC {
	struct Pt { public int mX; public int mY; public this(int x, int y) { mX = x; mY = y; } }
}
namespace Main {
	using NsB;
	class Program {
		public static int32 Main() {
			int bad = 0;
			if (NsA.UseA.Get() != 11) { bad |= 1; }
			if (UseB.Get() != 22) { bad |= 2; }
			if (Foo.V() != 2) { bad |= 4; }
			if (NsA.Foo.V() != 1 || NsB.Foo.V() != 2) { bad |= 8; }
			NsA.Foo a = scope .();
			if (a.mX != 10) { bad |= 16; }
			if (Foo.sCount != 5) { bad |= 32; }
			Pt p = .(3);
			NsC.Pt q = .(4, 5);
			if (p.mX != 3 || q.mX + q.mY != 9) { bad |= 64; }
			bad |= VBase.Check() * 128;
			return (int32)bad;
		}
	}
}
// N21: a derived value struct's constructor without a chain runs its base's
// parameterless constructor first (root first); an explicit `: base(…)`
// replaces it.
class VBase {
	struct A { public int mA; public this() { mA = 5; } public this(int a) { mA = a; } }
	struct B : A { public int mB; public this() { mB = mA + 1; } public this(int b) : base(b) { mB = b; } }
	struct C : B { public int mC; public this() { mC = mA + mB; } }
	public static int Check() {
		B b = .();
		C c = .();
		B b2 = .(9);
		if (b.mA != 5 || b.mB != 6) { return 1; }
		if (c.mA != 5 || c.mB != 6 || c.mC != 11) { return 2; }
		if (b2.mA != 9 || b2.mB != 9) { return 4; }
		return 0;
	}
}
