// expect: 0
// N40: ordinary programs: a machine of cases, a cache, permutations, matrices, events.
using System.Collections;
using System;

namespace P1
{
	class Stream2 { uint8[] mB = new uint8[64] ~ delete _; int mP; int mR; public void W<T>(T v) where T : struct { var v; Internal.MemCpy(&mB[mP], &v, sizeof(T)); mP += sizeof(T); } public T R<T>() where T : struct { T v = ?; Internal.MemCpy(&v, &mB[mR], sizeof(T)); mR += sizeof(T); return v; } } class Program { public static int RunAll() { let s = scope Stream2(); s.W((uint16)0x1234); s.W<int32>(-5); s.W(2.5f); int r = s.R<uint16>() == 0x1234 ? 0 : 1; r += s.R<int32>() + 5; return r + (int)(s.R<float>() * 2) - 5; } }
}

namespace P2
{
	class Cache<K, V> where K : IHashable { Dictionary<K, V> mD = new .() ~ delete _; List<K> mO = new .() ~ delete _; int mMax; public this(int m) { mMax = m; } public V Get(K k, delegate V(K) make) { if (mD.TryGetValue(k, let v)) return v; if (mO.Count == mMax) { mD.Remove(mO[0]); mO.RemoveAt(0); } let n = make(k); mD[k] = n; mO.Add(k); return n; } public bool Has(K k) => mD.ContainsKey(k); } class Program { public static int RunAll() { let c = scope Cache<int, int>(2); int calls = 0; delegate int(int) f = scope [&] (k) => { calls++; return k * k; }; int t = c.Get(2, f) + c.Get(3, f) + c.Get(2, f) + c.Get(4, f); return t - 33 + calls - 3 + (c.Has(2) ? 1 : 0); } }
}

namespace P3
{
	class Program { static void Permute(Span<int> a, int k, List<int> o) { if (k == a.Length) { int n = 0; for (let v in a) n = n * 10 + v; o.Add(n); return; } for (int i = k; i < a.Length; i++) { Swap!(a[k], a[i]); Permute(a, k + 1, o); Swap!(a[k], a[i]); } } public static int RunAll() { int[3] a = .(1, 2, 3); let o = scope List<int>(); Permute(a, 0, o); o.Sort(); return o.Count - 6 + o[0] - 123 + o[5] - 321; } }
}

namespace P4
{
	class Program { static int[,] Mul(int[,] a, int[,] b) { let n = a.GetLength(0), m = b.GetLength(1); let r = new int[n, m]; for (int i < n) for (int j < m) for (int k < b.GetLength(0)) r[i, j] += a[i, k] * b[k, j]; return r; } public static int RunAll() { let a = scope int[2, 2]; a[0, 0] = 1; a[0, 1] = 2; a[1, 0] = 3; a[1, 1] = 4; let r = Mul(a, a); defer delete r; return r[0, 0] - 7 + r[1, 1] - 22; } }
}

namespace P5
{
	enum Op { case Push(int v); case Add; case Mul; case Jump(int to, bool ifZero); public int Size { get { switch (this) { case .Push: return 2; case .Jump: return 3; default: return 1; } } } } class Program { static int Run(Span<Op> code) { let st = scope List<int>(); int pc = 0; while (pc < code.Length) { switch (code[pc++]) { case .Push(let v): st.Add(v); case .Add: let b = st.PopBack(); st.Back += b; case .Mul: st.Add(st.PopBack() * st.PopBack()); case .Jump(let to, let z): if (!z || st.PopBack() == 0) pc = to; } } return st.Back; } public static int RunAll() { Op[] c = scope .(.Push(2), .Push(3), .Add, .Push(4), .Mul, .Jump(7, false), .Push(99), .Push(1), .Add); int s = 0; for (let o in c) s += o.Size; return Run(c) - 21 + s - 16; } }
}

