// NewBF corlib — System.Numerics: float4, int32_4, bool4 (N35).
//
// The four-lane vectors of BeefLibs corlib Numerics (MIT, Copyright (c) 2019
// BeefyTech LLC), as ordinary structs: the operators work lane by lane in
// Beef, where upstream's are vector intrinsics (LLVM may still vectorize
// them). Left out: v128, the estimates, FusedMultiplyAdd and the shuffles but
// WZYX. The compiler parses this file only for a program that names one of
// these types. The operators are generated text: keep the pattern.

struct bool4
{
	public bool x;
	public bool y;
	public bool z;
	public bool w;
	public this() { this = default; }
	public this(bool x, bool y, bool z, bool w) { this.x = x; this.y = y; this.z = z; this.w = w; }
	public bool this[int i]
	{
		get { return i == 0 ? this.x : i == 1 ? this.y : i == 2 ? this.z : this.w; }
		set mut
		{
			if (i == 0) { this.x = value; }
			else if (i == 1) { this.y = value; }
			else if (i == 2) { this.z = value; }
			else { this.w = value; }
		}
	}
	public static bool Any(bool4 v) { return v.x || v.y || v.z || v.w; }
	public static bool All(bool4 v) { return v.x && v.y && v.z && v.w; }
	/// Bit 0 is x, bit 3 is w.
	public static int MoveMask(bool4 v) { return (v.x ? 1 : 0) | (v.y ? 2 : 0) | (v.z ? 4 : 0) | (v.w ? 8 : 0); }
	public static bool4 operator&(bool4 a, bool4 b) { return .(a.x & b.x, a.y & b.y, a.z & b.z, a.w & b.w); }
	public static bool4 operator|(bool4 a, bool4 b) { return .(a.x | b.x, a.y | b.y, a.z | b.z, a.w | b.w); }
	public static bool4 operator^(bool4 a, bool4 b) { return .(a.x ^ b.x, a.y ^ b.y, a.z ^ b.z, a.w ^ b.w); }
	public static bool4 operator!(bool4 a) { return .(!a.x, !a.y, !a.z, !a.w); }
}

