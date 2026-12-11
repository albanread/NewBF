// expect: 0
// N11: `struct X : int32` is a value struct over a primitive. `(.)n` and a
// cast make one from a number, a cast reads the number back, and its
// methods see their own fields. It lowered to `undef`.
using System;
struct Meters : int32 {
	public int32 Twice() => (int32)this * 2;
}
struct Flags : uint64 { }
class Program {
	static int32 Read(Meters m) => (int32)m;
	public static int32 Main() {
		int32 bad = 0;
		Meters m = (.)21;
		if ((int32)m != 21) bad += 1;
		if (m.Twice() != 42) bad += 2;
		if (Read((Meters)5) != 5) bad += 4;
		Flags f = (.)0x100000000;
		if ((uint64)f != 0x100000000) bad += 16;
		if (sizeof(Meters) != 4) bad += 32;
		return bad;
	}
}
