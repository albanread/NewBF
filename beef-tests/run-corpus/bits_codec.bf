// expect: 42
// N41: records packed into bits and bytes: a writer and a reader, unions, flags, checksums and hex text.
using System;
using System.Collections;

[Union] struct FloatBits { public float mF; public uint32 mU; }

enum Flags : uint8 { None = 0, Fast = 1, Loud = _*2, Hidden = _*2, Last = _*2 }

[CRepr, Packed] struct Header { public uint16 mMagic; public uint8 mKind; public uint32 mLength; }

class BitWriter
{
	public List<uint8> mBytes = new .() ~ delete _;
	int mFree;
	public void Write(uint64 value, int bits)
	{
		for (int i = bits - 1; i >= 0; i--)
		{
			if (mFree == 0) { mBytes.Add(0); mFree = 8; }
			mFree--;
			mBytes.Back |= (uint8)(((value >> i) & 1) << mFree);
		}
	}
	public void WriteSigned(int v) { Write((uint64)((v << 1) ^ (v >> 63)), 12); }
	public void Align() { mFree = 0; }
	public void WriteRaw<T>(T v) where T : struct
	{
		var v;
		Align();
		mBytes.AddRange(Span<uint8>((uint8*)&v, sizeof(T)));
	}
}

struct BitReader : this(Span<uint8> mBytes)
{
	int mAt = 0;
	public Result<uint64> Read(int bits) mut
	{
		if (mAt + bits > mBytes.Length * 8) return .Err;
		uint64 v = 0;
		for (int i < bits)
		{
			v = v << 1 | (mBytes[mAt >> 3] >> (7 - (mAt & 7))) & 1;
			mAt++;
		}
		return v;
	}
	public Result<int> ReadSigned() mut
	{
		uint64 u = Try!(Read(12));
		return (int)(u >> 1) ^ -(int)(u & 1);
	}
	public Result<T> ReadRaw<T>() mut where T : struct
	{
		mAt = (mAt + 7) & ~7;
		if (mAt / 8 + sizeof(T) > mBytes.Length) return .Err;
		T v = *(T*)(&mBytes[mAt / 8]);
		mAt += sizeof(T) * 8;
		return v;
	}
}

static class Check
{
	static uint32[256] sTable = MakeTable();
	static uint32[256] MakeTable()
	{
		uint32[256] t = ?;
		for (uint32 i < 256)
		{
			uint32 c = i;
			for (int k < 8) c = (c & 1) != 0 ? 0xEDB88320 ^ (c >> 1) : c >> 1;
			t[i] = c;
		}
		return t;
	}
	public static uint32 Crc(Span<uint8> s)
	{
		uint32 c = 0xFFFFFFFF;
		for (let b in s) c = sTable[(c ^ b) & 0xFF] ^ (c >> 8);
		return ~c;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		String nine = "123456789";
		if (Check.Crc(.((uint8*)nine.Ptr, nine.Length)) != 0xCBF43926) bad++;
		FloatBits f = .() { mF = 1.5f };
		if (f.mU != 0x3FC00000) bad++;
		Flags flags = .Fast | .Hidden;
		if (flags.Underlying != 5 || !flags.HasFlag(.Hidden) || flags.HasFlag(.Loud) || (uint8)Flags.Last != 8) bad++;
		if (sizeof(Header) != 7) bad++;

		BitWriter w = scope .();
		w.Write((.)flags, 4);
		w.WriteSigned(-5);
		w.WriteSigned(700);
		w.WriteRaw<Header>(.() { mMagic = 0xBEEF, mKind = 7, mLength = 1234567 });
		w.Write(1, 1);
		String hex = scope .();
		for (let b in w.mBytes) hex.AppendF("{:X2}", b);
		if (hex != "50095780EFBE0787D6120080") { Console.WriteLine(hex); bad++; }

		BitReader r = .(w.mBytes);
		if (r.Read(4).Value != 5 || r.ReadSigned().Value != -5 || r.ReadSigned().Value != 700) bad++;
		Header h = r.ReadRaw<Header>().Value;
		if (h.mMagic != 0xBEEF || h.mKind != 7 || h.mLength != 1234567) bad++;
		if (r.Read(1).Value != 1 || r.Read(8) case .Ok) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
