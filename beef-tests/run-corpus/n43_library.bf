// expect: 42
// N43: what the library lacked: sets and queues, escapes, `Version`,
// `BitConverter`, the styles of a number.
using System;
using System.Collections;
using System.Globalization;

class Program {
	static int sBad;
	static void Check(bool ok, StringView what) {
		if (!ok) { Console.WriteLine("wrong: {}", what); sBad++; }
	}

	static int Main() {
		let set = scope HashSet<int>() { 3, 4, 5, 6 };
		Check(!set.IsEmpty && set.RemoveWhere(scope (x) => x % 2 == 1) == 2 && set.Count == 2, "RemoveWhere");
		Check(!set.TryAdd(4, let there) && *there == 4 && set.TryAdd(9, let fresh) && *fresh == 9, "TryAdd");
		int[] all = scope .[3];
		set.CopyTo(all);
		Check(all[0] + all[1] + all[2] == 19, "CopyTo");
		Check(set.GetAndRemove(9) case .Ok(9) && set.GetAndRemove(9) case .Err, "GetAndRemove");

		let d = scope Dictionary<String, int>();
		Check(d.IsEmpty, "IsEmpty");
		d["a"] = 5;
		if (d.TryGetRef("a", let key, let value)) *value += 4;
		Check(d["a"] == 9 && !d.TryGetRef("b", ?, ?), "TryGetRef");

		let q = scope Queue<int>() { 3, 4, 5 };
		q.Front = 8;
		q.Back += 1;
		int[3] copy = default;
		q.CopyTo(copy);
		Check(q.Front == 8 && copy[1] == 4 && copy[2] == 6, "Queue");

		let s = "a\n\"b\\\x01'".Escape(.. scope .());
		Check(s == "a\\n\\\"b\\\\\\x01\\'", s);
		let back = scope String();
		Check(s.Unescape(back) case .Ok && back == "a\n\"b\\\x01'" && "\\q".Unescape(back) case .Err, "Unescape");

		Version v = .(1, 12, 3);
		Check(v > .(1, 2, 4) && v.Check(1, 12) && !v.Check(2, 0) && Version.Parse("1.12.3") case .Ok(v), "Version");
		Check(Version.Parse("1") case .Err && Version.Parse("1..2") case .Err && Version.Parse("1.2.3.4").Value.Revision == 4, "Version.Parse");

		Check(BitConverter.ByteSwap((uint32)0x12345678) == 0x78563412 && BitConverter.FromBigEndian((uint16)1) == 256, "ByteSwap");
		Check(BitConverter.ByteSwap(0x0102030405060708UL) == 0x0807060504030201UL, "ByteSwap of 64 bits");
		Check(BitConverter.Convert<float, int32>(1) == 0x3F800000 && BitConverter.FromHex('f') case .Ok(15), "Convert");

		Check(int.Parse("fF", .HexNumber) case .Ok(255) && int.Parse("10", .Hex) case .Ok(16) && int.Parse("10", .Any) case .Ok(10), "Parse");
		return sBad == 0 ? 42 : 1;
	}
}
