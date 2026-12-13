// expect: 42
// N41: records written to a stream in memory and read back, a stream of one's own between them, and lengths of time.
using System;
using System.Collections;
using System.IO;

struct Stamp { public int32 mId; public TimeSpan mAt; }

// Adds up what passes through it on the way to another.
class CountingStream : Stream
{
	Stream mTo;
	public uint32 mSum;
	public this(Stream to) { mTo = to; }
	public override int64 Position { get => mTo.Position; set { mTo.Position = value; } }
	public override int64 Length => mTo.Length;
	public override bool CanRead => false;
	public override bool CanWrite => true;
	public override Result<int> TryRead(Span<uint8> data) => .Err;
	public override Result<int> TryWrite(Span<uint8> data)
	{
		for (let b in data) mSum = mSum * 31 + b;
		return mTo.TryWrite(data);
	}
	public override Result<void> Close() => mTo.Close();
}

class Program
{
	static Result<void> Save(Stream s, List<(String name, Stamp stamp)> all)
	{
		Try!(s.Write((int32)all.Count));
		for (let r in all)
		{
			Try!(s.WriteStrSized32(r.name));
			s.Align(8);
			Try!(s.Write(r.stamp));
		}
		return .Ok;
	}

	static Result<TimeSpan> Load(Stream s, String names)
	{
		int32 count = Try!(s.Read<int32>());
		TimeSpan last = .Zero;
		for (int i < count)
		{
			Try!(s.ReadStrSized32(names));
			names.Append(';');
			s.Align(8);
			Stamp stamp = Try!(s.Read<Stamp>());
			if (stamp.mId != i + 1) return .Err;
			last = stamp.mAt;
		}
		return last;
	}

	public static int32 Main()
	{
		int bad = 0;
		MemoryStream m = scope .();
		CountingStream c = scope .(m);
		List<(String name, Stamp stamp)> all = scope .();
		all.Add(("start", .() { mId = 1, mAt = .(0, 1, 30) }));
		all.Add(("end", .() { mId = 2, mAt = .(1, 2, 3, 4, 5) }));
		if (Save(c, all) case .Err) bad++;
		if (m.Length != 4 + 4 + 5 + 3 + 16 + 4 + 3 + 1 + 16 || c.Length != m.Length || c.mSum == 0) bad++;

		m.Position = 0;
		if (m.Peek<int32>() != 2 || m.Position != 0) bad++;
		String names = scope .();
		TimeSpan at = Load(m, names).Value;
		if (names != "start;end;" || at.Days != 1 || at.Hours != 2 || at.Milliseconds != 5) bad++;
		if (m.Read<uint8>() case .Ok) bad++;
		m.SetLength(20);
		m.Position = 0;
		if (Load(m, names..Clear()) case .Ok) bad++;

		String s = scope $"{at} {TimeSpan(0, 1, 30)} {TimeSpan.Zero - at} {TimeSpan(-5)}";
		if (s != "1.02:03:04.0050000 00:01:30 -1.02:03:04.0050000 -00:00:00.0000005") { Console.WriteLine(s); bad++; }
		if (TimeSpan.FromMinutes(1.5).Value.TotalSeconds != 90 || TimeSpan.FromHours(double.NaN) case .Ok) bad++;
		if (at.Negate().Value.Ticks != -at.Ticks || at <= TimeSpan.FromDays(1).Value || TimeSpan.MaxValue < at) bad++;

		uint8[6] room = default;
		FixedMemoryStream f = scope .(.(&room, 6));
		if (f.Write((int32)0x04030201) case .Err) bad++;
		if (f.Write((int32)1) case .Ok) bad++;
		if (f.CopyTo(m) != 2 || room[3] != 4) bad++;
		f.Position = 0;
		m.Clear();
		if (f.CopyTo(m) != 6 || m.Memory[2] != 3) bad++;
		m.Write("ab\0cd");
		m.Position = 6;
		names.Clear();
		if (m.ReadStrC(names) case .Err) bad++;
		if (names != "ab" || m.Position != 9) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
