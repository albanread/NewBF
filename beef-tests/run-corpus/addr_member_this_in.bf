// expect: 16
// N13: `(&x).f` is the place `x.f`, through a local and through a `this in`
// receiver, which is passed by reference (as `this ref`).
struct SA { public int mA; }
class Program {
	public static void Add(this in SA @this) { (&@this).mA += 1000; }
	public static int32 Main() { SA s = .(); s.mA = 5; (&s).mA += 10; SA* p = &s; p.mA += 1; s.Add(); return (int32)(s.mA - 1000); }
}
