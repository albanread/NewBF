using System;

// N41: what an extension may declare again.
class A { public int F() { return 0; } }
extension A { public new int F() { return 1; } public int G() { return 1; } }
extension A { public int G(int x) { return 1; }
	public int G() { return 2; } // refuse: two extensions of `A` declare `G` with the same parameters
}
extension String
{
	public new bool IsEmpty { get { return false; } } // refuse: an extension that replaces the corlib's `IsEmpty` is not supported yet
}
class Program { static int Main() { return scope A().F(); } }
