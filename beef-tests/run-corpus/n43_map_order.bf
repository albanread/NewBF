// expect: 42
// N43: a Dictionary and a HashSet give their entries in the order they were
// added, as upstream's; the place of one taken out goes to the next added.
using System;
using System.Collections;

class Program
{
	static void Keys(Dictionary<int, int> d, String s)
	{
		for (let kv in d) s.AppendF("{} ", kv.key);
		s.Append("| ");
	}

	static int Main()
	{
		let s = scope String();
		let d = scope Dictionary<int, int>();
		for (int i < 10) d[(i * 37) % 23] = i;
		Keys(d, s);
		d.Remove(0);
		d.Remove(14);
		Keys(d, s);
		d[100] = 1;
		d[200] = 2;
		d[300] = 3;
		Keys(d, s);
		for (let kv in d)
			if (kv.value % 2 == 0) @kv.Remove();
		Keys(d, s);
		d.Clear();
		d[5] = 1;
		d[4] = 2;
		Keys(d, s);
		Console.WriteLine(s);
		if (s != "0 14 5 19 10 1 15 6 20 11 | 5 19 10 1 15 6 20 11 | 200 100 5 19 10 1 15 6 20 11 300 | 100 19 1 6 11 300 | 5 4 | ") return 1;

		// Words, counted in the order they come.
		let count = scope Dictionary<StringView, int>();
		for (let w in "the cat and the dog and the bird".Split(' '))
		{
			if (count.TryAdd(w, ?, let n)) *n = 0;
			count[w]++;
		}
		s.Clear();
		for (let (w, n) in count) s.AppendF("{} {}, ", w, n);
		for (let w in count.Keys) s.Append(w, " ");
		for (let n in count.Values) s.AppendF("{} ", n);
		Console.WriteLine(s);
		if (s != "the 3, cat 1, and 2, dog 1, bird 1, the cat and dog bird 3 1 2 1 1 ") return 2;

		let h = scope HashSet<String>() { "one", "two", "three", "four" };
		h.Remove("two");
		h.Add("five");
		h.Add("one");
		h.Add("six");
		s.Clear();
		for (let w in h) s.Append(w, " ");
		h.RemoveWhere(scope (w) => w.Length < 4);
		for (let w in h) s.Append(w, " ");
		Console.WriteLine(s);
		if (s != "one five three four six five three four ") return 3;

		// Many, some of them taken out and put in again.
		let big = scope Dictionary<int, int>();
		for (int i < 1000) big.Add(i * 64, i);
		for (int i < 1000) if (i % 3 != 0) big.Remove(i * 64);
		int sum = 0;
		for (int i < 1000) if (big.TryGetValue(i * 64, let v)) sum += v;
		if (sum != 166833 || big.Count != 334) return 4;
		for (int i < 2000) big[i] = 1;
		sum = 0;
		for (let v in big.Values) sum += v;
		if (big.Count != 2000 + 334 - 11) return 5;
		Console.WriteLine(sum);
		return 42;
	}
}
