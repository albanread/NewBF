// expect: 0
// N40: a generic call on a name that a pattern, a `for` or a tuple taken apart declares.
using System;
using System.Collections;
class G { int mN = 4; public T As<T>() where T : var => (T)mN; public T Id<T>(T v) => v; }
class Program
{
	static (G, int) Two(G g) => (g, 1);
	static int Main()
	{
		Result<Variant> r = Variant.Create(5);
		if (r case .Ok(let v)) { if (v.Get<int>() != 5) return 1; } else return 2;
		switch (r) { case .Ok(let w): if (w.Get<int>() != 5) return 3; case .Err: return 4; }
		let g = scope G();
		let l = scope List<G>() { g };
		for (let e in l) if (e.As<int32>() != 4 || e.Id("a") != "a") return 5;
		var (h, n) = Two(g);
		if (h.As<float>() != 4 || n != 1) return 6;
		(let a, let b) = Two(g);
		if (a.As<int64>() + b != 5) return 7;
		let d = scope Dictionary<String, G>() { ("x", g) };
		for (let (k, val) in d) if (val.As<int>() != k.Length + 3) return 8;
		for (let kv in d) if (kv.value.As<int>() != 4) return 9;
		if (d.TryGetValue("x", let got)) { if (got.As<int>() != 4) return 10; } else return 11;
		Object o = g;
		if (let q = o as G) if (q.As<int>() != 4) return 12;
		return 0;
	}
}
