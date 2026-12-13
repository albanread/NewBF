// guard: a `T?` without a value stops the program where its `Value` is read,
// or where it is cast to a `T`. N41.
using System;

class Program {
	static int? Find(int[] a, int n) {
		for (let i < a.Count) { if (a[i] == n) { return i; } }
		return null;
	}
	public static int32 Main() {
		int[] a = scope .(1, 2);
		Console.WriteLine("{}", Find(a, 2).Value);
		int at = (int)Find(a, 7);
		Console.WriteLine("not reached {}", at);
		return 0;
	}
}
