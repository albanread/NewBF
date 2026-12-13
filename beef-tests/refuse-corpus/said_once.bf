// What is wrong is said once, on its line: nothing more comes of it on the
// lines after.
using System;
using System.Collections;

class A
{
	public int mA;
	public void Go() { }
}

class OfNothing : Missing // refuse: the type `Missing` does not exist
{
	public int mB;
}

class Program
{
	static T Id<T>(T a) where T : Nope // refuse: the type `Nope` does not exist
	{
		return a;
	}

	static void Members()
	{
		let a = scope A();
		let b = a.mNope; // refuse: `A` has no member `mNope`
		let c = b + 1;
		Console.WriteLine(c);
		for (let d in b)
			Console.WriteLine(d);
	}

	static void Methods()
	{
		let a = scope A();
		let b = a.Gone(1, 2); // refuse: `A` has no method `Gone`
		if (b case .Ok(let v))
			Console.WriteLine(v);
		b.More();
	}

	static void Corlib()
	{
		let l = scope List<int>();
		l.ForAll(1); // refuse: `List<int>` has no method `ForAll`
	}

	static void Types()
	{
		let f = new Foo(); // refuse: the type `Foo` does not exist
		f.Bar();
		let g = f.Baz().Qux;
		for (let x in g)
			Console.WriteLine(x);
		delete f;
	}

	static void Names()
	{
		int a = 1 + mNothing; // refuse: the name `mNothing` does not exist
		int b = a + 1;
		Console.WriteLine(b);
	}
}
