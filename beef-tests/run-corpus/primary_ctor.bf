// expect: 0
// N15: a primary constructor `struct S : this(int a, int b)` declares a
// public field per parameter and a constructor that assigns them; the body
// may declare more members and an initializer block.
using System;
struct StructM : this(int a, int b)
{
	public int c;
	this { c = 100; }
	public int Sum() { return a + b + c; }
}
class Box : this(int32 v);
class Program {
	public static int32 Main() {
		int32 bad = 0;
		StructM sm = .(12, 23);
		if (sm.a != 12 || sm.b != 23) { bad += 1; }
		sm.a += 100;
		if (sm.a != 112) { bad += 2; }
		if (sm.c != 100 || sm.Sum() != 235) { bad += 4; }
		Box b = scope .(7);
		if (b.v != 7) { bad += 8; }
		return bad;
	}
}
