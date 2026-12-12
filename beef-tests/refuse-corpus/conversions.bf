// refused: what upstream wants a cast for, or refuses outright.
using System;
using System.Collections;

class Animal { public int mBones = 3; }
class Dog : Animal { }
struct S { public int x; }
enum Colour { Red, Green }
interface IThing { int Get(); }

class Program {
	static int sN;
	int mN;
	static void Order(int n) { }
	static void Take(int32 n) { }
	static int Give(String s) { return s; } // refuse: String
	static int Give2(Object o) => o; // refuse: Object
	static bool Flag() => 1; // refuse: bool

	public static int32 Main() {
		Order("3"); // refuse: int
		String s = scope String("x");
		Order(s); // refuse: int
		int a = s; // refuse: int
		a = s; // refuse: int
		a = "lit"; // refuse: int
		sN = s; // refuse: int
		Object o = s;
		a = o; // refuse: int
		Dog d = scope Dog();
		Take(d); // refuse: int32
		List<int> l = scope .();
		l.Add(s); // refuse: int
		int[] arr = scope int[2];
		arr[0] = s; // refuse: int
		a = arr; // refuse: int
		if (1) { } // refuse: bool
		bool b = 1; // refuse: bool
		b = a; // refuse: bool
		while (a) { break; } // refuse: bool
		int n = b; // refuse: int
		n = true; // refuse: int
		s += 4; // refuse: String
		int* p = &a;
		a = p; // refuse: int
		float* f = p; // refuse: float
		p = 4; // refuse: int*
		Animal an = d;
		Dog d2 = an; // refuse: Dog
		d2 = an; // refuse: Dog
		Dog d3 = o; // refuse: Dog
		Colour c = 1; // refuse: Colour
		a = Colour.Red; // refuse: int
		a = c; // refuse: int
		S st = 4; // refuse: S
		a = st; // refuse: int
		if (!a) { } // refuse: bool
		if (a && b) { } // refuse: bool
		if (s) { } // refuse: bool
		int32 i32 = a; // refuse: int32
		uint8 u8 = i32; // refuse: uint8
		uint32 u32 = i32; // refuse: uint32
		char8 ch = 65; // refuse: char8
		a = ch; // refuse: int

		return 0;
	}
}
