// expect: 42
// N43: types named with their namespace, where no `using` has it: `new
// Ns.Box<int>()` was refused, and `a is Ns.Dog` never so. And `is` of values.
using System;
using System.Collections;

namespace Far.Away
{
	enum Colour { Red, Blue }
	enum Payload { case A(int x); case B; }
	interface IWeighs { int Weight { get; } }

	class Animal { public int legs = 4; public static int sMade = 5; public static T Same<T>(T a) => a; }
	class Dog : Animal, IWeighs { public int Weight => 30; }
	class Box<T> : Animal
	{
		public T value;
		public this() {}
		public this(T value) { this.value = value; }
		public static int sBoxes = 3;
		public static T Id(T a) => a;
		public struct Inner { public T q; }
	}
	class Outer { public class In : Animal {} }

	struct Stone : IWeighs
	{
		public int kilos = 4;
		public this() {}
		public this(int kilos) { this.kilos = kilos; }
		public int Weight => kilos;
		public bool Weighs() => this is IWeighs;
	}
	struct Pair<T> { public T a, b; public this(T a, T b) { this.a = a; this.b = b; } }
	delegate int Change(int a);
	static class Extends { public static int Twice(this int a) => a * 2; }
}

class Program
{
	static int sBad;
	static void Is(bool b, int line = Compiler.CallerLineNum)
	{
		if (b) return;
		Console.WriteLine("line {}", line);
		sBad++;
	}

	static Far.Away.Box<int> sBox = new Far.Away.Box<int>(4) ~ delete _;
	static T Make<T>() where T : new, class => new T();
	static bool IsInt<T>(T a) => a is int;
	static bool IsA<T>(Object o) => o is T;

	static int Main()
	{
		Far.Away.Animal a = scope Far.Away.Dog();
		Is(a is Far.Away.Dog && a is Far.Away.IWeighs && !(a is Far.Away.Box<int>));
		Is((a as Far.Away.Dog).Weight == 30);
		if (let w = a as Far.Away.IWeighs) Is(w.Weight == 30); else Is(false);
		a = scope Far.Away.Box<int>(7);
		Is(a is Far.Away.Box<int> && !(a is Far.Away.Box<float>) && !(a is Far.Away.Dog));
		Is((a as Far.Away.Box<int>).value == 7);
		a = scope Far.Away.Outer.In();
		Is(a is Far.Away.Outer.In && (a as Far.Away.Outer.In) != null);

		Is(sBox.value == 4 && Far.Away.Box<int>.sBoxes == 3 && Far.Away.Box<String>.Id("x") == "x");
		Far.Away.Box<String> text;
		text = scope Far.Away.Box<String>("a") { legs = 2 };
		Is(text.value == "a" && text.legs == 2);
		let made = Make<Far.Away.Box<int>>();
		Is(made.legs == 4);
		delete made;
		let both = scope Far.Away.Box<Far.Away.Pair<int>>(.(3, 4));
		Is(both.value.b == 4);
		let pair = Far.Away.Pair<float>(1, 2);
		Is(pair.a + pair.b == 3);
		Far.Away.Box<int>.Inner inner = .() { q = 5 };
		Is(inner.q == 5);
		Is(Far.Away.Animal.sMade == 5 && Far.Away.Animal.Same<int>(4) == 4);

		Far.Away.Payload p = Far.Away.Payload.A(3);
		Is(p case Far.Away.Payload.A(let x) && x == 3);
		let list = scope List<Far.Away.Animal>();
		list.Add(scope Far.Away.Box<int>(3));
		Is(list[0] is Far.Away.Box<int>);
		let stones = scope Dictionary<Far.Away.Colour, Far.Away.Stone>();
		stones[.Red] = .(6);
		Is(stones[Far.Away.Colour.Red].Weight == 6);
		Far.Away.Change twice = scope => Far.Away.Extends.Twice;
		Is(twice(4) == 8);
		Object o = Far.Away.Colour.Blue;
		Is(o is Far.Away.Colour && (Far.Away.Colour)o == .Blue);

		// What is known of a value.
		int n = 4;
		Is(n is int && !(n is int32) && n is Object);
		Far.Away.Colour c = .Red;
		Is(c is Far.Away.Colour && !(c is int));
		Far.Away.Stone s = .();
		Is(s is Far.Away.Stone && s is Far.Away.IWeighs && s.Weighs());
		int? maybe = 4;
		Is(maybe is int?);
		Is(IsInt(4) && !IsInt(c) && !IsInt("a"));
		Is(IsA<int>(4) && IsA<Far.Away.Stone>(s) && IsA<Far.Away.IWeighs>(s) && !IsA<int>(s));
		return sBad == 0 ? 42 : 1;
	}
}
