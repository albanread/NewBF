// expect: 53
// N47: StackSplit!, a Dictionary with room, `if (var x = d.M(key))` of a generic method, and `@x.Remove()` in every loop.
using System; using System.Collections;
class Program {
	static void Two(String s, int n) { }
	class Sect { public int a; }
	struct St { public int a; public int b; }
	public static int32 Main() {
		int r = 0;
		// StackSplit
		String names = scope .("a\nbb\nccc");
		var ids = String.StackSplit!(names, '\n'); for (let s in ids) r += s.Length;
		var ids2 = String.StackSplit!(scope String("x,y"), ","); r += ids2.Count;
		// Swap on refs
		int a = 1, b = 2; Swap!(a, b); r += a;
		Dictionary<int, String> m = scope .(64); m[1] = "q"; r += m.Count;
		Dictionary<String, int> lk = scope .(); lk["z"] = 9; StringView zz = "z";
		if (var kv = lk.GetAndRemoveAlt(zz)) r += kv.value;
		Dictionary<int, int> d = scope .(); for (int i < 6) d[i] = i;
		for (let kv in d) { if (kv.key % 2 == 0) @kv.Remove(); } r += d.Count;
		for (let v in d.Values) { if (v == 3) @v.Remove(); } r += d.Count;
		List<St> l = scope .(); for (int i < 5) l.Add(.() { a = i, b = 0 });
		for (var e in ref l) { if (e.a == 1) @e.RemoveFast(); } r += l.Count;
		String t = scope .(); t.Append("x:", names, "lib", StringView("z"), ".lib"); r += t.Length;
		let sp = "a b c".Split(' '); var e = sp; int c = 0; while (e.MoveNext()) c++; e.Reset(); while (e.MoveNext()) c++; r += c;
		return (int32)r;
	}
}
