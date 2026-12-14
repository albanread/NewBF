// expect: 42
// N43: which of `get` and `get mut` is meant: the second where the value may
// change. A parameter, and `this` of a method without `mut`, may not; what an
// object or a pointer leads to may.
using System;

struct Meter
{
	public int v;
	public int Read { get mut { v++; return v; } get { return v * 100; } }
	public int Plain() => Read;
	public int Own() mut => Read;
	public int Dotted() => this.Read;
	public int Turn() mut => 1;
	public int Turn() => 2;
	public int Both() => Turn() * 10 + this.Turn();
	public int Muts() mut => Turn() * 10 + this.Turn();
}

class Holder { public Meter m; public int Bare() => m.Read; }
struct Inner { public Meter m; public int Still() => m.Read; public int Moves() mut => m.Read; }

class Program
{
	static Meter sM;
	static int Given(Meter m) => m.Read;
	static int Copied(Meter m) { var m; return m.Read; }
	static int ByRef(ref Meter m) => m.Read;

	static int Main()
	{
		int bad = 0;
		void Is(int a, int b) { if (a != b) { Console.WriteLine("{} and no {}", a, b); bad++; } }
		Meter m = .(); m.v = 1;
		Is(Given(m), 100);
		Is(Copied(m), 2);
		Is(m.Plain(), 100); Is(m.Dotted(), 100);
		Is(m.Own(), 2); Is(m.v, 2);
		Is(ByRef(ref m), 3); Is(m.v, 3);
		let still = m;
		Is(still.Read, 300);
		Is(m.Both(), 22); Is(m.Muts(), 11);
		let h = scope Holder(); h.m.v = 1;
		Is(h.m.Read, 2); Is(h.Bare(), 3);
		var i = Inner(); i.m.v = 1;
		Is(i.Still(), 100); Is(i.Moves(), 2); Is(i.m.v, 2);
		let p = &m;
		Is(p.Read, 4); Is((*p).Read, 5); Is(m.v, 5);
		sM.v = 1;
		Is(sM.Read, 2); Is(Program.sM.Read, 3);
		delegate int(Meter) d = scope (x) => x.Read;
		Is(d(m), 500);
		return bad == 0 ? 42 : 1;
	}
}
