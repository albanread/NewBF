// expect: 0
// N14: a local function uses the enclosing method's locals by reference,
// also from a local function nested in it, and it may call itself.
using System;
class Program {
	public static int32 Main() {
		int32 bad = 0;
		int a = 1;
		int b = 2;
		void FuncA()
		{
			void FuncB()
			{
				a += 100;
			}
			FuncB();
			b += a;
		}
		FuncA();
		if (a != 101) { bad += 1; }
		if (b != 103) { bad += 2; }
		int total = 0;
		int Sum(int n)
		{
			total += n;
			if (n == 0) { return total; }
			return Sum(n - 1);
		}
		if (Sum(4) != 10) { bad += 4; }
		if (total != 10) { bad += 8; }
		for (int i = 0; i < 3; i++) {
			int Twice() { return i * 2 + a; }
			if (Twice() != i * 2 + 101) { bad += 16; }
		}
		int Plain(int x) { return x + 1; }
		if (Plain(1) != 2) { bad += 32; }
		return bad;
	}
}
