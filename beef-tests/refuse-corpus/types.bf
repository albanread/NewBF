// N39: interfaces and abstract methods left out, types nobody can make, and
// types that do not exist.
using System;
using System.Collections;

interface INamed { String Name(); int Id { get; } }
interface ISized<T> { T Size(); bool Fits(T n); }
abstract class Animal { public abstract int Legs(); public virtual int Eyes() { return 2; } public abstract int Age { get; } }
class Dog : Animal { public override int Legs() { return 4; } } // refuse: `Animal.Age`
class Cat : Animal { public override int Legs() { return 4; } public override int Age { get { return 1; } } }
abstract class Bird : Animal { public override int Legs() { return 2; } }
class Hen : Bird { } // refuse: `Animal.Age`
class A : INamed { public int Id { get { return 1; } } } // refuse: `INamed.Name()`
class B : INamed { public String Name() { return "b"; } public int Id { get { return 1; } } }
struct C : ISized<int> { public int Size() { return 1; } public bool Fits(String n) { return true; } } // refuse: `ISized<int>.Fits()`
class D : B { }
static class Tools { public static int One() { return 1; } }
class Program {
	static Widget sW; // refuse: `Widget` does not exist
	static void Use(Gadget g) { } // refuse: `Gadget` does not exist
	public static int32 Main() {
		Animal a = new Animal(); // refuse: abstract
		Animal c = scope Cat();
		INamed n = new INamed(); // refuse: interface
		let t = new Tools(); // refuse: static
		Foo f = null; // refuse: `Foo` does not exist
		List<Bar> l = null; // refuse: `Bar` does not exist
		let x = (Baz)c; // refuse: `Baz` does not exist
		let d = scope D();
		return 0;
	}
}