namespace P6
{
	class Emitter { public Event<delegate void(int)> OnHit ~ _.Dispose(); public void Hit(int n) => OnHit(n); } class Program { int mT; void Take(int n) { mT += n; } public static int RunAll() { let p = scope Program(); let e = scope Emitter(); int loc = 0; e.OnHit.Add(new => p.Take); e.OnHit.Add(new [&] (n) => { loc = n; }); e.Hit(4); e.Hit(5); return p.mT - 9 + loc - 5; } }
}

namespace P7
{
	class Program { static Result<void> Check(StringView s) { if (s.IsEmpty) return .Err; return .Ok; } static Result<int> Num(StringView s) { Try!(Check(s)); int r = 0; for (let c in s.RawChars) { if (!c.IsDigit) return .Err; r = r * 10 + (c - '0'); } return r; } public static int RunAll() { if (Num("") case .Ok) return 1; if (Num("12x") case .Ok(let v)) return 2; let n = Num("120").GetValueOrDefault(); let m = Num("x").GetValueOrDefault(); int k = Num("7") case .Ok(let z) ? z : 0; return n - 120 + m + k - 7; } }
}

namespace P8
{
	abstract class Animal { public String mName = new .() ~ delete _; public this(StringView n) { mName.Set(n); } public abstract StringView Sound { get; } public virtual void Say(String o) => o.AppendF($"{mName}: {Sound}"); } class Dog : Animal { public this() : base("Dog") { } public override StringView Sound => "Woof"; } class Puppy : Dog { public override StringView Sound { get { return "Yip"; } } public override void Say(String o) { base.Say(o); o.Append('!'); } } class Program { public static int RunAll() { let l = scope List<Animal>(); l.Add(scope Dog()); l.Add(scope Puppy()); let o = scope String(); for (let a in l) { if (@a.Index > 0) o.Append(", "); a.Say(o); } return o == "Dog: Woof, Dog: Yip!" ? 0 : 1; } }
}

namespace P9
{
	class Program { static int Fib(int n) => n < 2 ? n : Fib(n - 1) + Fib(n - 2); static int Gcd(int a, int b) { var a; var b; while (b != 0) (a, b) = (b, a % b); return a; } static bool Prime(int n) { if (n < 2) return false; for (int i = 2; i * i <= n; i++) if (n % i == 0) return false; return true; } public static int RunAll() { int c = 0; outer: for (int i < 100) { if (!Prime(i)) continue; for (int j = 2; j < i; j++) { if (i > 50) break outer; } c++; } return Fib(10) - 55 + Gcd(48, 18) - 6 + c - 15; } }
}

namespace P10
{
	class Program { static int sN; static bool T(int n) { sN += n; return true; } public static int RunAll() { int x = 5; x <<= 2; x |= 1; x ^= 3; x &= ~2; bool b = false; b |= true; b &= !false; b ^= false; if (b && T(1) || T(10)) x++; int y = -7 / 2; int z = -7 % 3; uint32 u = 1u << 31; int32 sh = (int32)0x80000000 >> 4; return x - 21 + sN - 1 + y + 3 + z + 1 + (u > 0x7FFFFFFF ? 0 : 1) + (sh < 0 ? 0 : 1); } }
}

namespace P11
{
	class Node<T> { public T mV; public Node<T> mNext; } class Stack2<T> { Node<T> mTop; public int Count { get; private set; } public ~this() { while (mTop != null) Pop(); } public void Push(T v) { mTop = new Node<T>() { mV = v, mNext = mTop }; Count++; } public Result<T> Pop() { if (mTop == null) return .Err; let n = mTop; defer delete n; mTop = n.mNext; Count--; return n.mV; } public bool IsEmpty => mTop == null; } class Program { public static int RunAll() { let s = scope Stack2<String>(); s.Push("a"); s.Push("b"); s.Push("c"); let o = scope String(); while (s.Pop() case .Ok(let v)) { o.Append(v); if (s.Count == 1) break; } return o == "cb" && !s.IsEmpty && s.Count == 1 ? 0 : 1; } }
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
		return 0;
	}
}
