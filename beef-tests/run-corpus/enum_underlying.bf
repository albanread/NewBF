// expect: 0
// N17: an enum is stored as its declared underlying type (`: uint64`,
// `: int8`), `int32` for `[CRepr]`, else upstream's choice: the smallest of
// int8/uint8/int16/uint16/int32/uint32/int64 that holds every case. Wide
// values survive casts, switches and flags tests; small enums pack in
// arrays and fields; a payload enum's tag is an int8.
using System;
enum Small { A, B }
enum Mid { A, B = 600 }
enum Big32 { A, B = 0x7FFFFFFF }
enum Big64 { A, B = 0x7FFFFFFFFFFFFFFFL }
enum Neg { A = -1, B = 100 }
enum Byte : uint8 { X = 200, Y = 255 }
enum Tiny : int8 { M = -5, N = 7 }
enum Wide : uint64 { Lo = 1, Hi = 0x1234567800000000 }
enum Flags64 : int64 { None = 0, Low = 1, Bit40 = 1L << 40, Bit62 = 1L << 62 }
[CRepr] enum CE { P, Q }
enum Pay { case None; case One(int a); case Two(int a, int b); }
struct Packed { public Small mA; public Small mB; public int16 mC; }
class Holder { public Wide mW; public Tiny mT; }
class Program {
	static int Tag(Wide w) {
		switch (w) {
		case .Lo: return 1;
		case .Hi: return 2;
		}
	}
	public static int32 Main() {
		int32 bad = 0;
		if (sizeof(Small) != 1 || sizeof(Mid) != 2 || sizeof(Big32) != 4 || sizeof(Big64) != 8) { bad |= 1; }
		if (typeof(Byte).Size != 1 || typeof(Wide).Size != 8 || typeof(CE).Size != 4 || typeof(Neg).Size != 1) { bad |= 2; }
		Wide w = .Hi;
		if ((int64)w != 0x1234567800000000) { bad |= 4; }
		if (w.Underlying != 0x1234567800000000) { bad |= 8; }
		if (Tag(w) != 2 || Tag(.Lo) != 1) { bad |= 16; }
		Byte b = .Y;
		if ((int)b != 255) { bad |= 32; }
		Tiny t = .M;
		if ((int)t != -5 || t.Underlying != -5) { bad |= 64; }
		Flags64 f = .Bit40 | .Low;
		if (!f.HasFlag(.Bit40) || f.HasFlag(.Bit62) || (int64)f != (1L << 40) + 1) { bad |= 128; }
		f = .Bit62;
		if ((int64)f != 1L << 62) { bad |= 256; }
		if ((int64)Big64.B != 0x7FFFFFFFFFFFFFFFL) { bad |= 512; }
		Small[] arr = new Small[4];
		arr[3] = Small.B;
		if (arr[3] != Small.B || arr[0] != Small.A) { bad |= 1024; }
		delete arr;
		if (sizeof(Packed) != 4) { bad |= 2048; }
		Packed p = default;
		p.mB = .B; p.mC = 9;
		if (p.mB != .B || p.mA != .A || p.mC != 9) { bad |= 4096; }
		Holder h = scope Holder();
		h.mW = .Hi; h.mT = .N;
		if (h.mW != .Hi || (int)h.mT != 7) { bad |= 8192; }
		Pay py = .Two(3, 4);
		// N28: the payload (16 bytes), then the int8 discriminant, as upstream (Enums.bf).
		if (sizeof(Pay) != 17 || strideof(Pay) != 24) { bad |= 16384; }
		if (py case .Two(let x, let y)) { if (x + y != 7) { bad |= 32768; } } else { bad |= 32768; }
		if (Enum.GetMaxValue<Wide>() != .Hi) { bad |= 65536; }
		return bad;
	}
}
