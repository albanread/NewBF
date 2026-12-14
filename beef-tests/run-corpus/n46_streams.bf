// expect: 42
// N46: NullStream, DynMemStream, Substream and a class of one's own that
// derives from BufferedStream.
using System;
using System.IO;
using System.Collections;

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

// Keeps what reaches it, and counts how often.
class Slow : BufferedStream {
	public List<uint8> mBytes = new .() ~ delete _;
	public int mReads, mWrites;
	public override bool CanRead { get { return true; } }
	public override bool CanWrite { get { return true; } }
	public this() { MakeBuffer(8); }
	public ~this() { FlushBuffer(); }
	protected override void UpdateLength() { mUnderlyingLength = mBytes.Count; }
	protected override Result<int> TryReadUnderlying(int64 pos, Span<uint8> data) {
		mReads++;
		int n = Math.Max(Math.Min(data.Length, mBytes.Count - (int)pos), 0);
		for (int i < n) data[i] = mBytes[(int)pos + i];
		return n;
	}
	protected override Result<int> TryWriteUnderlying(int64 pos, Span<uint8> data) {
		mWrites++;
		while (mBytes.Count < (int)pos + data.Length) mBytes.Add(0);
		for (int i < data.Length) mBytes[(int)pos + i] = data[i];
		return data.Length;
	}
}
class Program {
	static int32 Main() {
		let n = scope NullStream();
		Out.Line(n.Write("abc") case .Ok);
		uint8 b = 7;
		Out.LineF("{} {}", n.TryRead(.(&b, 1)).Value, n.Length);

		let d = scope DynMemStream();
		d.Write("Hello, world").IgnoreError();
		Out.LineF("{} {}", d.Length, d.Position);
		d.Position = 7;
		String s = scope .();
		d.ReadStrSized32(5, s).IgnoreError();
		Out.Line(s);
		d.RemoveFromStart(7);
		Out.LineF("{} {} {}", d.Length, d.Position, (char8)d.Content[0]);

		let m = scope DynMemStream();
		m.Write("0123456789").IgnoreError();
		let sub = scope Substream(m, 3, 4);
		uint8[10] buf = .();
		Out.LineF("{} {}", sub.Length, sub.TryRead(.(&buf, 10)).Value);
		Out.Line(scope String((char8*)&buf, 4));
		sub.Position = 1;
		sub.TryWrite(.((uint8*)"ab".Ptr, 2)).IgnoreError();
		Out.Line(StringView((char8*)m.Ptr, 10));

		let q = scope DynMemStreamSequential();
		q.Write<int32>(0x41424344).IgnoreError();
		Out.LineF("{} {}", q.Length, q.Content[0] + q.Content[3]);

		let w = scope Slow();
		for (int i < 5) w.Write("abc").IgnoreError();
		Out.LineF("{} {} {}", w.Length, w.mWrites, w.mBytes.Count);
		w.Flush().IgnoreError();
		Out.LineF("{} {}", w.mBytes.Count, w.mWrites);
		w.Position = 0;
		s.Clear();
		w.ReadStrSized32(15, s).IgnoreError();
		Out.LineF("{} {}", s, w.mReads);
		w.Seek(-3, .FromEnd).IgnoreError();
		w.Write("XY").IgnoreError();
		w.Close().IgnoreError();
		Out.Line(StringView((char8*)w.mBytes.Ptr, w.mBytes.Count));
		return Out.Is(
		"True\n" +
		"0 0\n" +
		"12 12\n" +
		"world\n" +
		"5 5 w\n" +
		"4 4\n" +
		"3456\n" +
		"0123ab6789\n" +
		"4 133\n" +
		"15 1 8\n" +
		"15 2\n" +
		"abcabcabcabcabc 2\n" +
		"abcabcabcabcXYc\n") ? 42 : 1;
	}
}
