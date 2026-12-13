// expect: 42
// N43: what stands after `=>`: the value of a property, the body of a
// constructor or a destructor, the body of a static one. A generic method
// called only there was not found, and the destructor did nothing of what
// follows it (the fields' `~`, the base's).
using System;

static
{
	static int sLog = 0;
	static void Log(int n) { sLog = sLog * 10 + n; }
	static T Same<T>(T v) => v;
	static T Read<T>(ref T v) => v;
}

class Base
{
	public int mQ = 4 ~ Log(2);
	public ~this() => Log(1);
}

class Derived : Base
{
	public int mA = 2 ~ Log(Same(_) + 2);
	public int mB;
	public static int sC = 1;
	static this() => sC = Same((int16)7);

	public this() => mB = mA + mQ;
	public this(int k) : this() => mB += Same(k);
	public ~this() => Log(3);

	public int Prop { get => Same(mB); set => mB = Same((int8)value); }
	public int this[int i] => Same(i) * 2;
	public static int Stat => Read(ref sC);
	public static float Fract => Same(1.5f);
	public mixin Twice(int k) => Same(k) * 2;
	public int Both => Twice!(mA);
}

// `mut` of a property and an indexer with one value.
struct Grid
{
	int[2][3] mCells;
	public ref int this[int r, int c] mut => ref mCells[r][c];
	public ref int First mut => ref mCells[0][0];
	public int Sum { get { int n = 0; for (let r in mCells) for (let c in r) n += c; return n; } }
}

class Program
{
	static int Main()
	{
		int bad = 0;
		void Want(int have, int want, int line = Compiler.CallerLineNum)
		{
			if (have != want) { Console.WriteLine("line {}: {} and not {}", line, have, want); bad++; }
		}
		{
			let d = scope Derived(5);
			Want(d.mB, 11);
			d.Prop = 9;
			Want(d.Prop, 9); Want(d[4], 8); Want(d.Both, 4);
		}
		// Its own, its fields', the base's, the base's fields'.
		Want(sLog, 3412);
		Want(Derived.Stat, 7);
		Want((int)(Derived.Fract * 2), 3);
		Grid g = default;
		g[1, 2] = 5; g[0, 1] += 2; g.First = 3;
		Want(g.Sum, 10);
		return bad == 0 ? 42 : 1;
	}
}
