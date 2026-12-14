// expect: 0
// N44: what is worked out of an `int32` or a `uint8` and a whole number, where
// a `double` is wanted, is worked out in that small type, as upstream; where
// an `int` is wanted it is worked out as an `int`.
using System;
using System.Collections;

class Program {
	const uint16 cU16 = 65535;
	const uint32 cM = 0x811C9DC5;
	static double Arrow(int32 i) => i * 2;
	static double Back(int32 i) { return i * 2; }
	static double Give(double d) => d;
	static T Same<T>(T t) => t;
	static mixin Block(int n) { let t = n + 1; t }

	static int Main() {
		int32 i = 2000000000;
		double w = -294967296;
		double d = i * 2;
		if (d != w) return 1;
		d = 0;
		d = i * 2;
		if (d != w || (double)(i * 2) != w || Give(i * 2) != w) return 2;
		if (Arrow(i) != w || Back(i) != w) return 3;
		d = 0;
		d += i * 2;
		if (d != w || 0.5 * (i * 2) != -147483648) return 4;
		double[] a = scope .(i * 2,);
		let l = scope List<double>();
		l.Add(i * 2);
		if (a[0] != w || l[0] != w) return 5;
		d = i > 0 ? i * 2 : 1.0;
		if (d != w) return 6;
		uint8 b = 200;
		d = b + 100;
		if (d != 44 || Same<double>(b + 100) != 44) return 7;
		int n = i * 2, k = b + 100;
		if (n != 4000000000 || k != 300) return 8;
		let x = -(i * 2);
		if (x != 294967296) return 9;
		if (scope $"{(i * 2).ToString(.. scope .())}" != "-294967296") return 10;

		int c = cU16 + 1;
		int64 e = int32.MaxValue + 1L;
		if (c != 65536 || e != 2147483648 || (int)cU16 + 1 != 65536) return 11;
		if ((int32.MaxValue &+ 1) != int32.MinValue || cM &* 16777619 != 84696351) return 12;
		uint32 t = 1 << 31;
		if (t != 2147483648 || Block!(3) != 4) return 13;

		// Signs: what has room for both, or is told to be.
		uint32 u = 5;
		int32 s = -7;
		uint64 big = 5;
		int both = u + s;
		double far = big + s * 1.0;
		if (both != -2 || far != -2 || big + 7 != 12 || (int)big + s != -2 || u << s + 8 != 10) return 14;
		uint8 p = 5, q = 7;
		let less = p - q;
		let neg = -p;
		if (less != -2 || sizeof(decltype(less)) != 2 || neg != -5 || sizeof(decltype(neg)) != 2) return 15;
		const int32 cM = int32.MaxValue;
		int r = cM &* 2, v = cM * 2;
		if (r != -2 || v != 4294967294) return 16;
		char8 ch = 'a';
		ch += 2;
		if (s + 9 + ch != 'e' || ch == 99 == false || ch - 'a' != 2) return 17;
		return 0;
	}
}
