// expect: 0
// N35: a static property by its bare name, and lambdas in accessors and
// expression bodies.
using System;
class Program {
	static int sV;
	static int sR = 10;
	static int R { get => sR; set { sR = value; } }
	class Inner { public static int Get() { return R; } }
	static int Ap(delegate int(int) f, int x) { return f(x); }
	static int E(int k) => Ap(scope [&] (x) => x + k, 3);
	static int P { get { int q = 4; return Ap(scope [&] (x) => x * q, 3); } set { Ap(scope [&] (x) => { sV = value + x; return 0; }, 1); } }
	static int Q => Ap(scope (x) => x * 2, 3);
	static int sF = Ap(scope (x) => x * 10, 3);
	public static int32 Main() { P = 50; if (P != 12) return 1; if (sV != 51) return 2; if (E(2) != 5) return 3; if (Q != 6) return 4; if (sF != 30) return 5;
		R += 4; if (R != 14) return 6; Program.R *= 2; if (sR != 28) return 7; R++; if (Inner.Get() != 29) return 8;
		return 0; }
}
