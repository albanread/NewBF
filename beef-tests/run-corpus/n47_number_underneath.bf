// expect: 163
// N47: a cast of a struct made of a number to that number, or back, calls no operator of its own; a conversion without a cast does.
using System;
struct K : uint64 {
	public static T operator implicit<T>(Self self) where T : operator explicit uint64 { return (.)(uint64)self; }
}
struct I : int32 {
	public static int32 operator implicit(Self self) { return (int32)self + 100; }
}
struct J : int32 {
	public static Self operator implicit(int32 v) { return (.)(v + 100); }
}
class Program {
	public static int32 Main() {
		K k = (.)23;
		uint64 a = k;
		int32 b = k;
		I i = (.)7;
		int32 c = i;
		int32 d = (int32)i;
		J j = 5;
		J n = (J)5;
		return (int32)a + b + c + d + ((int32)j - 100 == 5 ? 1 : 0) + ((int32)n == 5 ? 2 : 0);
	}
}
