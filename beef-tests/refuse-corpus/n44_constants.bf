// N44: a constant of constants must have room in the type they have, and a
// statement ends with its `;`, also before a `}`.
using System;

class Program {
	const uint16 cU16 = 65535;
	const uint8 cA = 200, cB = 100;
	static void Main() {
		let a = cU16 + 1; // refuse: is 65536, which a `uint16` has no room for
		let b = int32.MaxValue + 1L; // refuse: is 2147483648, which a `int32` has no room for
		int c = cA + cB; // refuse: is 300, which a `uint8` has no room for
		let d = int.MaxValue + 1; // refuse: which a `int` has no room for
		Console.WriteLine(int32.MaxValue + 1); // refuse: which a `int32` has no room for
		const uint32 m = 0x811C9DC5;
		let e = m * 16777619; // refuse: which a `uint32` has no room for
		int n = 0;
		{ n = 5 } // refuse: a `;` is missing
		if (n == 5) { n++ } // refuse: a `;` is missing
		{ Console.WriteLine(n) /* more */ } // refuse: a `;` is missing
	}
}
