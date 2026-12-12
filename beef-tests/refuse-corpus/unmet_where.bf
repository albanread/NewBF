using System;

// N40: a type argument that a `where` clause does not allow, also where it is
// the type parameter of the method or the type around.
interface IShape { int Area(); }
interface ISquare : IShape { }
class Holder<T> where T : IShape { public T mV; }
class Wide<T> : Holder<T> where T : ISquare { }
class Program
{
	static int Area<T>(T t) where T : IShape => t.Area();
	static int Twice<T>(T t) where T : ISquare => Area(t) * 2;
	static int Any<T>(T t)
	{
		let h = scope Holder<T>(); // refuse: `Holder` wants `T : IShape`, which `T` need not be here; write `where T : IShape`
		return Area(t); // refuse: `Area` wants `T : IShape`, which `T` need not be here; write `where T : IShape`
	}
	static int Main()
	{
		Holder<int> h = null; // refuse: `Holder` wants `T : IShape`, which `int` is not
		return Area(1); // refuse: `Area` wants `T : IShape`, which `int` is not
	}
}
