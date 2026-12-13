// expect: 0
// N36: an `in` parameter is the caller's variable (its address reads and
// writes it), for an `int` as for a struct; a large struct goes by reference
// unless the method asks for the C convention; a small one is copied.
// Arguments with no place of their own get one, also in a loop.
using System;
class Program {
	struct Small { public int mA; public int mB; public this(int a, int b) { mA = a; mB = b; } public int Sum => mA + mB; }
	struct Big { public int32[8] mData; public int Total(int n) { int t = n; for (let d in mData) { t += d; } return t; } }
	struct Empty { }
	interface IAdd { int Add(in Small s); }
	class Adder : IAdd {
		public int mN;
		public this(in Small s) { mN = s.Sum; }
		public int Add(in Small s) => mN + s.mA;
		public virtual int Virt(in int a) => a + mN;
		public int Generic<T>(in T t, int n) { T* p = (T*)&t; return (int)(void*)p == 0 ? -1 : n; }
	}
	class Sub : Adder { public this() : base(Small(1, 2)) { } public override int Virt(in int a) => a * 10; }

	static void InInt(in int a) { int* p = &a; *p = 234; }
	static void InSmall(in Small s) { Small* p = &s; p.mA += 1000; }
	static void Through(in Small s) { InSmall(s); }
	static void Copy(Small s) { Small* p = &s; p.mA += 1000; }
	static void ByRef(Big b) { var p = &b; p.mData[0] += 100; }
	[CallingConvention(.Cdecl)]
	static void ByVal(Big b) { var p = &b; p.mData[0] += 100; }
	static int Read(in Small s, in int8 k, in char8* text, in Empty e, in String str) => s.Sum + k + (int)text[0] + str.Length;
	static int Wide(in int n) => n + 1;

	public static int32 Main() {
		int32 bad = 0;
		int b = 123;
		InInt(b);
		if (b != 234) { bad |= 1; }
		Small s = .(400, 401);
		Copy(s);
		if (s.mA != 400) { bad |= 2; }
		InSmall(s);
		if (s.mA != 1400) { bad |= 4; }
		Through(s);
		if (s.mA != 2400) { bad |= 4; }
		Big big = .();
		big.mData[0] = 123;
		ByRef(big);
		if (big.mData[0] != 223) { bad |= 8; }
		ByVal(big);
		if (big.mData[0] != 223) { bad |= 16; }

		Empty e = .();
		if (Read(.(1, 2), 3, "A", e, scope String("four")) != 1 + 2 + 3 + 65 + 4) { bad |= 32; }
		int8 small = 5;
		if (Wide(small) != 6 || Wide(b + 1) != 236) { bad |= 64; }
		int sum = 0;
		for (int i < 200000) { sum += Read(.(i, 1), 1, "A", .(), "x") - 68; }
		if (sum != 200000 * 99999 + 100000) { bad |= 128; }

		Adder a = scope Adder(s);
		if (a.mN != 2801) { bad |= 256; }
		IAdd ia = a;
		if (ia.Add(s) != 5201 || a.Add(.(1, 0)) != 2802) { bad |= 512; }
		Adder v = scope Sub();
		if (v.Virt(7) != 70 || a.Virt(b) != 3035) { bad |= 1024; }
		if (a.Generic(s, 3) != 3 || a.Generic<int8>(4, 5) != 5) { bad |= 2048; }
		function int(int n) f = => Wide;
		delegate int(int n) d = scope => Wide;
		if (f(8) != 9 || d(9) != 10) { bad |= 4096; }
		Small[2] arr = .(.(1, 1), .(2, 2));
		InSmall(arr[1]);
		if (arr[1].mA != 1002 || arr[0].mA != 1) { bad |= 8192; }
		int32 Local(in Small t) { Small* p = &t; p.mB = 7; return 1; }
		if (Local(s) != 1 || s.mB != 7) { bad |= 16384; }
		return bad;
	}
}
