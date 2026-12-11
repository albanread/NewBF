// expect: 0
// N19: `[Bitfield]` fields. Each attribute adds a property that reads and
// writes some bits of the field: positions follow on from the previous
// bitfield of the same field, or (`…Rev`) count down from the top bit; a
// signed or negative-valued enum type reads back sign-extended.
class Program {
	enum Level { Low = -64, Mid = 12, High = 63 }

	struct Packed {
		[Bitfield<uint8>(.Public, "A")]
		[Bitfield<uint8>(.Public, .Bits(3), "B")]
		[Bitfield<Level>(.Public, "C")]
		[Bitfield(.Public, .ValueRange(0..<12), "D")]
		public int32 mVal;

		[Bitfield<uint8>(.Public, .AutoRev, "E")]
		[Bitfield<uint8>(.Public, .BitsRev(8), "F")]
		[Bitfield<uint8>(.Public, .ValueRangeRev(0..<256), "G")]
		[Bitfield<uint8>(.Public, .BitsAt(8, 0), "H")]
		public static int32 sVal2;
	}

	class Flags {
		[Bitfield<bool>(.Public, .Bits(1), "Ready")]
		[Bitfield<int8>(.Public, .Bits(4), "Delta")]
		public uint16 mBits;
	}

	public static int32 Main() {
		int bad = 0;
		if (sizeof(Packed) != 4) { bad |= 1; }
		Packed p = .();
		p.A = 0x12;
		p.B = 7;
		p.C = .High;
		p.D = 9;
		Packed.E = 0x22;
		Packed.F = 0x33;
		Packed.G = 0x44;
		Packed.H = 0x55;
		if (p.A != 0x12 || p.B != 7 || p.C != .High || p.D != 9) { bad |= 2; }
		if (p.mVal != 0x0025FF12) { bad |= 4; }
		if (Packed.sVal2 != 0x22334455) { bad |= 8; }
		if (Packed.E != 0x22 || Packed.H != 0x55) { bad |= 16; }
		p.C = .Low;
		if (p.C != .Low || p.A != 0x12 || p.D != 9) { bad |= 32; }

		let f = scope Flags();
		f.Ready = true;
		f.Delta = -3;
		if (!f.Ready || f.Delta != -3) { bad |= 64; }
		if (f.mBits != 0x1B) { bad |= 128; }
		f.Ready = false;
		if (f.Ready || f.Delta != -3 || f.mBits != 0x1A) { bad |= 256; }
		return (int32)bad;
	}
}
