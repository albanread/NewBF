// expect: 0
// N17: local functions in methods of generic types and in generic methods
// are emitted per type binding (LocalFunctions.bf ClassA<T>.Get<T2>), so
// `sizeof(T)` in their bodies is the bound type's size.
using System;
class Box<T> {
	public T mV;
	public int Get<T2>() {
		int LocalA() { return 123; }
		int LocalB<T3>(T3 val) { return 234 + sizeof(T3); }
		int LocalC() { return sizeof(T) * 10 + sizeof(T2); }
		return LocalA() + LocalB(1.2f) + LocalC();
	}
	public int Size() {
		int k = 1;
		int Inner() { return sizeof(T) + k; }
		return Inner();
	}
}
class Program {
	static int Gen<T>(T x) {
		int L() { return sizeof(T); }
		return L();
	}
	public static int32 Main() {
		int32 bad = 0;
		Box<int> b = scope .();
		if (b.Get<int16>() != 123 + 238 + 82) { bad |= 1; }
		Box<int8> c = scope .();
		if (c.Get<int32>() != 123 + 238 + 14) { bad |= 2; }
		if (b.Size() != 9 || c.Size() != 2) { bad |= 4; }
		if (Gen(1.0) != 8 || Gen((int16)1) != 2) { bad |= 8; }
		return bad;
	}
}
