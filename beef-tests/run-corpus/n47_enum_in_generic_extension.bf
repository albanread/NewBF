// expect: 7
// N47: an enum with payloads nested in an extension of a generic class.
using System;
class Box<K, V> { public K a; public V b; public bool full; }
extension Box<K, V> {
	public enum R { case Added(K* k, V* v); case Exists(K* k, V* v); }
	public R Put() { if (!full) { full = true; return .Added(&a, &b); } return .Exists(&a, &b); }
}
class Program {
	public static int32 Main() {
		let x = scope Box<String, int>();
		if (x.Put() case .Added(let k, let v)) { *k = "abc"; *v = 4; }
		switch (x.Put()) { case .Added(let k, let v): return 1; case .Exists(let k, let v): return (int32)(*v + (*k).Length); }
	}
}
