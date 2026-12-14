// NewBF corlib — the primitive structs (N7): Int8 … UInt64, Float, Double,
// Boolean, named as upstream Beef names them (BeefLibs corlib, MIT,
// Copyright (c) 2019 BeefyTech LLC). NewBF lowers a method call on a
// primitive receiver (`x.GetHashCode()`) to the struct's static method with
// the receiver as the first argument (`Int32.GetHashCode(x)`), so each
// method here takes `self` explicitly. `int` / `uint` share Int64 / UInt64
// (they are the same 64-bit IR type).

struct Int8 {
	public const int8 MaxValue = 127;
	public const int8 MinValue = -128;
	public static void ToString(int8 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, false, 8, ""); }
	public static void ToString(int8 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, false, 8, format); }
	public static Result<int8, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, true, out v)) {
		case 0:
		if (v < -128 || v > 127) { return .Err(.Overflow); }
			return .Ok((int8)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N35: see Int64.Parse(StringView, NumberStyles).
	public static Result<int8, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		int32 r = NumberFormat.ParseStyled(s, style, true, out v, out neg);
		if (r == 1) { return .Err(.NoValue); }
		if (r == 2) { return .Err(.InvalidChar); }
		if (r != 0 || v > (neg ? 128 : 127)) { return .Err(.Overflow); }
		return .Ok(neg ? (int8)(0 - (int64)v) : (int8)v);
	}
	public static int GetHashCode(int8 self) { return (int)self; }
	public static bool Equals(int8 self, int8 other) { return self == other; }
}

struct UInt8 {
	public const uint8 MaxValue = 255;
	public const uint8 MinValue = 0;
	public static void ToString(uint8 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, true, 8, ""); }
	public static void ToString(uint8 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, true, 8, format); }
	public static Result<uint8, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, false, out v)) {
		case 0:
		if (v > 255) { return .Err(.Overflow); }
			return .Ok((uint8)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N35: see Int64.Parse(StringView, NumberStyles).
	public static Result<uint8, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		int32 r = NumberFormat.ParseStyled(s, style, false, out v, out neg);
		if (r == 1) { return .Err(.NoValue); }
		if (r == 2) { return .Err(.InvalidChar); }
		if (r != 0 || v > 255) { return .Err(.Overflow); }
		return .Ok((uint8)v);
	}
	public static int GetHashCode(uint8 self) { return (int)self; }
	public static bool Equals(uint8 self, uint8 other) { return self == other; }
}

struct Int16 {
	public const int16 MaxValue = 32767;
	public const int16 MinValue = -32768;
	public static void ToString(int16 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, false, 16, ""); }
	public static void ToString(int16 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, false, 16, format); }
	public static Result<int16, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, true, out v)) {
		case 0:
		if (v < -32768 || v > 32767) { return .Err(.Overflow); }
			return .Ok((int16)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N35: see Int64.Parse(StringView, NumberStyles).
	public static Result<int16, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		int32 r = NumberFormat.ParseStyled(s, style, true, out v, out neg);
		if (r == 1) { return .Err(.NoValue); }
		if (r == 2) { return .Err(.InvalidChar); }
		if (r != 0 || v > (neg ? 32768 : 32767)) { return .Err(.Overflow); }
		return .Ok(neg ? (int16)(0 - (int64)v) : (int16)v);
	}
	public static int GetHashCode(int16 self) { return (int)self; }
	public static bool Equals(int16 self, int16 other) { return self == other; }
}

struct UInt16 {
	public const uint16 MaxValue = 65535;
	public const uint16 MinValue = 0;
	public static void ToString(uint16 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, true, 16, ""); }
	public static void ToString(uint16 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, true, 16, format); }
	public static Result<uint16, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, false, out v)) {
		case 0:
		if (v > 65535) { return .Err(.Overflow); }
			return .Ok((uint16)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N35: see Int64.Parse(StringView, NumberStyles).
	public static Result<uint16, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		int32 r = NumberFormat.ParseStyled(s, style, false, out v, out neg);
		if (r == 1) { return .Err(.NoValue); }
		if (r == 2) { return .Err(.InvalidChar); }
		if (r != 0 || v > 65535) { return .Err(.Overflow); }
		return .Ok((uint16)v);
	}
	public static int GetHashCode(uint16 self) { return (int)self; }
	public static bool Equals(uint16 self, uint16 other) { return self == other; }
}

