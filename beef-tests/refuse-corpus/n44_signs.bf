// N44: a number with a sign and one without, where neither can hold the other.
using System;

class Program {
	static void Main() {
		uint64 a = 5; int b = -7; uint32 c = 5; int32 d = -7; int8 e = 1; char8 h = 'a';
		let f = a + b; // refuse: no `+` takes `uint64` and `int`
		let g = b & a; // refuse: no `&` takes `int` and `uint64`
		Console.WriteLine(a == b); // refuse: no `==` takes
		if (d < c) return; // refuse: no `<` takes `int32` and `uint32`
		let i = c + d; // refuse: no `+` takes
		let j = (c - e) * 2; // refuse: no `-` takes
		uint k = 3;
		k = k + b; // refuse: no `+` takes `uint` and `int`
		let l = k + -7; // refuse: no `+` takes
		Console.WriteLine(h == d); // refuse: no `==` takes `char8` and `int32`
		Console.WriteLine(h < d); // refuse: no `<` takes
		let m = -a; // refuse: `-` takes no `uint64`
		Console.WriteLine(true == b); // refuse: no `==` takes `bool` and `int`
	}
}
