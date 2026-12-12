// expect: 42
// N25: the cascade `x..M()` calls M on x and yields x. It parsed as `x.M()`,
// so `scope String()..Append("k")` built a String from "k" and
// `List<int32>()..Add(1)` yielded Add's result.
using System;
using System.Collections;

class Program {
	public static int32 Main() {
		int32 a = 3;
		String s1 = scope String()..Append("k")..Append("m");
		String s2 = scope String()..AppendF("{}-{}", a, a + 1);
		List<int32> l = scope List<int32>()..Add(1)..Add(2);
		l..Add(3)..Add(4);
		var s3 = new String()..Append("zz");
		bool ok = s1 == "km" && s2 == "3-4" && s3 == "zz";
		delete s3;
		return ok ? (int32)l.Count * 10 + (int32)s1.Length : 0;
	}
}
