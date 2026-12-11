// NewBF corlib — the primitive structs (N7): Int8 … UInt64, Float, Double,
// Boolean, named as upstream Beef names them (BeefLibs corlib, MIT,
// Copyright (c) 2019 BeefyTech LLC). NewBF lowers a method call on a
// primitive receiver (`x.GetHashCode()`) to the struct's static method with
// the receiver as the first argument (`Int32.GetHashCode(x)`), so each
// method here takes `self` explicitly. `int` / `uint` share Int64 / UInt64
// (they are the same 64-bit IR type).

struct Int8 {
	public static int GetHashCode(int8 self) { return (int)self; }
	public static bool Equals(int8 self, int8 other) { return self == other; }
}

struct UInt8 {
	public static int GetHashCode(uint8 self) { return (int)self; }
	public static bool Equals(uint8 self, uint8 other) { return self == other; }
}

struct Int16 {
	public static int GetHashCode(int16 self) { return (int)self; }
	public static bool Equals(int16 self, int16 other) { return self == other; }
}

struct UInt16 {
	public static int GetHashCode(uint16 self) { return (int)self; }
	public static bool Equals(uint16 self, uint16 other) { return self == other; }
}

struct Int32 {
	public static int GetHashCode(int32 self) { return (int)self; }
	public static bool Equals(int32 self, int32 other) { return self == other; }
}

struct UInt32 {
	public static int GetHashCode(uint32 self) { return (int)self; }
	public static bool Equals(uint32 self, uint32 other) { return self == other; }
}

struct Int64 {
	public static int GetHashCode(int64 self) { return (int)self; }
	public static bool Equals(int64 self, int64 other) { return self == other; }
}

struct UInt64 {
	public static int GetHashCode(uint64 self) { return (int)self; }
	public static bool Equals(uint64 self, uint64 other) { return self == other; }
}

struct Float {
	public static int GetHashCode(float self) { return (int)self ^ (int)(self * 65536.0f); }
	public static bool Equals(float self, float other) { return self == other; }
}
struct Double {
	public static int GetHashCode(double self) { return (int)self ^ (int)(self * 65536.0); }
	public static bool Equals(double self, double other) { return self == other; }
}
struct Boolean {
	public static int GetHashCode(bool self) { if (self) { return 1; } return 0; }
	public static bool Equals(bool self, bool other) { return self == other; }
}
