// N43: numbers with a suffix that do not fit, or are written with a small `l`.
using System;

class Program
{
	static int Main()
	{
		uint64 a = 0x1_0000_0000U; // refuse: the value `0x1_0000_0000U` does not fit in 32 bits, which is what `U` takes: write `UL`
		int64 b = 5l; // refuse: `5l` is written with a large `L`: `5L`
		uint8 c = 300U; // refuse: the value 300 does not fit in `uint8`
		uint64 d = 99999999999999999999UL; // refuse: the value `99999999999999999999UL` does not fit in 64 bits
		return 42;
	}
}
