// N45: a side of `?:` and of `??` that is not what is wanted, and what `??=`
// is given. Each compiled, and gave a number or an address.
using System;

enum Mode { case A = 3; case B = 4; }
class Obj { public int mV = 9; }
class Zed { }

class Program
{
	static bool gYes = true;
	static int gN = 5;
	static int? gNi = 4;
	static void* gVp = null;
	static Obj gO = null;
	static Object gAny = null;

	static int Sum(params int[] all) => all.Count;
	static void Opt(int[3] v = (1, 2)) { } // refuse: too few elements

	static void Choices()
	{
		int a = gYes ? gNi : default; // refuse: cannot convert `int?` to `int`
		int b = gYes ? gVp : default; // refuse: cannot convert `void*` to `int`
		char8* c = gYes ? 5 : null; // refuse: cannot convert `int` to `char8*`
		bool d = gYes ? gN : default; // refuse: cannot convert `int` to `bool`
		int e = gYes ? null : 4; // refuse: cannot convert `null` to `int`
	}

	static void Coalesced()
	{
		Obj a = gO ?? gAny; // refuse: cannot convert `Object` to `Obj`
		int b = gN ?? 4; // refuse: which is never null
		gN ??= 4; // refuse: `??=` cannot follow a `int`
		gO ??= gAny; // refuse: cannot convert `Object` to `Obj`
		gO ??= scope Zed(); // refuse: cannot convert `Zed` to `Obj`
		gNi ??= "four"; // refuse: cannot convert `String` to `int?`
	}

	static void Others()
	{
		Sum(scope () => 7, 2); // refuse: a lambda cannot be a `int`
		Sum(1, (.)gO); // refuse: cannot cast `Obj` to `int`
		int? a = scope .(); // refuse: `.` cannot be made here
		int b = Obj; // refuse: `Obj` is a type, and a value is wanted here
		bool? c = (.)gN; // refuse: cannot cast `int` to `bool?`
		int[3] d = (1, 2, 3, 4); // refuse: too many elements
	}

	static mixin Give(var v) { v }
	static int M0() => 41;
	static int P => M0; // refuse: has no field or property `M0`, but a method

	static void Operands()
	{
		int[] a = scope .(7, 8, 9);
		String s = scope .("ab");
		int n = a[gNi]; // refuse: cannot convert `int?` to `int`
		n = a[=> M0]; // refuse: is a method, and cannot be a `int`
		n = a[.A]; // refuse: `int` has no `.A`
		n = n + null; // refuse: no `+` takes `int` and `null`
		n = n + => M0; // refuse: is a method, and `+` takes values
		if (n == null) return; // refuse: no `==` takes `int` and `null`
		if (n == gVp) return; // refuse: no `==` takes `int` and `void*`
		switch (n)
		{
		case null: // refuse: cannot convert `null` to `int`
		case a: // refuse: cannot convert `int[]` to `int`
		default:
		}
		s.Append(=> M0); // refuse: is a method, and no `String` takes one
		s.Append(scope () => 1); // refuse: this is a lambda, and no `String` takes one
		int v = Give!(=> M0); // refuse: a method has no type of its own for a `var`
		Console.WriteLine(=> M0); // refuse: is a method, and no `Console` takes one
	}
}