struct float4
{
	public float x;
	public float y;
	public float z;
	public float w;
	public this() { this = default; }
	public this(float x, float y, float z, float w) { this.x = x; this.y = y; this.z = z; this.w = w; }
	public float this[int i]
	{
		get { return i == 0 ? this.x : i == 1 ? this.y : i == 2 ? this.z : this.w; }
		set mut
		{
			if (i == 0) { this.x = value; }
			else if (i == 1) { this.y = value; }
			else if (i == 2) { this.z = value; }
			else { this.w = value; }
		}
	}
	public float4 WZYX
	{
		get { return .(this.w, this.z, this.y, this.x); }
		set mut { float4 v = value; this.w = v.x; this.z = v.y; this.y = v.z; this.x = v.w; }
	}
	public static float4 operator+(float4 a, float4 b) { return .(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w); }
	public static float4 operator+(float4 a, float b) { return .(a.x + b, a.y + b, a.z + b, a.w + b); }
	public static float4 operator+(float a, float4 b) { return .(a + b.x, a + b.y, a + b.z, a + b.w); }
	public static float4 operator-(float4 a, float4 b) { return .(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w); }
	public static float4 operator-(float4 a, float b) { return .(a.x - b, a.y - b, a.z - b, a.w - b); }
	public static float4 operator-(float a, float4 b) { return .(a - b.x, a - b.y, a - b.z, a - b.w); }
	public static float4 operator*(float4 a, float4 b) { return .(a.x * b.x, a.y * b.y, a.z * b.z, a.w * b.w); }
	public static float4 operator*(float4 a, float b) { return .(a.x * b, a.y * b, a.z * b, a.w * b); }
	public static float4 operator*(float a, float4 b) { return .(a * b.x, a * b.y, a * b.z, a * b.w); }
	public static float4 operator/(float4 a, float4 b) { return .(a.x / b.x, a.y / b.y, a.z / b.z, a.w / b.w); }
	public static float4 operator/(float4 a, float b) { return .(a.x / b, a.y / b, a.z / b, a.w / b); }
	public static float4 operator/(float a, float4 b) { return .(a / b.x, a / b.y, a / b.z, a / b.w); }
	public static float4 operator%(float4 a, float4 b) { return .(a.x % b.x, a.y % b.y, a.z % b.z, a.w % b.w); }
	public static float4 operator%(float4 a, float b) { return .(a.x % b, a.y % b, a.z % b, a.w % b); }
	public static float4 operator%(float a, float4 b) { return .(a % b.x, a % b.y, a % b.z, a % b.w); }
	public static bool4 operator==(float4 a, float4 b) { return .(a.x == b.x, a.y == b.y, a.z == b.z, a.w == b.w); }
	public static bool4 operator==(float4 a, float b) { return .(a.x == b, a.y == b, a.z == b, a.w == b); }
	public static bool4 operator!=(float4 a, float4 b) { return .(a.x != b.x, a.y != b.y, a.z != b.z, a.w != b.w); }
	public static bool4 operator!=(float4 a, float b) { return .(a.x != b, a.y != b, a.z != b, a.w != b); }
	public static bool4 operator<(float4 a, float4 b) { return .(a.x < b.x, a.y < b.y, a.z < b.z, a.w < b.w); }
	public static bool4 operator<(float4 a, float b) { return .(a.x < b, a.y < b, a.z < b, a.w < b); }
	public static bool4 operator<=(float4 a, float4 b) { return .(a.x <= b.x, a.y <= b.y, a.z <= b.z, a.w <= b.w); }
	public static bool4 operator<=(float4 a, float b) { return .(a.x <= b, a.y <= b, a.z <= b, a.w <= b); }
	public static bool4 operator>(float4 a, float4 b) { return .(a.x > b.x, a.y > b.y, a.z > b.z, a.w > b.w); }
	public static bool4 operator>(float4 a, float b) { return .(a.x > b, a.y > b, a.z > b, a.w > b); }
	public static bool4 operator>=(float4 a, float4 b) { return .(a.x >= b.x, a.y >= b.y, a.z >= b.z, a.w >= b.w); }
	public static bool4 operator>=(float4 a, float b) { return .(a.x >= b, a.y >= b, a.z >= b, a.w >= b); }
	public static float4 operator-(float4 a) { return .(-a.x, -a.y, -a.z, -a.w); }
	public static float4 Select(bool4 m, float4 a, float4 b) { return .(m.x ? a.x : b.x, m.y ? a.y : b.y, m.z ? a.z : b.z, m.w ? a.w : b.w); }
	public static float4 Min(float4 a, float4 b) { return .(a.x < b.x ? a.x : b.x, a.y < b.y ? a.y : b.y, a.z < b.z ? a.z : b.z, a.w < b.w ? a.w : b.w); }
	public static float4 Max(float4 a, float4 b) { return .(a.x > b.x ? a.x : b.x, a.y > b.y ? a.y : b.y, a.z > b.z ? a.z : b.z, a.w > b.w ? a.w : b.w); }
	public static float4 Abs(float4 v) { return .(Math.Abs(v.x), Math.Abs(v.y), Math.Abs(v.z), Math.Abs(v.w)); }
	public static float4 Sqrt(float4 v) { return .(Math.Sqrt(v.x), Math.Sqrt(v.y), Math.Sqrt(v.z), Math.Sqrt(v.w)); }
	public static float4 RSqrt(float4 v) { return 1.0f / float4.Sqrt(v); }
	public static float4 Load(float* p) { return .(p[0], p[1], p[2], p[3]); }
	public void Store(float* p) { p[0] = this.x; p[1] = this.y; p[2] = this.z; p[3] = this.w; }
}

