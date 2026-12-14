// NewBF corlib: System.BitConverter (N43), by upstream Beef's names (BeefLibs,
// MIT, Copyright (c) 2019 BeefyTech LLC). The code is our own; every machine
// NewBF builds for has the low byte first.
static class BitConverter {
	public const bool IsLittleEndian = true;

	public static TTo Convert<TFrom, TTo>(TFrom from) {
		Runtime.Assert(sizeof(TFrom) == sizeof(TTo), "the two types are not of one size");
		TFrom v = from;
		return *(TTo*)(void*)&v;
	}

	public static uint16 ByteSwap(uint16 v) { return (uint16)(((uint32)v << 8) | ((uint32)v >> 8)); }
	public static uint32 ByteSwap(uint32 v) {
		return (v << 24) | ((v & 0xFF00) << 8) | ((v >> 8) & 0xFF00) | (v >> 24);
	}
	public static uint64 ByteSwap(uint64 v) {
		return ((uint64)ByteSwap((uint32)(v & 0xFFFFFFFF)) << 32) | (uint64)ByteSwap((uint32)(v >> 32));
	}
	public static int16 ByteSwap(int16 v) { return (int16)ByteSwap((uint16)v); }
	public static int32 ByteSwap(int32 v) { return (int32)ByteSwap((uint32)v); }
	public static int64 ByteSwap(int64 v) { return (int64)ByteSwap((uint64)v); }

	public static uint16 FromLittleEndian(uint16 v) { return v; }
	public static int16 FromLittleEndian(int16 v) { return v; }
	public static uint32 FromLittleEndian(uint32 v) { return v; }
	public static int32 FromLittleEndian(int32 v) { return v; }
	public static uint64 FromLittleEndian(uint64 v) { return v; }
	public static int64 FromLittleEndian(int64 v) { return v; }
	public static uint16 FromBigEndian(uint16 v) { return ByteSwap(v); }
	public static int16 FromBigEndian(int16 v) { return ByteSwap(v); }
	public static uint32 FromBigEndian(uint32 v) { return ByteSwap(v); }
	public static int32 FromBigEndian(int32 v) { return ByteSwap(v); }
	public static uint64 FromBigEndian(uint64 v) { return ByteSwap(v); }
	public static int64 FromBigEndian(int64 v) { return ByteSwap(v); }

	public static Result<uint8> FromHex(char8 c) {
		if (c >= '0' && c <= '9') { return .Ok((uint8)(c - '0')); }
		if (c >= 'a' && c <= 'f') { return .Ok((uint8)(c - 'a' + 10)); }
		if (c >= 'A' && c <= 'F') { return .Ok((uint8)(c - 'A' + 10)); }
		return .Err;
	}
	public static uint32 FromFourCC(String s) {
		Runtime.Assert(s.Length == 4, "a name of four characters is wanted");
		return ((uint32)s[0] << 24) | ((uint32)s[1] << 16) | ((uint32)s[2] << 8) | (uint32)s[3];
	}
	public static uint32 FromFourCCLE(String s) { return FromFourCC(s); }
	public static uint32 FromFourCCBE(String s) { return ByteSwap(FromFourCC(s)); }
}
