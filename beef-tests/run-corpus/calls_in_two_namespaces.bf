// expect: 0
// N40: calls of generic and extension methods of one name in two namespaces.
using System;
using System.Collections;
namespace T1.A { static class X { public static int G<T>(T a) => 1; } class Z { public static int Q() => X.G(5); } }
namespace T1.B { static class X { public static int G<T>(T a) => 2; } class Z { public static int Q() => X.G(5); } } 
namespace T2.A { static class X { public static int G<T>(T a) => 1; } class Z { public static int Q() => X.G<int>(5); } }
namespace T2.B { static class X { public static int G<T>(T a) => 2; } class Z { public static int Q() => X.G<int>(5) + T2.B.X.G(3); } } 
namespace T3.A { class X { public int mN = 1; public int G<T>(T a) => mN; } class Z { public static int Q() => scope X().G<int>(5); } }
namespace T3.B { class X { public int mN = 2; public int G<T>(T a) => mN * 2; } class Z { public static int Q() { let x = scope X(); return x.G<int>(5) + x.G(3); } } } 
namespace T4.A { static class X { public static int G<T>(this T a) where T : concrete => 1; } class Z { public static int Q() => 5.G(); } }
namespace T4.B { static class X { public static int G<T>(this T a) where T : concrete => 2; } class Z { public static int Q() => 5.G(); } } 
namespace T5.A { static class X { public static int G(this int a) => 1; } class Z { public static int Q() => 5.G(); } }
namespace T5.B { static class X { public static int G(this int a) => 2; } class Z { public static int Q() => 5.G(); } } 
namespace T6.A { static class X { public static int Sm<T>(T v) where T : concrete, IEnumerable<int> { int s = 0; for (let e in v) s += e; return s; } } class Z { public static int Q() { let a = scope List<int>() { 1, 2 }; return X.Sm<List<int>>(a); } } }
namespace T6.B { static class X { public static int Sm<T>(T v) where T : concrete, IEnumerable<int> { int s = 1; for (let e in v) s += e; return s; } } class Z { public static int Q() { let a = scope List<int>() { 1, 2 }; return X.Sm<List<int>>(a); } } } 
namespace T7.A { static class X { public static int Sm<T>(T v) { return 3; } } class Z { public static int Q() { int a = 1; return X.Sm<int>(a); } } }
namespace T7.B { static class X { public static int Sm<T>(T v) { return 4; } } class Z { public static int Q() { int a = 1; return X.Sm<int>(a); } } } 
namespace T8.A { static class X { public static int Sm<T>(T v) { return 3; } } class Z { public static int Q() { let a = scope List<int>(); return X.Sm<List<int>>(a); } } }
namespace T8.B { static class X { public static int Sm<T>(T v) { return 4; } } class Z { public static int Q() { let a = scope List<int>();  return X.Sm<List<int>>(a); } } } 
class Program
{
	public static int Main()
	{
		if (T1.A.Z.Q() * 10 + T1.B.Z.Q() - 12 != 0) return 1;
		if (T2.A.Z.Q() * 10 + T2.B.Z.Q() - 14 != 0) return 2;
		if (T3.A.Z.Q() * 10 + T3.B.Z.Q() - 18 != 0) return 3;
		if (T4.A.Z.Q() * 10 + T4.B.Z.Q() - 12 != 0) return 4;
		if (T5.A.Z.Q() * 10 + T5.B.Z.Q() - 12 != 0) return 5;
		if (T6.A.Z.Q() * 10 + T6.B.Z.Q() - 34 != 0) return 6;
		if (T7.A.Z.Q() * 10 + T7.B.Z.Q() - 34 != 0) return 7;
		if (T8.A.Z.Q() * 10 + T8.B.Z.Q() - 34 != 0) return 8;
		return 0;
	}
}