struct int32_4
{
	public int32 x;
	public int32 y;
	public int32 z;
	public int32 w;
	public this() { this = default; }
	public this(int32 x, int32 y, int32 z, int32 w) { this.x = x; this.y = y; this.z = z; this.w = w; }
	public int32 this[int i]
	{
		get { return i == 0 ? this.x : i == 1 ? this.y : i == 2 ? this.z : this.w; }
		set mut
		{
			if (i == 0) { this.x = value; }
			else if (i == 1) { this.y = value; }
			else if (i == 2) { this.z = value; }
			else { this.w = value; }
		}
	}
	public int32_4 WZYX
	{
		get { return .(this.w, this.z, this.y, this.x); }
		set mut { int32_4 v = value; this.w = v.x; this.z = v.y; this.y = v.z; this.x = v.w; }
	}
	public static int32_4 operator+(int32_4 a, int32_4 b) { return .(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w); }
	public static int32_4 operator+(int32_4 a, int32 b) { return .(a.x + b, a.y + b, a.z + b, a.w + b); }
	public static int32_4 operator+(int32 a, int32_4 b) { return .(a + b.x, a + b.y, a + b.z, a + b.w); }
	public static int32_4 operator-(int32_4 a, int32_4 b) { return .(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w); }
	public static int32_4 operator-(int32_4 a, int32 b) { return .(a.x - b, a.y - b, a.z - b, a.w - b); }
	public static int32_4 operator-(int32 a, int32_4 b) { return .(a - b.x, a - b.y, a - b.z, a - b.w); }
	public static int32_4 operator*(int32_4 a, int32_4 b) { return .(a.x * b.x, a.y * b.y, a.z * b.z, a.w * b.w); }
	public static int32_4 operator*(int32_4 a, int32 b) { return .(a.x * b, a.y * b, a.z * b, a.w * b); }
	public static int32_4 operator*(int32 a, int32_4 b) { return .(a * b.x, a * b.y, a * b.z, a * b.w); }
	public static int32_4 operator/(int32_4 a, int32_4 b) { return .(a.x / b.x, a.y / b.y, a.z / b.z, a.w / b.w); }
	public static int32_4 operator/(int32_4 a, int32 b) { return .(a.x / b, a.y / b, a.z / b, a.w / b); }
	public static int32_4 operator/(int32 a, int32_4 b) { return .(a / b.x, a / b.y, a / b.z, a / b.w); }
	public static int32_4 operator%(int32_4 a, int32_4 b) { return .(a.x % b.x, a.y % b.y, a.z % b.z, a.w % b.w); }
	public static int32_4 operator%(int32_4 a, int32 b) { return .(a.x % b, a.y % b, a.z % b, a.w % b); }
	public static int32_4 operator%(int32 a, int32_4 b) { return .(a % b.x, a % b.y, a % b.z, a % b.w); }
	public static int32_4 operator&(int32_4 a, int32_4 b) { return .(a.x & b.x, a.y & b.y, a.z & b.z, a.w & b.w); }
	public static int32_4 operator&(int32_4 a, int32 b) { return .(a.x & b, a.y & b, a.z & b, a.w & b); }
	public static int32_4 operator&(int32 a, int32_4 b) { return .(a & b.x, a & b.y, a & b.z, a & b.w); }
	public static int32_4 operator|(int32_4 a, int32_4 b) { return .(a.x | b.x, a.y | b.y, a.z | b.z, a.w | b.w); }
	public static int32_4 operator|(int32_4 a, int32 b) { return .(a.x | b, a.y | b, a.z | b, a.w | b); }
	public static int32_4 operator|(int32 a, int32_4 b) { return .(a | b.x, a | b.y, a | b.z, a | b.w); }
	public static int32_4 operator^(int32_4 a, int32_4 b) { return .(a.x ^ b.x, a.y ^ b.y, a.z ^ b.z, a.w ^ b.w); }
	public static int32_4 operator^(int32_4 a, int32 b) { return .(a.x ^ b, a.y ^ b, a.z ^ b, a.w ^ b); }
	public static int32_4 operator^(int32 a, int32_4 b) { return .(a ^ b.x, a ^ b.y, a ^ b.z, a ^ b.w); }
	public static bool4 operator==(int32_4 a, int32_4 b) { return .(a.x == b.x, a.y == b.y, a.z == b.z, a.w == b.w); }
	public static bool4 operator==(int32_4 a, int32 b) { return .(a.x == b, a.y == b, a.z == b, a.w == b); }
	public static bool4 operator!=(int32_4 a, int32_4 b) { return .(a.x != b.x, a.y != b.y, a.z != b.z, a.w != b.w); }
	public static bool4 operator!=(int32_4 a, int32 b) { return .(a.x != b, a.y != b, a.z != b, a.w != b); }
	public static bool4 operator<(int32_4 a, int32_4 b) { return .(a.x < b.x, a.y < b.y, a.z < b.z, a.w < b.w); }
	public static bool4 operator<(int32_4 a, int32 b) { return .(a.x < b, a.y < b, a.z < b, a.w < b); }
	public static bool4 operator<=(int32_4 a, int32_4 b) { return .(a.x <= b.x, a.y <= b.y, a.z <= b.z, a.w <= b.w); }
	public static bool4 operator<=(int32_4 a, int32 b) { return .(a.x <= b, a.y <= b, a.z <= b, a.w <= b); }
	public static bool4 operator>(int32_4 a, int32_4 b) { return .(a.x > b.x, a.y > b.y, a.z > b.z, a.w > b.w); }
	public static bool4 operator>(int32_4 a, int32 b) { return .(a.x > b, a.y > b, a.z > b, a.w > b); }
	public static bool4 operator>=(int32_4 a, int32_4 b) { return .(a.x >= b.x, a.y >= b.y, a.z >= b.z, a.w >= b.w); }
	public static bool4 operator>=(int32_4 a, int32 b) { return .(a.x >= b, a.y >= b, a.z >= b, a.w >= b); }
	public static int32_4 operator~(int32_4 a) { return .(~a.x, ~a.y, ~a.z, ~a.w); }
	public static int32_4 operator-(int32_4 a) { return .(-a.x, -a.y, -a.z, -a.w); }
	// A count outside 0..31 fills with the sign (>>) or zero (<<).
	public static int32_4 operator>>(int32_4 a, int n)
	{
		int32 k = (n < 0 || n > 31) ? 31 : (int32)n;
		return .(a.x >> k, a.y >> k, a.z >> k, a.w >> k);
	}
	public static int32_4 operator<<(int32_4 a, int n)
	{
		if (n < 0 || n > 31) { return .(0, 0, 0, 0); }
		int32 k = (int32)n;
		return .(a.x << k, a.y << k, a.z << k, a.w << k);
	}
}
