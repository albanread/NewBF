// expect: 42
// N43: `default` and `.(…)` given to a method of an interface, and generic
// types inside another class, made by their path.
using System;
using System.Collections;

struct Size : this(int mW, int mH)
{
	public static Size operator+(Size a, Size b) => .(a.mW + b.mW, a.mH + b.mH);
}
class Win
{
	public Size Span { get; set; } = .(1, 2);
	public Size this[int i] { get => Span; set { Span = value; } }
}
interface IPanel<T> { void Put(T v); int Two(T a, T b); }
interface IView { int Area(Size s, int more = 1); int Take(Size? s); int Sum(params int[] n); }

class Cell : IPanel<int>, IPanel<String>
{
	public int mLast = 9;
	public String mText = "t";
	public void Put(int v) { mLast = v; }
	public void Put(String v) { mText = v; }
	public int Two(int a, int b) => a - b;
	public int Two(String a, String b) => a == null ? 1 : 2;
}
class View : IView
{
	public int Area(Size s, int more) => s.mW * s.mH + more;
	public int Take(Size? s) => s.HasValue ? s.Value.mW : -1;
	public int Sum(params int[] n) { int t = 0; for (let x in n) t += x; return t; }
}

interface ISized { int Height => 12; int Twice(int k = 1) => Height * 2 + k; }
class Tall : ISized { }
struct Low : ISized { public int mX; public int Height => 5; }

class Outer
{
	public class Pod<T> { public T mZ; public T Get() => mZ; public static int sN = 3; }
	public struct Bit<T> { public T mY; }
	public class List<T> { public int mQ = 4; }
}

class Program
{
	static void Clear<T>(IPanel<T> p) { p.Put(default); }

	static int High<T>(T t) where T : ISized => t.Height + t.Twice(default);

	static int Main()
	{
		let cell = scope Cell();
		IPanel<int> pi = cell;
		IPanel<String> ps = cell;
		if (pi.Two(default, 1) != -1 || ps.Two(default, "a") != 1 || ps.Two("a", default) != 2) return 1;
		Clear<int>(cell);
		Clear<String>(cell);
		if (cell.mLast != 0 || cell.mText != null) return 2;

		IView v = scope View();
		if (v.Area(.(3, 4)) != 13 || v.Area(.(3, 4), 0) != 12 || v.Area(default) != 1) return 3;
		if (v.Take(default) != -1 || v.Take(Size(6, 1)) != 6) return 4;

		let pod = scope Outer.Pod<int>();
		pod.mZ = 6;
		let pod2 = scope Outer.Pod<StringView>() { mZ = "z" };
		let bit = Outer.Bit<int>() { mY = 5 };
		if (pod.Get() != 6 || pod2.Get() != "z" || bit.mY != 5 || Outer.Pod<int>.sN != 3) return 5;
		let own = scope Outer.List<int>();
		let list = scope List<int>() { 1 };
		if (own.mQ != 4 || list.Count != 1) return 6;
		if (High(scope Tall()) != 36 || High(Low()) != 15) return 7;
		let win = scope Win();
		win.Span += .(2, 3);
		win[0] += .(1, 1);
		if (win.Span.mW != 4 || win.Span.mH != 6) return 8;
		return 42;
	}
}
