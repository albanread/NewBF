// expect: 37
// N6: a user-declared generic delegate `delegate T Mapper<T>(T x)`,
// instantiated at int32, double and a class type; a generic class whose
// instance method takes a `Mapper<T>` (instantiated under the monomorph's
// env) and a `Predicate<T>`.
delegate T Mapper<T>(T x);

class Node {
	public int32 mV;
	public this(int32 v) { mV = v; }
}

class Bag<T> {
	public T mItem;
	public this(T item) { mItem = item; }
	public T Map(Mapper<T> f) { return f(mItem); }
	public bool Test(Predicate<T> p) { return p(mItem); }
}

class Program {
	static Node Bump(Node n) { n.mV += 10; return n; }

	public static int32 Main() {
		Mapper<int32> sq = (x) => x * x;
		Mapper<double> half = (x) => x / 2.0;
		Mapper<Node> bump = Program.Bump;
		Node n = new Node(5);
		int32 r = sq(4);                         // 16
		r += (int32)half(6.0);                   // 3 → 19
		r += bump(n).mV;                         // 15 → 34
		Bag<int32> b = new Bag<int32>(3);
		r += b.Map((x) => x - 3);                // 0 → 34
		if (b.Test((x) => x == 3)) r += 3;       // 37
		delete b;
		delete n;
		return r;
	}
}
