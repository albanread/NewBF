using System;
using System.IO;

// N40: what `new` makes must be a type, and one that NewBF has.
class Program
{
	static int Main()
	{
		let a = scope Nothing(); // refuse: the type `Nothing` does not exist
		let m = scope BufferedFileStream(); // refuse: NewBF's corlib has no `BufferedFileStream` yet
		int* q = new int[3]*(7, 8, 9); // refuse: cannot be given its elements here
		return *q;
	}
}
