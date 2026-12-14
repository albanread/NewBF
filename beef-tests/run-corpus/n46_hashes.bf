// expect: 42
// N46: MD5 and SHA256, of bytes given whole, in parts and from a stream.
using System;
using System.IO;
using System.Security.Cryptography;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

class Program {
	static int Bytes(StringView s, Span<uint8>* outSpan) { *outSpan = .((uint8*)s.Ptr, s.Length); return s.Length; }
	static int32 Main() {
		Span<uint8> b = default;
		Bytes("", &b);
		Out.Line(MD5.Hash(b));
		Out.Line(SHA256.Hash(b));
		Bytes("abc", &b);
		Out.Line(MD5.Hash(b));
		Out.Line(SHA256.Hash(b));
		String l = scope .();
		for (int i < 100) l.Append("0123456789");
		Bytes(l, &b);
		let m = MD5.Hash(b);
		Out.Line(m);
		Out.Line(SHA256.Hash(b));
		let t = m.ToString(.. scope .());
		if (MD5Hash.Parse(t) case .Ok(let back)) { Out.Line(back == m); }
		Out.Line(MD5Hash.Parse("12") case .Err);
		let md = scope MD5();
		for (int i = 0; i < 1000; i += 7) md.Update(.(b.Ptr + i, Math.Min(7, 1000 - i)));
		Out.Line(md.Finish() == m);
		let ms = scope MemoryStream();
		ms.TryWrite(b).IgnoreError();
		ms.Position = 0;
		if (SHA256.Hash(ms) case .Ok(let sh)) Out.Line(sh == SHA256.Hash(b));
		let e = scope String(); m.Encode(e); Out.Line(e);
		Out.Line(default(MD5Hash).IsZero);
		Out.Line(m.IsZero);
		return Out.Is(
		"D41D8CD98F00B204E9800998ECF8427E\n" +
		"E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855\n" +
		"900150983CD24FB0D6963F7D28E17F72\n" +
		"BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD\n" +
		"427008B3FE192F663D665F56CD75716C\n" +
		"AB6C5F3237F551D208FC2CA5225A4CCA20B3FD638794A804F0ED5549D5041734\n" +
		"True\n" +
		"True\n" +
		"True\n" +
		"True\n" +
		"bagbY5EfUx8x1wv0BCWW\n" +
		"True\n" +
		"False\n") ? 42 : 1;
	}
}