struct Int32 {
	public const int32 MaxValue = 2147483647;
	public const int32 MinValue = -2147483648;
	public static void ToString(int32 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, false, 32, ""); }
	public static void ToString(int32 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, false, 32, format); }
	public static Result<int32, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, true, out v)) {
		case 0:
		if (v < -2147483648 || v > 2147483647) { return .Err(.Overflow); }
			return .Ok((int32)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N35: see Int64.Parse(StringView, NumberStyles).
	public static Result<int32, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		int32 r = NumberFormat.ParseStyled(s, style, true, out v, out neg);
		if (r == 1) { return .Err(.NoValue); }
		if (r == 2) { return .Err(.InvalidChar); }
		if (r != 0 || v > (neg ? 2147483648 : 2147483647)) { return .Err(.Overflow); }
		return .Ok(neg ? (int32)(0 - (int64)v) : (int32)v);
	}
	public static int GetHashCode(int32 self) { return (int)self; }
	public static bool Equals(int32 self, int32 other) { return self == other; }
}

struct UInt32 {
	public const uint32 MaxValue = 4294967295;
	public const uint32 MinValue = 0;
	public static void ToString(uint32 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, true, 32, ""); }
	public static void ToString(uint32 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, true, 32, format); }
	public static Result<uint32, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, false, out v)) {
		case 0:
		if (v > 4294967295) { return .Err(.Overflow); }
			return .Ok((uint32)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N35: see Int64.Parse(StringView, NumberStyles).
	public static Result<uint32, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		int32 r = NumberFormat.ParseStyled(s, style, false, out v, out neg);
		if (r == 1) { return .Err(.NoValue); }
		if (r == 2) { return .Err(.InvalidChar); }
		if (r != 0 || v > 4294967295) { return .Err(.Overflow); }
		return .Ok((uint32)v);
	}
	public static int GetHashCode(uint32 self) { return (int)self; }
	public static bool Equals(uint32 self, uint32 other) { return self == other; }
}

