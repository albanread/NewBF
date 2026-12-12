// expect: 0
// N35: which operator an expression takes: the overloads of both operands'
// types, `[Commutable]`, a comparison's opposite, `ref` operands, `&+`,
// generic operators, `operator++`, `operator+=`, conversions (implicit and
// explicit, by the nearest number type), constant strings.
using System;
struct A {
	public int mA;
	public this(int a) { mA = a; }
	public static A operator+(A l, A r) => .(l.mA + r.mA);
	public static A operator++(A v) => .(v.mA + 1);
	[Commutable] public static bool operator<(A l, B r) => l.mA < r.mB;
}
struct B {
	public int mB;
	public this(int b) { mB = b; }
	public static A operator+(A a, B b) => .(a.mA + b.mB + 1000);
	public void operator++() mut { mB++; }
}
struct H {
	public static int operator+(H l, int r) => 1;
	public static int operator+(int l, H r) => 2;
	[Commutable] public static int operator+(H l, float r) => 3;
	public static int operator&+(H l, int r) => 4;
	[Commutable] public static int operator&+(H l, float r) => 6;
}
struct G : this(int a) {
	public static G operator+(ref G l, ref G r) { l.a += 1000; r.a += 1000; return .(l.a + r.a); }
	public static implicit operator int(ref G v) => v.a;
}
struct Box<T> {
	public T mVal;
	public static T operator+<T2>(Box<T> l, T2 r) where T : operator T + T2 { return l.mVal + r; }
}
struct Vec {
	public float mX;
	public this(float x) { mX = x; }
	public void operator+=(Vec r) mut { mX += r.mX; }
	public void operator*=(Vec r) mut { mX *= r.mX; }
}
class Text {
	public String mText = new .() ~ delete _;
	public void operator+=(StringView v) { mText.Append(v); }
}
struct N : int32 {
	public static int8 operator implicit(Self s) => 12;
	public static int16 operator implicit(Self s) => 23;
}
struct J {
	public int mVal;
	public static int16 operator implicit(Self s) => 23;
	public static int32 operator explicit(Self s) => 34;
	public static Self operator explicit(int8 v) => .() { mVal = 45 };
	public static Self operator implicit(int16 v) => .() { mVal = 56 };
}
struct Key { public int mId; public int mTag; public this(int i, int t) { mId = i; mTag = t; } public static bool operator==(Key l, Key r) => l.mId == r.mId; }
enum Other { X, Y, Z }
enum One { case P; case Q; public static explicit operator Other(Self s) => .Y; }
class Program {
	const String cD = "D";
	public static int32 Main() {
		A a = .(1); B b = .(11);
		if ((a + b).mA != 1012 || (a + a).mA != 2) return 1;
		if (!(a < b) || a >= b || !(b > a) || b <= a) return 2;
		A old = a++;
		if (old.mA != 1 || (++a).mA != 3) return 3;
		B b1 = b++; ++b;
		if (b1.mB != 11 || b.mB != 13) return 4;
		a += .(100);
		if (a.mA != 103) return 5;
		H h = default;
		if (h + 1 != 1 || 1 + h != 2 || h + 1.0f != 3 || 1.0f + h != 3) return 6;
		if ((h &+ 1) != 4 || (h &+ 1.0f) != 6 || (2.0f &+ h) != 6) return 7;
		G g = .(1), k = .(2);
		G m = g + k;
		if (g.a != 1001 || k.a != 1002 || m.a != 2003 || g + 1 != 1002) return 8;
		Box<int32> x; x.mVal = 100;
		int32 s = x + (int16)40;
		if (s != 140) return 9;
		Vec v = .(2); v += .(3); v *= .(4);
		if (v.mX != 20) return 10;
		Text t = scope .(); t += "ab"; t += "cd";
		if (t.mText != "abcd") return 11;
		N n = (.)123;
		int32 i = n; int16 w = n; int8 z = n; float f = n;
		if (i != 23 || w != 23 || z != 12 || f != 23 || (int32)n != 123 || (float)n != 123 || (int8)n != 12) return 12;
		J j = default;
		int32 ji = j; J fromImplicit = w; J fromExplicit = (.)z;
		if (ji != 23 || (int32)j != 34 || fromImplicit.mVal != 56 || fromExplicit.mVal != 45) return 13;
		Key p = .(1, 2), q = .(1, 3);
		if (p != q || !(p == q) || p === q || !(p !== q)) return 14;
		One o = .P;
		if ((Other)o != .Y) return 15;
		const String cAB = "A" + "B";
		const String cAll = cAB + "C" + cD;
		if (cAll != "ABCD" || cAll !== "ABCD") return 16;
		String str = scope String("ABCD");
		let tup = (str, 1);
		if (tup != (cAll, 1) || tup === (cAll, 1)) return 17;
		return 0;
	}
}
