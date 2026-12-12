// expect: 0
// N35: the corlib's RefCounted: `operator->` (`r->mA`, `s->Clear()`), an
// implicit conversion to the class it holds, `.Create(a, b)` with inferred
// type arguments beside a `Create() where T : new`, `new T(a, b)`, and
// `Self` in a generic type.
using System;
class Thing { public int mA; public static int sAlive; public this(int a, int b) { mA = a + b; sAlive++; } public ~this() { sAlive--; } }
class Own : RefCounted { public static int sGone; public ~this() { sGone++; } }
class Program {
	public static int32 Main() {
		RefCounted<Thing> r = .Create(3, 4);
		r.AddRef();
		if (r->mA != 7 || r.Value.mA != 7 || r.RefCount != 2) return 1;
		r.Release();
		if (Thing.sAlive != 1) return 2;
		Thing t = r;
		if (t.mA != 7) return 3;
		r.Release();
		if (Thing.sAlive != 0) return 4;
		RefCounted<String> s = .Create("Abc");
		if (s->Length != 3) return 5;
		s->Clear();
		if (s.Value.Length != 0) return 6;
		s.Release();
		Own o = new Own();
		o.AddRef(); o.Release();
		if (Own.sGone != 0) return 7;
		o.ReleaseLastRef();
		if (Own.sGone != 1) return 8;
		return 0;
	}
}
