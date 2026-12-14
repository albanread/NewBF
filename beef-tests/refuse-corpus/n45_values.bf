// N45: values of one kind where another is wanted. Each compiled, and gave an
// address, a zero or another overload.
using System;
using System.Collections;

delegate int D0();
delegate void DV();
function int F0();
function int F1(int a);
enum Mode { case A = 3; case B = 4; }
enum Other { case C; case D; }
interface IFace { int Get(); }
class Obj : IFace { public int mV = 9; public int Get() => mV; public int Add(int a) => mV + a; }
class Zed { }
struct Pt { public int mX, mY; public this(int x, int y) { mX = x; mY = y; } }

class Program
{
	static int gN = 5;
	static float gF = 2.5f;
	static int[] gA = null;
	static Obj gO = null;
	static D0 gD0 = null;
	static F0 gF0 = => M0;
	static int M0() => 41;
	static int M1(int a) => a;

	static void Num(int n) { }
	static void Flag(bool b) { }
	static void One(D0 d) { }
	static void One(Zed z) { }
	static void Many(bool b) { }
	static void Many(Zed z) { }
	static void Sized(int[3] v) { }
	static void Sized(Zed v) { }
	static void Pair((int, int) p) { }
	static void Pair(Zed v) { }
	static void Text(String s) { }
	static void Text(Zed z) { }
	static void Kind(Type t) { }
	static void Kind(Zed z) { }
	static void Two(int a) { }
	static void Two(float a) { }
	static void Nil(int? a) { }
	static void Nil(Zed z) { }
	static mixin Give(int a) { a }
	static int? gNi = 4;

	static void Methods()
	{
		int a = => M0; // refuse: is a method, and cannot be a `int`
		Object b = => M0; // refuse: is a method, and cannot be a `Object`
		void* c = scope () => 7; // refuse: a lambda cannot be a `void*`
		int? d = => M0; // refuse: is a method, and cannot be a `int?`
		int[] e = scope => M0; // refuse: a lambda cannot be a `int[]`
		F1 f = => gO.Add; // refuse: has no place for the object
		One(=> M1); // refuse: no `One` takes
		Many(=> M0); // refuse: no `Many` takes
	}

	static void Functions()
	{
		int[] a = gF0; // refuse: cannot convert
		Span<int> b = gD0; // refuse: cannot convert
		D0 c = gF0; // refuse: cannot convert
		void* d = gD0; // refuse: cannot convert
		DV e = gD0; // refuse: cannot convert
		Type f = gF0; // refuse: cannot convert
	}

	static void Cases()
	{
		Mode a = .C; // refuse: has no case `C`
		int b = .C; // refuse: `int` has no `.C`
		bool c = .D; // refuse: `bool` has no `.D`
		Pt d = .A; // refuse: has no static member `A`
		String e = .A; // refuse: has no static member `A`
		D0 f = .(); // refuse: `.()` cannot make a
	}

	static void Refs()
	{
		float a = ref gN; // refuse: a `ref` is wanted only where
		int b = ref gN; // refuse: a `ref` is wanted only where
		Object c = ref gN; // refuse: a `ref` is wanted only where
		Num(ref gN); // refuse: by value here, not by `ref`
		ref int d = ref gN;
		let e = ref gN;
		d = e;
	}

	static void Casts()
	{
		bool a = (.)gN; // refuse: cannot cast `int` to `bool`
		String b = (.)gN; // refuse: cannot cast `int` to `String`
		int[] c = (.)gN; // refuse: cannot cast `int` to `int[]`
		Flag((.)gN); // refuse: cannot cast `int` to `bool`
		Many((.)gN); // refuse: no `Many` takes
		Two((.)gN); // refuse: ambiguous: `(.)` may mean a `int` or a `float`
	}

	static void Boxes()
	{
		bool a = new box gN; // refuse: cannot convert `Object` to `bool`
		int* b = new box gN; // refuse: cannot convert `Object` to `int*`
		IFace c = &gO; // refuse: cannot convert
		Many(new box gN); // refuse: no `Many` takes
	}

	static void Overloads()
	{
		Sized(gA); // refuse: no `Sized` takes
		Sized("abc"); // refuse: no `Sized` takes
		Sized((1, 2)); // refuse: no `Sized` takes
		Sized(gD0); // refuse: no `Sized` takes
		Pair((1, "ab")); // refuse: no `Pair` takes
		Text(new .(1, 2)); // refuse: no `String` takes (int, int)
		Kind(Obj); // refuse: `Obj` is a type, and a value is wanted here
		Kind((.)gF); // refuse: no `Kind` takes
		Nil(null); // refuse: ambiguous: `null` may be a `int?` or a `Zed` here
		int* p = scope int(3); // refuse: `int` takes no arguments here
	}

	// What is boxed for a method is gone with it.
	static Object Gives1() { return Give!(5); } // refuse: boxed for this method only
	static Object Gives2() => gNi; // refuse: boxed for this method only
	static Object Gives3() => new box gNi.Value;
}
