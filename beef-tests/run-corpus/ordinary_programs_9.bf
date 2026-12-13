// expect: 0
// ordinary programs: jagged arrays, iterators, stacks, JSON, registries, worlds, fixed point
using System.Collections;
using System;

namespace P1
{
	class Program { static void Print(String o, int[][] t) { for (let r in t) { for (let v in r) { if (@v.Index > 0) o.Append(' '); v.ToString(o); } o.Append('\n'); } } public static int RunAll() { int[][] t = scope int[4][]; for (int i < t.Count) { t[i] = scope:: int[i + 1]; t[i][0] = t[i][i] = 1; for (int j = 1; j < i; j++) t[i][j] = t[i - 1][j - 1] + t[i - 1][j]; } let o = scope String(); Print(o, t); return o == "1\n1 1\n1 2 1\n1 3 3 1\n" ? 0 : 1; } }
}

namespace P2
{
	class Program { static bool IsPrime(int n) { if (n < 2) return false; for (int i = 2; i * i <= n; i++) if (n % i == 0) return false; return true; } static IEnumerable<int> None() => null; struct Primes : IEnumerable<int>, IEnumerator<int> { int mAt; int mMax; public this(int m) { mAt = 1; mMax = m; } public Primes GetEnumerator() => this; public Result<int> GetNext() mut { while (++mAt <= mMax) if (IsPrime(mAt)) return mAt; return .Err; } } public static int RunAll() { int s = 0; for (let p in Primes(20)) s += p; return s - 77; } }
}

namespace P3
{
	class Stack2<T> { T[] mA = new T[2] ~ delete _; int mN; public int Count => mN; public void Push(T t) { if (mN == mA.Count) { let n = new T[mN * 2]; mA.CopyTo(n); delete mA; mA = n; } mA[mN++] = t; } public Result<T> Pop() { if (mN == 0) return .Err; return mA[--mN]; } public ref T Top => ref mA[mN - 1]; } class Program { static int Rpn(StringView s) { let st = scope Stack2<int>(); for (let t in s.Split(' ', .RemoveEmptyEntries)) { switch (t) { case "+": let b = st.Pop().Value; st.Top += b; case "*": let b = st.Pop().Value; st.Top *= b; case "-": let b = st.Pop().Value; st.Top -= b; default: st.Push(int.Parse(t)); } } return st.Pop(); } public static int RunAll() { return Rpn("3 4 +  2 * 5 -") - 9; } }
}

namespace P4
{
	class Program { enum Json { case Null; case Bool(bool b); case Num(double d); case Str(String s); case Arr(List<Json> l); public void Dispose() { switch (this) { case .Str(let s): delete s; case .Arr(let l): for (var x in l) x.Dispose(); delete l; default: } } public override void ToString(String o) { switch (this) { case .Null: o.Append("null"); case .Bool(let b): o.Append(b ? "true" : "false"); case .Num(let d): d.ToString(o); case .Str(let s): o.AppendF("\"{}\"", s); case .Arr(let l): o.Append('['); for (let x in l) { if (@x.Index > 0) o.Append(','); x.ToString(o); } o.Append(']'); } } } public static int RunAll() { Json j = .Arr(new .() { .Null, .Bool(true), .Num(1.5), .Str(new .("hi")), .Arr(new .()) }); defer j.Dispose(); let o = scope String(); j.ToString(o); Console.WriteLine(o); return o == "[null,true,1.5,\"hi\",[]]" ? 0 : 1; } }
}

namespace P5
{
	class Reg { static Dictionary<StringView, function int(int)> sF = new .() ~ delete _; public static void Add(StringView n, function int(int) f) { sF[n] = f; } public static Result<int> Call(StringView n, int v) { if (sF.TryGetValue(n, let f)) return f(v); return .Err; } } class Program { static int Dbl(int x) => x * 2; public static int RunAll() { Reg.Add("d", => Dbl); Reg.Add("n", (x) => -x); if (Reg.Call("q", 1) case .Ok) return 1; return Reg.Call("d", 4).Value + Reg.Call("n", 8); } }
}

namespace P6
{
	class Program { static void Fill(Span<char8> s, char8 c) { for (int i < s.Length) s[i] = c; } static int Count(Span<char8> s, char8 c) { int n = 0; for (let x in s) if (x == c) n++; return n; } public static int RunAll() { char8[8] b = .('a', ); Fill(Span<char8>(&b[2], 3), 'x'); var sp = Span<char8>(&b, 8); let s = scope String(&b, 5); return Count(b, 'x') - 3 + Count(sp.Slice(3), 'x') - 2 + (s[2] == 'x' && s[0] == 'a' && s[1] == 0 ? 0 : 1) + sp.Length - 8; } }
}

namespace P7
{
	class Entity { public int mId; public bool mDead; static int sNext; public this() { mId = sNext++; } public virtual void Update(World w) { } } class Mob : Entity { int mHp = 3; public override void Update(World w) { if (--mHp == 0) { mDead = true; w.Spawn(new Entity()); } } } class World { List<Entity> mE = new .() ~ DeleteContainerAndItems!(_); List<Entity> mNew = new .() ~ delete _; public int Count => mE.Count; public void Spawn(Entity e) => mNew.Add(e); public void Tick() { for (let e in mE) e.Update(this); for (let e in mE) if (e.mDead) { @e.Remove(); delete e; } mE.AddRange(mNew); mNew.Clear(); } public T Find<T>() where T : Entity { for (let e in mE) if (let t = e as T) return t; return null; } } class Program { public static int RunAll() { let w = scope World(); w.Spawn(new Mob()); w.Spawn(new Mob()); for (int i < 4) w.Tick(); return w.Count - 2 + (w.Find<Mob>() == null ? 0 : 1) + w.Find<Entity>().mId - 2; } }
}

