// expect: 0
// N36: a program's own types may have the names of the corlib's. The program
// means its own; the corlib's code, the compiler's uses (`String` for a
// literal, `Range` for `0..<n`) and `System.X` stay on the corlib's.
using System;
using System.Collections;

class Pool {
	public int mWater = 3;
	public static int sCount = 40;
	public int Fill(int n) { mWater += n; return mWater; }
}
struct Range { public int mLow, mHigh; public int Width => mHigh - mLow; }
struct Index { public int mAt; }
struct Span<T> { public T mFrom, mTo; }
class List<T> {
	public T mHead;
	public List<T> mNext;
	public this(T head, List<T> next) { mHead = head; mNext = next; }
	public ~this() { delete mNext; }
	public int Count { get { return 1 + (mNext == null ? 0 : mNext.Count); } }
}
class Dictionary<K, V> { public K mKey; public V mValue; public int Count = 99; }
enum Option<T> { case Nothing; case Just(T v); }
enum Result<T> { case Fine(T v); case Bad; public T Or(T d) { if (this case .Fine(let v)) return v; return d; } }
enum Type { case Grass, Water, Fire; }
class Console { public static int sLines; public static void WriteLine(System.StringView s) { sLines += s.Length; } }
class Math { public static int Max(int a, int b) { return 1000 + a + b; } }
class File { public String mName = new String("a.txt") ~ delete _; }
class Path { public List<int> mSteps; }
struct Handle { public uint32 mId; }
class Runtime { public int mMinutes = 90; }
class Environment { public int mTrees = 7; }
interface IEnumerator<T> { int Odd(); }
class Counter : IEnumerator<int> { public int Odd() { return 5; } }
struct Nullable<T> { public T mT; public int Two => 2; }
class StringView { public int mEyes = 2; }
delegate int Action(int a);
class Compiler { public int mPhases = 4; }
class Internal { public int mRank; }
class Attribute { public int mStrength = 18; }
struct FieldInfo { public int mAcres; }

// A member named like the type: `Pool.Fill` is the member's, `Pool.sCount`
// the type's.
class House {
	public Pool Pool { get; set; }
	public Type Type;
	public int Go() {
		Pool = new Pool();
		defer delete Pool;
		Type = .Fire;
		return Pool.Fill(1) + Pool.sCount + (Type == .Fire ? 100 : 0) + (Type == Type.Fire ? 1000 : 0);
	}
}
enum Kind { Pool, Type, List }

class Program {
	public static int32 Main() {
		int32 bad = 0;

		Pool p = scope Pool();
		if (p.Fill(4) != 7 || Pool.sCount != 40) { bad |= 1; }
		Range r = .() { mLow = 2, mHigh = 9 };
		Index ix = .() { mAt = 1 };
		int sum = 0;
		for (int i in 0 ..< 5) { sum += i; }
		for (int i in 0 ... 5) { sum += i; }
		if (r.Width != 7 || sum != 25 || ix.mAt != 1) { bad |= 2; }

		List<int> l = scope List<int>(1, new List<int>(2, null));
		if (l.Count != 2 || l.mNext.mHead != 2) { bad |= 4; }
		System.Collections.List<int> cl = scope System.Collections.List<int>();
		cl.Add(5); cl.Add(6);
		int[] arr = scope int[] (1, 2, 3, 4);
		let part = arr[1...2];
		if (cl.Count != 2 || cl[^1] != 6 || part.Length != 2 || part[1] != 3) { bad |= 8; }

		let d = scope Dictionary<int, String>();
		d.mKey = 4; d.mValue = "four";
		if (d.Count != 99 || d.mValue != "four") { bad |= 16; }
		Option<int> o = .Just(8);
		int got = 0;
		if (o case .Just(let v)) { got = v; }
		Result<int> f = .Fine(3);
		if (got != 8 || f.Or(1) != 3 || Result<int>.Bad.Or(6) != 6) { bad |= 32; }
		// The corlib's Result, by the corlib.
		if (int.Parse("12").Value != 12 || int.Parse("zz") case .Ok) { bad |= 64; }

		Type t = .Water;
		if (t != .Water || (int)Type.Fire != 2 || typeof(Pool) == typeof(Range)) { bad |= 128; }
		Console.WriteLine("four");
		if (Console.sLines != 4 || Math.Max(1, 2) != 1003) { bad |= 256; }
		File file = scope File();
		Path path = scope Path();
		path.mSteps = l;
		Handle h = .() { mId = 9 };
		if (file.mName != "a.txt" || path.mSteps.Count != 2 || h.mId != 9) { bad |= 512; }
		if (scope Runtime().mMinutes + scope Environment().mTrees + scope StringView().mEyes != 99) { bad |= 1024; }
		Counter c = scope Counter();
		IEnumerator<int> ic = c;
		Nullable<int> nn = .() { mT = 4 };
		int? real = 11;
		if (ic.Odd() != 5 || nn.Two != 2 || nn.mT != 4 || !real.HasValue || real.Value != 11) { bad |= 2048; }
		Action a = scope (x) => x * 2;
		if (a(21) != 42 || scope Compiler().mPhases != 4 || scope Attribute().mStrength != 18) { bad |= 4096; }
		House house = scope House();
		if (house.Go() != 1144) { bad |= 8192; }

		// The names are as written.
		String s = scope String();
		s.Append(typeof(Pool).GetName());
		if (s != "Pool" || nameof(Pool) != "Pool") { bad |= 16384; }
		s.Clear();
		s.AppendF($"{Pool.sCount} {p.mWater} {Math.Max(0, 1)}");
		if (s != "40 7 1001" || (int)Kind.List != 2) { bad |= 32768; }
		Span<int> sp = .() { mFrom = 1, mTo = 2 };
		FieldInfo fi = .() { mAcres = 3 };
		Internal inn = scope Internal();
		if (sp.mTo + fi.mAcres + inn.mRank != 5) { bad |= 65536; }
		return bad;
	}
}
