// N39: what cannot be changed: a `let`, a constant, a parameter, a `readonly`
// field, a property without `set`, a struct's fields in a method that is not
// `mut`.
using System;

struct Point {
	public int x;
	public int y;
	public int Sum { get { return x + y; } }
	public void Move() { x = 4; } // refuse: not `mut`
	public void Shift() mut { x = 5; y++; }
	public void Both() { Shift(); this.y = 2; } // refuse: not `mut`
}
class Config {
	public const int cMax = 10;
	public readonly int mSize = 1;
	public static readonly int sAll = 3;
	public int Auto { get; }
	public int Half { get; private set; }
	public int Work { get { return mSize; } }
	public this() { mSize = 2; Auto = 3; }
	public void Grow() { mSize = 9; } // refuse: readonly
	public void Fill() { Half = 2; Auto = 4; } // refuse: no `set`
}
class Program {
	static void Add(int n, ref int total, out int last) {
		n = 5; // refuse: parameter `n`
		n++; // refuse: parameter `n`
		total += n;
		last = n;
	}
	static void Own(int n) { var n; n = 5; n++; }
	static void Give(Point p) { p.x = 3; } // refuse: parameter `p`
	static void Obj(Config c) { c.Half = 3; } // refuse: private
	static void Fill(int[] a) { a[0] = 1; }

	public static int32 Main() {
		let a = 1;
		a = 2; // refuse: `a`
		a++; // refuse: `a`
		const int k = 4;
		k += 1; // refuse: `k`
		let p = Point();
		p.x = 2; // refuse: `p`
		p.Shift(); // refuse: `p`
		let c = scope Config();
		c.mSize = 3; // refuse: readonly
		Config.cMax = 3; // refuse: const
		Config.sAll = 3; // refuse: readonly
		c.Auto = 2; // refuse: no `set`
		let arr = scope int[2];
		arr[0] = 4;
		for (let i in 0..<3) {
			i = 2; // refuse: `i`
		}
		for (let v in arr) { v++; } // refuse: `v`
		Point q = .();
		q.x = 1;
		q.Shift();
		int t = 0;
		Add(1, ref t, var last);
		Add(1, ref a, out last); // refuse: `a`
		Result<int> r = 3;
		if (r case .Ok(let v)) { v = 3; } // refuse: `v`
		if (r case .Ok(var w)) { w = 3; }
		return 0;
	}
}
