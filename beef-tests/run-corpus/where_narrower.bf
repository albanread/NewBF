// expect: 42
// N41: of methods that differ only in their `where` clauses the one that asks
// for more is meant, also where one asks for nothing, or where the one's
// interface has the other's; and a type's own method goes before an extension
// method for any type.
using System;
using System.Collections;

interface INamed { void GetName(String s); }
interface IAged { int Age { get; } }
interface ITitled : INamed { }

class Person : INamed, IAged
{
	public void GetName(String s) { s.Append("Ann"); }
	public int Age { get { return 30; } }
}
class Town : INamed { public void GetName(String s) { s.Append("Ely"); } }
class Book : ITitled { public void GetName(String s) { s.Append("Emma"); } }

class Holder<T>
{
	public T mValue;
	public int Rank() { return 1; }
	public int With<U>(U other) { return 2; }
}

static
{
	public static int Rank<T>(this T self) { return 10; }
	public static int With<T, U>(this T self, U other) { return 20; }
	public static int Alone<T>(this T self) { return 30; }
}

class Program
{
	static void Say<T>(String o, T v) { o.AppendF("<{}>", v); }
	static void Say<T>(String o, T v) where T : INamed { o.Append("["); v.GetName(o); o.Append("]"); }
	static void Say<T>(String o, T v) where T : INamed, IAged { v.GetName(o); o.AppendF(" {}", v.Age); }

	static int Kind<T>(T v) where T : INamed { return 1; }
	static int Kind<T>(T v) where T : ITitled { return 2; }

	static int In<T>(List<T> l) where T : INamed, IAged { return 2; }
	static int In<T>(List<T> l) where T : INamed { return 1; }

	public static int32 Main()
	{
		int bad = 0;
		let ann = scope Person();
		let ely = scope Town();
		let emma = scope Book();
		String o = scope .();
		Say(o, ann);
		Say(o, ely);
		Say(o, 5);
		Say(o, emma);
		if (o != "Ann 30[Ely]<5>[Emma]") bad++;
		if (Kind(ely) != 1 || Kind(emma) != 2) bad++;
		if (In(scope List<Person>()) != 2 || In(scope List<Town>()) != 1) bad++;

		let h = scope Holder<int>();
		if (h.Rank() != 1 || h.With(1) != 2 || h.With("a") != 2) bad++;
		if (h.Alone() != 30 || 5.Rank() != 10 || ann.Rank() != 10 || ann.With(3) != 20) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