struct Int64 {
	public const int64 MaxValue = 9223372036854775807;
	public const int64 MinValue = -9223372036854775808;
	public static void ToString(int64 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, false, 64, ""); }
	public static void ToString(int64 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, false, 64, format); }
	public static Result<int64, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, true, out v)) {
		case 0:
			return .Ok((int64)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N31: upstream's `Parse(StringView, NumberStyles)`: decimal, or hex
	// (`0x` prefix optional) with `.HexNumber`.
	public static Result<int64, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		switch (NumberFormat.ParseStyled(s, style, true, out v, out neg)) {
		case 0:
			if (neg) { return .Ok((int64)(0 - v)); }
			return .Ok((int64)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	public static int GetHashCode(int64 self) { return (int)self; }
	public static bool Equals(int64 self, int64 other) { return self == other; }
}

// N31: `Int` / `UInt` (int, uint): their limits, as upstream's.
struct Int {
	public const int MaxValue = 9223372036854775807;
	public const int MinValue = -9223372036854775808;
	public static Result<int, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, true, out v)) {
		case 0:
			return .Ok((int)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	public static Result<int, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		switch (NumberFormat.ParseStyled(s, style, true, out v, out neg)) {
		case 0:
			if (neg) { return .Ok((int)(0 - v)); }
			return .Ok((int)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
}

struct UInt {
	public const uint MaxValue = 0xFFFFFFFFFFFFFFFF;
	public const uint MinValue = 0;
	public static Result<uint, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, false, out v)) {
		case 0:
			return .Ok((uint)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	public static Result<uint, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		switch (NumberFormat.ParseStyled(s, style, false, out v, out neg)) {
		case 0: return .Ok(v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
}

struct UInt64 {
	public const uint64 MaxValue = 0xFFFFFFFFFFFFFFFF;
	public const uint64 MinValue = 0;
	public static void ToString(uint64 self, String outStr) { NumberFormat.FormatInt(outStr, (int64)self, true, 64, ""); }
	public static void ToString(uint64 self, String outStr, String format) { NumberFormat.FormatInt(outStr, (int64)self, true, 64, format); }
	public static Result<uint64, ParseError> Parse(StringView s) {
		int64 v = 0;
		switch (NumberFormat.ParseInt(s, false, out v)) {
		case 0:
			return .Ok((uint64)v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	// N31: see Int64.Parse(StringView, NumberStyles).
	public static Result<uint64, ParseError> Parse(StringView s, NumberStyles style) {
		uint64 v = 0;
		bool neg = false;
		switch (NumberFormat.ParseStyled(s, style, false, out v, out neg)) {
		case 0: return .Ok(v);
		case 1: return .Err(.NoValue);
		case 2: return .Err(.InvalidChar);
		default: return .Err(.Overflow);
		}
	}
	public static int GetHashCode(uint64 self) { return (int)self; }
	public static bool Equals(uint64 self, uint64 other) { return self == other; }
}

/// N34: the culture argument of `ToString(s, format, provider)`: accepted and
/// not used (numbers format the same everywhere).
interface IFormatProvider {}

struct Float {
	public const float MaxValue = 3.40282347E+38f;
	public const float MinValue = -3.40282347E+38f;
	public const float PositiveInfinity = 1.0f / 0.0f;
	public const float NegativeInfinity = -1.0f / 0.0f;
	public const float NegativeZero = -0.0f;
	public const float Epsilon = 1.401298E-45f;
	public const float NaN = 0.0f / 0.0f;
	public static bool IsNaN(float self) { return self != self; }
	public static bool IsInfinity(float self) { return self == PositiveInfinity || self == NegativeInfinity; }
	public static bool IsFinite(float self) { return !(self != self) && !(self == PositiveInfinity || self == NegativeInfinity); }
	// N43: false of -0.0f, which `double`'s says is negative: as upstream.
	public static bool IsNegative(float self) { return self < 0; }
	public static bool IsPositiveInfinity(float self) { return self == PositiveInfinity; }
	public static bool IsNegativeInfinity(float self) { return self == NegativeInfinity; }
	public static bool IsSubnormal(float self) { return self != 0 && self < 1.17549435E-38f && self > -1.17549435E-38f; }
	// (N47: a NaN is before all others.)
	public static int CompareTo(float self, float value) {
		if (self < value) { return -1; }
		if (self > value) { return 1; }
		if (self == value) { return 0; }
		return self != self ? (value != value ? 0 : -1) : 1;
	}
	public static void ToString(float self, String outStr) { NumberFormat.FormatFloat(outStr, (double)self, 32, ""); }
	public static void ToString(float self, String outStr, String format) { NumberFormat.FormatFloat(outStr, (double)self, 32, format); }
	public static void ToString(float self, String outStr, String format, IFormatProvider provider) { NumberFormat.FormatFloat(outStr, (double)self, 32, format); }
	public static Result<float, ParseError> Parse(StringView s) {
		double v = 0;
		if (!NumberFormat.ParseFloat(s.Ptr, s.Length, 32, out v)) { return .Err(.InvalidChar); }
		return .Ok((float)v);
	}

	public static int GetHashCode(float self) { return (int)self ^ (int)(self * 65536.0f); }
	public static bool Equals(float self, float other) { return self == other; }
}
struct Double {
	public const double MaxValue = 1.7976931348623157E+308;
	public const double MinValue = -1.7976931348623157E+308;
	public const double PositiveInfinity = 1.0 / 0.0;
	public const double NegativeInfinity = -1.0 / 0.0;
	public const double NegativeZero = -0.0;
	public const double Epsilon = 4.9406564584124654E-324;
	public const double NaN = 0.0 / 0.0;
	public static bool IsNaN(double self) { return self != self; }
	public static bool IsInfinity(double self) { return self == PositiveInfinity || self == NegativeInfinity; }
	public static bool IsFinite(double self) { return !(self != self) && !(self == PositiveInfinity || self == NegativeInfinity); }
	public static bool IsNegative(double self) { return BitConverter.Convert<double, int64>(self) < 0; }
	public static bool IsPositiveInfinity(double self) { return self == PositiveInfinity; }
	public static bool IsNegativeInfinity(double self) { return self == NegativeInfinity; }
	public static bool IsSubnormal(double self) { return self != 0 && self < 2.2250738585072014E-308 && self > -2.2250738585072014E-308; }
	// (N47: a NaN is before all others.)
	public static int CompareTo(double self, double value) {
		if (self < value) { return -1; }
		if (self > value) { return 1; }
		if (self == value) { return 0; }
		return self != self ? (value != value ? 0 : -1) : 1;
	}
	public static void ToString(double self, String outStr) { NumberFormat.FormatFloat(outStr, (double)self, 64, ""); }
	public static void ToString(double self, String outStr, String format) { NumberFormat.FormatFloat(outStr, (double)self, 64, format); }
	public static void ToString(double self, String outStr, String format, IFormatProvider provider) { NumberFormat.FormatFloat(outStr, (double)self, 64, format); }
	public static Result<double, ParseError> Parse(StringView s) {
		double v = 0;
		if (!NumberFormat.ParseFloat(s.Ptr, s.Length, 64, out v)) { return .Err(.InvalidChar); }
		return .Ok((double)v);
	}

	public static int GetHashCode(double self) { return (int)self ^ (int)(self * 65536.0); }
	public static bool Equals(double self, double other) { return self == other; }
}
struct Boolean {
	public static void ToString(bool self, String outStr) { outStr.Append(self); }
	public static Result<bool, ParseError> Parse(StringView s) {
		if (s.Equals("true", true)) { return .Ok(true); }
		if (s.Equals("false", true)) { return .Ok(false); }
		return .Err(.InvalidChar);
	}
	public static int GetHashCode(bool self) { if (self) { return 1; } return 0; }
	public static bool Equals(bool self, bool other) { return self == other; }
}

// Upstream's integer ParseError (`case NoValue, Overflow, InvalidChar(pos)`;
// here InvalidChar carries no position).
// N31: upstream's NumberStyles (System.Globalization), the flags the
// integer parsers read: `.HexNumber` parses hexadecimal.
enum NumberStyles {
	case None = 0;
	case AllowLeadingWhite = 1;
	case AllowTrailingWhite = 2;
	case AllowLeadingSign = 4;
	case AllowTrailingSign = 8;
	case AllowParentheses = 0x10;
	case AllowDecimalPoint = 0x20;
	case AllowThousands = 0x40;
	case AllowExponent = 0x80;
	case AllowCurrencySymbol = 0x100;
	case AllowHexSpecifier = 0x200;
	case Hex = 0x400;
	case Integer = 7;
	case Number = 0x6F;
	case Float = 0xA7;
	case Currency = 0x17F;
	case Any = 0x1FF;
	case HexNumber = 0x603;
}

enum ParseError {
	case NoValue;
	case Overflow;
	case InvalidChar;
}

// N27: upstream's BitConverter.Convert<TFrom, TTo> (BeefLibs corlib
// BitConverter.bf, MIT, Copyright (c) 2019 BeefyTech LLC): the bits of a
// value read as another type of the same size.
static class BitConverter {
	public static TTo Convert<TFrom, TTo>(TFrom from) {
		TFrom f = from;
		return *(TTo*)&f;
	}
}

// N37: the character types. The IR type of a `char8` is that of a `uint8`;
// the compiler picks the struct by what the source calls the value.
struct Char8 {
	public static char8 ToLower(char8 self) { return (self >= 'A' && self <= 'Z') ? (char8)((int)self + 32) : self; }
	public static char8 ToUpper(char8 self) { return (self >= 'a' && self <= 'z') ? (char8)((int)self - 32) : self; }
	public static bool IsLower(char8 self) { return self >= 'a' && self <= 'z'; }
	public static bool IsUpper(char8 self) { return self >= 'A' && self <= 'Z'; }
	public static bool IsWhiteSpace(char8 self) { return self == ' ' || self == '\t' || self == '\n' || self == '\r'; }
	public static bool IsDigit(char8 self) { return self >= '0' && self <= '9'; }
	public static bool IsNumber(char8 self) { return self >= '0' && self <= '9'; }
	public static bool IsLetter(char8 self) { return (self >= 'A' && self <= 'Z') || (self >= 'a' && self <= 'z'); }
	public static bool IsLetterOrDigit(char8 self) { return Char8.IsLetter(self) || Char8.IsDigit(self); }
	public static bool IsControl(char8 self) { return (int)self <= 0x1F || ((int)self >= 0x7F && (int)self <= 0x9F); }
	public static int GetHashCode(char8 self) { return (int)self; }
	public static bool Equals(char8 self, char8 other) { return self == other; }
	public static void ToString(char8 self, String outStr) { outStr.Append(self); }
}

struct Char16 {
	public static int GetHashCode(char16 self) { return (int)self; }
	public static bool Equals(char16 self, char16 other) { return self == other; }
	public static void ToString(char16 self, String outStr) { NumberFormat.AppendChar32(outStr, (uint32)self); }
}

struct Char32 {
	public static int GetHashCode(char32 self) { return (int)self; }
	public static bool Equals(char32 self, char32 other) { return self == other; }
	public static void ToString(char32 self, String outStr) { NumberFormat.AppendChar32(outStr, (uint32)self); }
}
