// expect: 11
// N47: String.Append of many pieces, and Remove in a loop over `ref d.Values`.
using System; using System.Collections;
class Program {
	public static int32 Main() {
		let s = scope String();
		s.Append("a", "b", "c", "d", "e", "f", "g", "hi");
		let d = scope Dictionary<int32, int32>();
		d[1] = 10; d[2] = 20; d[3] = 30;
		for (var v in ref d.Values) {
			if (v == 20) @v.Remove(); else v += 1;
		}
		int32 n = (int32)s.Length;
		return (d.Count == 2 && d[1] == 11 && d[3] == 31) ? n + 2 : 0;
	}
}
