// expect: 0
// N39: what must stay allowed beside beef-tests/refuse-corpus: conversions
// without a cast, changes, uses and ways out that upstream takes.
using System;
using System.Collections;

interface IThing { int Get(); }
class Animal { protected int mBones = 3; public int Bones => mBones; }
class Dog : Animal, IThing { public int Get() { mBones = 4; return mBones; } }
enum Colour { Red, Green }
enum Shape { case Dot; case Line(int len); }
struct Metres { public int v; public this(int n) { v = n; } public static implicit operator Metres(int n) { return .(n); } public static implicit operator int(Metres m) { return m.v; } }
struct Point { public int x; public int y; public this(int a, int b) { x = a; y = b; } public void Move() mut { x++; } }
class Box<T> { public T mV; public this(T v) { mV = v; } }
class Program {
	const int cWide = 200;
	const bool cNever = false;
	static int Order(int n) => n;
	static int64 Wide(int32 n) => n;
	static Result<int> Parse(bool b) { if (b) return 4; return .Err; }
	static Result<void> Close() { return .Ok; }
	static int Name(Colour c) { switch (c) { case .Red: return 1; case .Green: return 2; } }
	static int Size(Shape s) { switch (s) { case .Dot: return 0; case .Line(let n): return n; } }
	static int Fatal(int n) { if (n > 0) return n; Runtime.FatalError("no"); }
	static int Forever() { int i = 0; while (true) { i++; if (i > 3) return i; } }
	static int Broken() { int i = 0; repeat { i++; } while (i < 3); return i; }
	static void Get(out int n, bool b) { if (b) { n = 1; return; } n = 2; }
	static int Never(int n) { switch (n) { case 0: if (cNever) break; return 1; default: return 2; } }
	static int Copy(int n) { var n; n += 2; return n; }
	static Object Any(int n) { return (n > 0) ? (Object)scope:: String("x") : null; }

	public static int32 Main() {
		int8 a8 = 100; int16 a16 = a8; int32 a32 = a16; int64 a64 = a32; int a = a64; a64 = a;
		uint8 u8 = 200; uint16 u16 = u8; uint32 u32 = u16; a32 = u16; a = u32; uint64 u64 = u32; uint u = u64;
		u8 = cWide; u8 = 0xFF; a8 = -128; char8 c8 = 'a'; char16 c16 = c8; char32 c32 = c16; c8 = 0;
		float f = a; double d = f; d = a; f = 1; f = 1.5f; f += 2; d *= 2;
		a += a32; a32 += 5; a32 <<= 2; u8 |= 1; u8 = u8 | 2; u64 = 0xFFFFFFFFFFFFFFFF; a = 0x99999999 >> 4;
		c8 = 'a' + 2; int letter = 'c' - 'a'; c8 += 1; a = letter;
		Colour c = 0; c = .Green; c = default;
		Metres m = 4; a = m; m = a;
		int* p = &a; void* vp = p; p = null; int* q = new int[2]*; q[0] = 3; q++; q--; delete q;
		char8* text = "abc"; String s = scope String("abc"); StringView v = s; v = "abc"; text = s;
		Object o = s; o = a; o = null; o = c;
		Dog dog = scope Dog(); Animal an = dog; IThing t = dog; t = null; an = null;
		int? maybe = null; maybe = 4; if (maybe.HasValue) a = maybe.Value;
		int[] arr = scope int[](1, 2, 3); Span<int> sp = arr; a = arr[c8 - 'd'];
		(int, float) tup = (1, 2); var (x, y) = tup; x++; y++;
		Point pt = .(1, 2); pt.Move(); let pt2 = new Point(1, 2); pt2.x = 4; pt2.Move(); delete pt2;
		delegate int(int) dg = scope (n) => n + 1; function int(int) fn = => Order; a = dg(2) + fn(3);
		let bx = scope Box<int32>(4); bx.mV = 5; a = bx.mV;
		Result<int> r = Parse(true); a = r; a = Parse(true); if (r case .Ok(let got)) a = got;
		bool b = a > 3 && !(s == v) || s != null; b |= true; b ^= false;
		if (Wide(a32) < 0 || Order('b' - 'a') != 1) return 1;
		int later; if (b) later = 1; else later = 2;
		int both; if (a < 0) return 2; else both = 3;
		int swi; switch (later) { case 1: swi = 1; default: swi = 2; }
		int inLoop; repeat { inLoop = 4; } while (inLoop < 3);
		Get(var g1, true); int g2; Get(out g2, false);
		int short; if (a > 100 || Try2(out short)) { }
		Point byField; byField.x = 1; byField.y = 2; Point whole = byField;
		int i, j; i = j = 0; u8 = 0; a32 = i == 0 ? 1 : 2; uint8 tern = b ? 1 : 2;
		List<String> l = scope .(); l.Add(s); for (var item in l) { item = "q"; }
		for (int k = 0, n = 3; k < n; k++) { n--; }
		if (Name(.Red) + Size(.Line(4)) + Fatal(1) + Forever() + Broken() + Never(0) != 14) return 3;
		if (Copy(1) != 3 || g1 + g2 != 3 || both + swi + inLoop + later != 9) return 4;
		if (whole.x + whole.y != 3 || dog.Get() != 4 || tern != 1) return 5;
		if (Any(0) != null || Any(1) == null) return 6;
		return 0;
	}
	static bool Try2(out int n) { n = 4; return true; }
}
