// expect: 42
// N43: an object is shown as its own class shows it, or by its own class's
// name, whatever the type of the variable that it is in.
using System;
using System.Collections;

interface IShape { int Sides(); }
abstract class Node { public abstract int Value { get; } }

class Number : Node
{
	public override int Value => 1;
	public override void ToString(String s) => s.Append("number");
}
class Other : Node { public override int Value => 2; }
class Bigger : Number { }

class Square : IShape
{
	public int Sides() => 4;
	public override void ToString(String s) { s.Append("square "); base.ToString(s); }
}
class Circle : IShape { public int Sides() => 0; }
struct Corner : IShape
{
	public int mN = 3;
	public this() {}
	public int Sides() => mN;
	public override void ToString(String s) => s.AppendF("corner {}", mN);
}
class Rounded : Square { }
class Box<T> { }
class Full<T> : Box<T> { public override void ToString(String s) => s.Append("full"); }

class Program
{
	static int Main()
	{
		let all = scope String();
		for (Node n in scope Node[](scope Number(), scope Other(), scope Bigger(), null))
		{
			all.AppendF("{},", n);
			if (n != null) { n.ToString(all); all.Append(';'); }
		}
		Corner c = .();
		IShape boxed = c;
		for (IShape x in scope IShape[](scope Square(), scope Circle(), boxed, scope Rounded()))
			all.AppendF("{} {};", x, x.Sides());
		Box<int> b = scope Full<int>();
		all.AppendF("{} {}", b, scope Box<int>());
		Console.WriteLine(all);
		Node n = scope Number();
		Console.WriteLine(n);
		Console.WriteLine($"{n} {n.ToString(.. scope .())}");
		return all == "number,number;Other,Other;number,number;null,square Square 4;Circle 0;corner 3 3;square Rounded 4;full Box<int>" ? 42 : 1;
	}
}
