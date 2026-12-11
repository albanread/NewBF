// expect: 42
// N4: `delete` of an interface-typed value runs the object's REAL destructor
// chain (derived first, then base) from its ClassVData, and so does `delete`
// through a base-class reference to a derived object. An implementer with no
// destructor anywhere is just freed. `delete` of a null interface is a no-op.
interface IThing {
	int32 Id();
}
class Tally {
	public static int32 sLog;
}
class BaseThing : IThing {
	public int32 Id() { return 1; }
	public ~this() { Tally.sLog = Tally.sLog * 10 + 2; }
}
class Widget : BaseThing {
	public ~this() { Tally.sLog = Tally.sLog * 10 + 1; }
}
class Plain : IThing {
	public int32 Id() { return 7; }
}
class Program {
	public static int32 Main() {
		IThing a = new Widget();
		delete a;                        // Widget dtor, then BaseThing: 12
		int32 r = Tally.sLog;            // 12
		Tally.sLog = 0;
		BaseThing b = new Widget();
		delete b;                        // through the base reference: 12
		r += Tally.sLog;                 // 24
		Tally.sLog = 0;
		IThing p = new Plain();
		r += p.Id();                     // 31
		delete p;                        // no dtor: freed only
		IThing n = null;
		delete n;                        // no-op
		IThing c = new BaseThing();
		delete c;                        // BaseThing only: 2
		r += Tally.sLog * 5 + 1;         // 31 + 11 = 42
		return r;
	}
}
