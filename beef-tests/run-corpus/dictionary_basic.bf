// expect: 162
// N6: corlib Dictionary<K, V> — Add / indexer / ContainsKey / TryGetValue /
// Remove / Count, growth past the initial capacity, and foreach over the
// (key, value) pairs; int32 and String keys.
class Program {
	public static int32 Main() {
		Dictionary<int32, int32> sq = new Dictionary<int32, int32>();
		for (int32 i = 0; i < 40; i++) { sq.Add(i, i * i); }
		if (sq.Count != 40) { return -1; }
		if (sq[7] != 49) { return -2; }
		sq[7] = 1;
		if (sq[7] != 1) { return -3; }
		if (!sq.Remove(7) || sq.ContainsKey(7) || sq.Count != 39) { return -4; }
		int32 got = 0;
		if (!sq.TryGetValue(9, out got) || got != 81) { return -5; }
		if (sq.TryGetValue(100, out got)) { return -6; }
		int64 keySum = 0;
		int64 valSum = 0;
		int32 n = 0;
		for (var kv in sq) {
			keySum += kv.key;
			valSum += kv.value;
			n += 1;
		}
		if (n != 39 || keySum != 780 - 7 || valSum != 20540 - 49) { return -7; }
		delete sq;

		Dictionary<String, int32> ages = new Dictionary<String, int32>();
		ages["ada"] = 36;
		ages["alan"] = 41;
		ages.Add("grace", 85);
		if (!ages.ContainsKey("alan") || ages.ContainsKey("bob")) { return -8; }
		int32 total = 0;
		for (var kv in ages) { total += kv.value; }
		delete ages;
		return total;   // 162
	}
}
