// expect: 42
// N43: `x.GetType()` of what has no type with it (a struct, a number, a tuple,
// an array) is the type it is declared with; a struct's was rubbish.
using System;
using System.Collections;

struct Pt { public int x; }
class Shape { }
class Square : Shape { }
enum Coin { One, Two }
enum Part { case Of(int n); case None; }

class Program
{
	static String sText = new .() ~ delete _;
	static void Say(Type t) { t.GetName(sText); sText.Append(' '); }
	static void Of<T>(T t) { Say(t.GetType()); }
	static int Next() { sText.Append("next "); return 1; }

	static int Main()
	{
		Pt p = .();
		Coin c = .Two;
		Part n = .None;
		int? q = 3;
		(int a, float b) t = (1, 2);
		int[] l = scope .(1, 2);
		int[3] f = .(1, 2, 3);
		StringView v = "x";
		delegate void() d = scope () => {};
		Say(p.GetType());
		Say(c.GetType());
		Say(n.GetType());
		Say(q.GetType());
		Say(t.GetType());
		Say(l.GetType());
		Say(f.GetType());
		Say(v.GetType());
		Say(d.GetType());
		Console.WriteLine(sText);
		if (sText != "Pt Coin Part int? (int a, float b) int[] int[3] StringView delegate void() ") return 1;

		sText.Clear();
		Say((5).GetType());
		Say('é'.GetType());
		Say((1 + 2).GetType());
		Say(Next().GetType());
		Say(Pt().GetType());
		Console.WriteLine(sText);
		if (sText != "int char16 int next int Pt ") return 2;

		sText.Clear();
		Shape s = scope Square();
		Of(5);
		Of(p);
		Of(c);
		Of(s);
		Of('a');
		Of(l);
		Of("text");
		Of((1, true));
		Console.WriteLine(sText);
		if (sText != "int Pt Coin Square char8 int[] String (int, bool) ") return 3;

		sText.Clear();
		Object o = t;
		Say(o.GetType());
		Say(typeof(List<(int, bool)>));
		Console.WriteLine(sText);
		if (sText != "(int a, float b) List<(int, bool)> ") return 4;
		return p.GetType() == typeof(Pt) && t.GetType() != typeof(Pt) ? 42 : 5;
	}
}
