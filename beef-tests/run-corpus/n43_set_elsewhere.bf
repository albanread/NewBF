// expect: 42
// N43: a property whose `set` is not `mut` changes what the struct refers
// to, so it may be set on a struct that a property or a method returns.
class Store { public int mN; }

struct Handle
{
	Store mStore;
	public this(Store s) { mStore = s; }
	public int N
	{
		get => mStore.mN;
		set { mStore.mN = value; }
	}
}

class Owner
{
	Store mStore = new Store() ~ delete _;
	public Handle this[int i] => .(mStore);
	public Handle First => .(mStore);
	public Handle Find() => .(mStore);
}

class Program
{
	static int Main()
	{
		let o = scope Owner();
		bool ok = true;
		o[0].N = 5;
		ok &= o.First.N == 5;
		o.First.N += 2;
		o.Find().N++;
		let h = o[1];
		h.N *= 2;
		return ok && o[0].N == 16 ? 42 : o[0].N;
	}
}
