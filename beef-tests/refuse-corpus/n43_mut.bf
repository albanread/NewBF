// N43: what is `mut`, called where nothing may change.
using System;

struct Meter
{
	public int v;
	public int Turn { get mut { return ++v; } }
	public void Inc() mut { v++; }
	public void Bare() { Inc(); }                                        // refuse: `Inc` is `mut`, so it may change `this`
	public void Dotted() { this.Inc(); }                                 // refuse: the method is not `mut`
	public int Reads() => Turn;                                          // refuse: `Turn` is `mut`, so it may change `this`
	public int Also() { return this.Turn; }                              // refuse: the method is not `mut`
	public void Fine() mut { Inc(); this.Inc(); v += Turn; }
}

class Program
{
	static int Given(Meter m) => m.Turn;                                 // refuse: cannot change the parameter `m`
	static int Main()
	{
		let m = Meter();
		return m.Turn;                                                   // refuse: cannot change `m`: it is a `let`
	}
}
