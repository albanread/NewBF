// N44: what lowering does not tell apart is refused, and no longer guessed.
using System;

class Two {
	public int this[int8[] a] => 1;
	public int this[int32[] a] => 2; // refuse: NewBF does not tell this indexer from the one at line 5
	public int this[int a] => 3;
}
struct Sum {
	public int mN;
	public static Sum operator+(Sum a, int8* b) => a;
	public static Sum operator+(Sum a, int32* b) => a; // refuse: NewBF does not tell this operator from the one at line 11
	public static Sum operator+(Sum a, Sum b) => a;
}
class Program { static void Main() { } }
