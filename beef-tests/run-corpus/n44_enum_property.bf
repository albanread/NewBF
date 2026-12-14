// expect: 0
// N44: a property of a plain enum that is set, and arguments by name for a
// generic struct's constructor.
using System;

enum Step
{
	A, B, C, D, E;
	static int sCount = 2;
	public int At { get => Underlying; set mut { this = (Step)value; } }
	public static int Count { get => sCount; set { sCount = value; } }
	public void Go() mut { At = 2; At += 1; Count = 8; }
}

struct Pair<T>
{
	public T mA, mB;
	public this(T a, T b) { mA = a; mB = b; }
}

class Program
{
	static int Main()
	{
		Step s = .A;
		s.At = 1;
		s.At += 1;
		if (s.At++ != 2 || ++s.At != 4 || s != .E) return 1;
		Step[] all = scope .(.A, .C);
		int i = 0;
		all[++i].At += 2;
		if (i != 1 || all[1] != .E || all[0] != .A) return 2;
		Step.Count = 3;
		Step.Count += 3;
		Step.Count++;
		if (Step.Count != 7) return 3;
		s.Go();
		if (s != .D || Step.Count != 8) return 4;
		let p = Pair<int>(b: 1, a: 5);
		return p.mA - p.mB - 4;
	}
}