namespace P8
{
	struct Fixed : IHashable { int32 mV; const int32 One = 1 << 8; public static Fixed Zero => default; public static implicit operator Fixed(int32 v) { Fixed f; f.mV = v * One; return f; } public static explicit operator int32(Fixed f) => f.mV / One; public static Fixed operator+(Fixed a, Fixed b) { Fixed r; r.mV = a.mV + b.mV; return r; } public static Fixed operator*(Fixed a, Fixed b) { Fixed r; r.mV = (int32)(((int64)a.mV * b.mV) >> 8); return r; } public static Fixed operator-(Fixed a) { var a; a.mV = -a.mV; return a; } public static int operator<=>(Fixed a, Fixed b) => a.mV <=> b.mV; public int GetHashCode() => mV; public override void ToString(String s) => s.AppendF("{}", (float)mV / One); } class Program { public static int RunAll() { Fixed a = 3, b = 2; let c = a * b + -a; let m = c > b ? c : b; return (int32)m - 3 + (c.ToString(.. scope .()) == "3" ? 0 : 1) + (a == 3 ? 0 : 1) + (a >= b && b < a ? 0 : 1); } }
}

namespace P9
{
	class Program { static int Find(int[] a, int v) { int lo = 0, hi = a.Count - 1; while (lo <= hi) { let mid = lo + (hi - lo) / 2; switch (a[mid] <=> v) { case 0: return mid; case -1: lo = mid + 1; default: hi = mid - 1; } } return ~lo; } public static int RunAll() { let a = scope int[](1, 3, 5, 7); let i = Find(a, 5); let j = Find(a, 4); let k = Array.BinarySearch(a, 7); return i - 2 + ~j - 2 + k - 3; } }
}

namespace P10
{
	class Program { static int Work(out String err) { err = null; let a = new int[3]; defer { delete a; } for (int i < 3) { a[i] = i; if (a[i] == 2) { err = "two"; return -1; } } return 0; } static bool TryF(int n, out int r, out String why) { if (n < 0) { r = 0; why = "neg"; return false; } r = n * n; why = null; return true; } public static int RunAll() { let w = Work(let e); if (!TryF(-1, let r, let y) && y == "neg") { if (TryF(3, var q, ?)) return q - 9 + w + 1 + r + (e == "two" ? 0 : 1); } return 5; } }
}

namespace P11
{
	abstract class Handler { protected Handler mNext; public Handler Then(Handler n) { mNext = n; return n; } public virtual int Handle(int r) => mNext?.Handle(r) ?? -1; } class Even : Handler { public override int Handle(int r) { if (r % 2 == 0) return r / 2; return base.Handle(r); } } class Big : Handler { protected int mMin; public this(int m) : base() { mMin = m; } public override int Handle(int r) { if (r > mMin) return r * 2; return base.Handle(r); } } class Program { public static int RunAll() { let a = scope Even(); let b = scope Big(10); a.Then(b); return a.Handle(4) - 2 + a.Handle(11) - 22 + a.Handle(3) + 1; } }
}

namespace P12
{
	class Program { static double Integrate(delegate double(double) f, double a, double b, int n = 100) { let h = (b - a) / n; double s = 0.5 * (f(a) + f(b)); for (int i = 1; i < n; i++) s += f(a + i * h); return s * h; } static double Newton(function double(double) f, function double(double) d, double x0) { var x = x0; for (int i < 20) { let dx = f(x) / d(x); x -= dx; if (Math.Abs(dx) < 1e-12) break; } return x; } public static int RunAll() { double k = 2; let a = Integrate(scope (x) => k * x, 0, 3); let r = Newton((x) => x * x - 2, (x) => 2 * x, 1); return Math.Abs(a - 9) < 1e-9 && Math.Abs(r * r - 2) < 1e-9 && (int)Math.Round(r * 1000) == 1414 ? 0 : 1; } }
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		if (P4.Program.RunAll() != 0) { Console.WriteLine("P4: {}", P4.Program.RunAll()); return 4; }
		if (P5.Program.RunAll() != 0) { Console.WriteLine("P5: {}", P5.Program.RunAll()); return 5; }
		if (P6.Program.RunAll() != 0) { Console.WriteLine("P6: {}", P6.Program.RunAll()); return 6; }
		if (P7.Program.RunAll() != 0) { Console.WriteLine("P7: {}", P7.Program.RunAll()); return 7; }
		if (P8.Program.RunAll() != 0) { Console.WriteLine("P8: {}", P8.Program.RunAll()); return 8; }
		if (P9.Program.RunAll() != 0) { Console.WriteLine("P9: {}", P9.Program.RunAll()); return 9; }
		if (P10.Program.RunAll() != 0) { Console.WriteLine("P10: {}", P10.Program.RunAll()); return 10; }
		if (P11.Program.RunAll() != 0) { Console.WriteLine("P11: {}", P11.Program.RunAll()); return 11; }
		if (P12.Program.RunAll() != 0) { Console.WriteLine("P12: {}", P12.Program.RunAll()); return 12; }
		return 0;
	}
}
