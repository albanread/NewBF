// N45: no slot of a class holds a method for each type, so a generic method is
// not virtual (through an interface such a one stopped the program).
using System;

interface IShow { int Show<T>(T v); }

class A : IShow
{
	public virtual int Show<T>(T v) => 1; // refuse: `Show` is generic, so it cannot be `virtual`
}

abstract class B
{
	public abstract int Two<T>(T v); // refuse: `Two` is generic, so it cannot be `abstract`
}

class Program
{
	static int Main()
	{
		IShow s = scope A();
		return s.Show(3);
	}
}
