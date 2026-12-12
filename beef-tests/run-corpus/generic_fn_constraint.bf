// expect: 101
// N35: `=> M` takes the overload the `where` clause's delegate names.
using System;
class Program {
	static int FuncA(int a) { return a * 100; }
	static float FuncA(float a) { return a + 0.5f; }
	static float F<T>(T func, float v) where T : delegate float(float a) { return func(v); }
	static int I<T>(T func, int v) where T : delegate int(int a) { return func(v); }
	public static int32 Main() {
		if (F(scope => FuncA, 1.0f) != 1.5f) return 1;
		if (F(=> FuncA, 2.0f) != 2.5f) return 2;
		return (.)(I(=> FuncA, 1) + 1);
	}
}
