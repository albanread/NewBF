// expect: 42
// N47: System.Text.Encoding: a text to bytes and back, with its mark and without.
using System;
using System.IO;
using System.Text;
class A { protected override void GCMarkMembers() { GC.Mark(this); } }
class B : A { protected override void GCMarkMembers() { base.GCMarkMembers(); } }
class Program
{
	public static int32 Main()
	{
		int32 wrong = 0;
		StringView all = "A\u{E9}\u{20AC}\u{1F600}\nz";
		StringView text = all;
		for (Encoding enc in Encoding[?](Encoding.ASCII, Encoding.UTF8, .UTF8WithBOM, .UTF16, .UTF16WithBOM))
		{
			String path = scope String();
			Path.GetTempPath(path);
			path.Append("n47enc.txt");
			bool ascii = enc == Encoding.ASCII;
			if (ascii)
			{
				if (File.WriteAllText(path, text, enc) case .Ok) wrong |= 1; // no room for the others
				text = "Az\n";
			}
			if (File.WriteAllText(path, text, enc) case .Err) wrong |= 1;
			String back = scope .();
			FileStream fs = scope FileStream();
			if (fs.Open(path, FileMode.Open, FileAccess.Read) case .Err) wrong |= 2;
			StreamReader r = scope StreamReader(fs, enc, false, 4096);
			if (r.ReadToEnd(back) case .Err) wrong |= 4;
			if (ascii) text = all;
			if (!back.EndsWith(ascii ? "Az\n" : text)) { wrong |= 8; Console.WriteLine($"{back.Length} {back}"); }
			File.Delete(path);
		}
		uint8[8] le = .(0xFF, 0xFE, 0x41, 0, 0x3D, 0xD8, 0x00, 0xDE);
		let found = Encoding.DetectEncoding(Span<uint8>(&le, 8), var bom);
		if (found != Encoding.UTF16WithBOM || bom != 2) wrong |= 16;
		String s = scope .();
		if (!(found.DecodeToUTF8(Span<uint8>(&le[2], 6), s) case .Ok(5)) || s != "A\u{1F600}") wrong |= 32;
		String p2 = scope .(); Path.GetTempPath(p2); p2.Append("n47bom.txt");
		File.WriteAllText(p2, "\xEF\xBB\xBFhi\r\nyou");
		String whole = scope .();
		File.ReadAllText(p2, whole);
		if (whole != "hi\r\nyou") wrong |= 64;
		StreamReader sr = scope .();
		sr.Open(p2);
		String line = scope .();
		sr.ReadLine(line);
		if (line != "hi") wrong |= 128;
		File.Delete(p2);
		if (!"ABC".Contains("bc", true) || "ABC".Contains("bc", false)) return 200;
		float x = 1;
		if (x.CompareTo(2) != -1 || float.NaN.CompareTo(x) != -1 || x.CompareTo(float.NaN) != 1) return 201;
		let b = scope B();
		b.[Friend]GCMarkMembers();
		return 42 + wrong;
	}
}
