// expect: 100
// N7: Dictionary hashing through GetHashCode for any key type (int64,
// String, a user struct with its own GetHashCode and ==, a class by
// reference), Keys / Values, and HashSet<T>.
struct Pt : IHashable {
	public int32 x;
	public int32 y;
	public int GetHashCode() { return x * 31 + y; }
	public static bool operator==(Pt a, Pt b) { return a.x == b.x && a.y == b.y; }
}
class Tag { public int32 n; }
class Program {
	public static int32 Main() {
		int32 r = 0;
		let big = scope Dictionary<int64, int32>();
		for (int64 i = 0; i < 100; i++) { big[i * 1000000007] = (int32)i; }
		if (big.Count != 100 || big[42 * 1000000007] != 42) { return -1; }
		int64 ks = 0;
		for (let k in big.Keys) { ks += k / 1000000007; }
		int32 vs = 0;
		for (let v in big.Values) { vs += v; }
		if (ks != 4950 || vs != 4950) { return -2; }
		r += 10;

		let grid = scope Dictionary<Pt, int32>();
		Pt a = .(); a.x = 1; a.y = 2;
		Pt b = .(); b.x = 2; b.y = 1;
		grid[a] = 5;
		grid[b] = 7;
		Pt a2 = .(); a2.x = 1; a2.y = 2;
		int32 got = 0;
		if (!grid.TryGetValue(a2, out got) || got != 5) { return -3; }
		r += grid[b] + got;                         // 12 → 22

		let tags = scope Dictionary<Tag, int32>();
		Tag t1 = scope Tag();
		Tag t2 = scope Tag();
		tags[t1] = 1;
		tags[t2] = 2;
		if (tags[t2] != 2 || !tags.ContainsKey(t1)) { return -4; }
		tags.Remove(t1);
		if (tags.ContainsKey(t1) || tags.Count != 1) { return -5; }
		r += 8;                                      // 30

		let names = scope Dictionary<String, int32>();
		names["x"] = 1;
		String key = scope String("x");
		if (!names.ContainsKey(key)) { return -6; }

		let set = scope HashSet<int32>();
		for (int32 i = 0; i < 50; i++) { set.Add(i % 20); }
		if (set.Count != 20 || set.Add(3) || !set.Contains(19) || set.Contains(20)) { return -7; }
		set.Remove(19);
		int32 sum = 0;
		for (let v in set) { sum += v; }
		r += sum - 101;                              // 171 - 101 = 70 → 100
		let words = scope HashSet<String>();
		words.Add("a");
		if (words.Add("a") || !words.Contains(scope String("a"))) { return -8; }
		return r;
	}
}
