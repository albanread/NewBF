// expect: 0
// ordinary programs: a small machine, observers, natural order, dates, tries, fractions
using System.Collections;
using System;

namespace P1
{
	class Program { struct S { public int a = 3; public int b; } public static int RunAll() { let p = new S() { a = 4 }; let q = scope S() { b = 5 }; S* r = scope .() { a = 1, b = 2 }; int v = p.a + p.b + q.a + q.b + r.a + r.b; delete p; return v - 15; } }
}

namespace P2
{
	class Lang { public enum Op : uint8 { Push, Add, Mul, Jz, Jmp, Print, Halt } struct Ins { public Op mOp; public int32 mArg; public this(Op o, int32 a = 0) { mOp = o; mArg = a; } } List<Ins> mCode = new .() ~ delete _; public int Emit(Op o, int32 a = 0) { mCode.Add(.(o, a)); return mCode.Count - 1; } public void Patch(int at) { var i = ref mCode[at]; i.mArg = (.)mCode.Count; } public int Run() { int[16] st = ?; int sp = 0, pc = 0; loop: while (true) { let i = mCode[pc++]; switch (i.mOp) { case .Push: st[sp++] = i.mArg; case .Add: sp--; st[sp - 1] += st[sp]; case .Mul: sp--; st[sp - 1] *= st[sp]; case .Jz: if (st[--sp] == 0) pc = i.mArg; case .Jmp: pc = i.mArg; case .Halt: break loop; case .Print: default: Runtime.FatalError("bad"); } } return st[0]; } } class Program { public static int RunAll() { let l = scope Lang(); l.Emit(.Push, 6); l.Emit(.Push, 0); let j = l.Emit(.Jz); l.Emit(.Push, 100); l.Emit(.Mul); l.Patch(j); l.Emit(.Push, 7); l.Emit(.Add); l.Emit(.Halt); return l.Run() - 13; } }
}

namespace P3
{
	class Program { class Observable<T> { T mV; public Event<delegate void(T oldV, T newV)> OnChange ~ _.Dispose(); public this(T v) { mV = v; } public T Value { get => mV; set { if (mV == value) return; let o = mV; mV = value; OnChange(o, value); } } } public static int RunAll() { let o = scope Observable<int>(1); int n = 0; o.OnChange.Add(new [&] (a, b) => { n += b - a; }); o.Value = 5; o.Value = 5; o.Value += 2; return n - 6; } }
}

namespace P4
{
	class Program { static int Cmp(StringView a, StringView b) { int i = 0, j = 0; while (i < a.Length && j < b.Length) { if (a[i].IsDigit && b[j].IsDigit) { int x = 0, y = 0; while (i < a.Length && a[i].IsDigit) x = x * 10 + (int)(a[i++] - '0'); while (j < b.Length && b[j].IsDigit) y = y * 10 + (int)(b[j++] - '0'); if (x != y) return x <=> y; } else { if (a[i] != b[j]) return a[i] <=> b[j]; i++; j++; } } return (a.Length - i) <=> (b.Length - j); } public static int RunAll() { let l = scope List<StringView>() { "f10", "f9", "f1", "e2" }; l.Sort(scope => Cmp); let o = scope String(); for (let s in l) o.Append(s, " "); return o == "e2 f1 f9 f10 " ? 0 : 1; } }
}

namespace P5
{
	class Program { static uint64 sSeed = 42; static uint32 Next() { sSeed = sSeed &* 6364136223846793005 &+ 1442695040888963407; return (uint32)(sSeed >> 33); } static int Range(int a, int b) => a + (int)(Next() % (uint32)(b - a)); static void Shuffle<T>(List<T> l) { for (int i = l.Count - 1; i > 0; i--) { let j = Range(0, i + 1); let t = l[i]; l[i] = l[j]; l[j] = t; } } public static int RunAll() { let l = scope List<int>(); for (int i < 20) l.Add(i); Shuffle(l); int s = 0; for (let v in l) s += v; bool moved = false; for (let v in l) if (v != @v.Index) moved = true; return s - 190 + (moved ? 0 : 1); } }
}

namespace P6
{
	interface IPlugin { StringView Name { get; } int Run(int x); } class PluginHost { List<IPlugin> mP = new .() ~ delete _; public void Add(IPlugin p) => mP.Add(p); public int All(int x) { var x; for (let p in mP) x = p.Run(x); return x; } public IPlugin this[StringView n] { get { for (let p in mP) if (p.Name == n) return p; return null; } } } class Inc : IPlugin { public StringView Name => "inc"; public int Run(int x) => x + 1; } class Mul : IPlugin { int mK; public this(int k) { mK = k; } public StringView Name { get { return "mul"; } } public int Run(int x) { return x * mK; } } class Program { public static int RunAll() { let h = scope PluginHost(); h.Add(scope Inc()); h.Add(scope Mul(3)); return h.All(4) - 15 + h["mul"].Run(2) - 6 + (h["zz"] == null ? 0 : 1) + (h["inc"]?.Run(1) ?? 0) - 2; } }
}

namespace P7
{
	class Program { struct Date { public int32 y, m, d; public this(int32 yy, int32 mm, int32 dd) { y = yy; m = mm; d = dd; } static bool Leap(int32 y) => (y % 4 == 0 && y % 100 != 0) || y % 400 == 0; static int32 DaysIn(int32 y, int32 m) { switch (m) { case 2: return Leap(y) ? 29 : 28; case 4, 6, 9, 11: return 30; default: return 31; } } public Date Next { get { var r = this; if (++r.d > DaysIn(y, m)) { r.d = 1; if (++r.m > 12) { r.m = 1; r.y++; } } return r; } } public override void ToString(String s) => s.AppendF("{:D4}-{:D2}-{:D2}", y, m, d); } public static int RunAll() { let a = Date(2024, 2, 28).Next; let b = a.Next; let c = Date(1999, 12, 31).Next; let s = scope String(); a.ToString(s); s.Append(' '); b.ToString(s); s.AppendF(" {}", c); return s == "2024-02-29 2024-03-01 2000-01-01" ? 0 : 1; } }
}

namespace P8
{
	class Trie { Trie[26] mKids; bool mEnd; public ~this() { for (let k in mKids) delete k; } public void Add(StringView s) { var at = this; for (let c in s.RawChars) { let i = c - 'a'; if (at.mKids[i] == null) at.mKids[i] = new Trie(); at = at.mKids[i]; } at.mEnd = true; } public bool Has(StringView s, bool prefix = false) { Trie at = this; for (let c in s.RawChars) { at = at.mKids[c - 'a']; if (at == null) return false; } return prefix || at.mEnd; } public int Count { get { int n = mEnd ? 1 : 0; for (let k in mKids) if (k != null) n += k.Count; return n; } } } class Program { public static int RunAll() { let t = scope Trie(); t.Add("cat"); t.Add("car"); t.Add("ca"); return t.Count - 3 + (t.Has("ca") && !t.Has("c") && t.Has("c", true) ? 0 : 1); } }
}

namespace P9
{
	class Program { static int Gcd(int a, int b) => b == 0 ? a : Gcd(b, a % b); struct Rat { public int n, d; public this(int a, int b) { let g = Math.Max(1, Gcd(Math.Abs(a), Math.Abs(b))); n = a / g; d = b / g; } public static Rat operator+(Rat a, Rat b) => Rat(a.n * b.d + b.n * a.d, a.d * b.d); public static Rat operator/(Rat a, Rat b) => .(a.n * b.d, a.d * b.n); [Commutable] public static bool operator==(Rat a, int b) => a.d == 1 && a.n == b; public static bool operator==(Rat a, Rat b) => a.n == b.n && a.d == b.d; } public static int RunAll() { let h = Rat(1, 2), t = Rat(1, 3); var s = h + t; s += Rat(1, 6); return (s == 1 ? 0 : 1) + (1 == s ? 0 : 1) + (h / t == Rat(3, 2) ? 0 : 1); } }
}

namespace P10
{
	class Program { static void Wrap(StringView t, int w, String o) { int col = 0; for (let word in t.Split(' ')) { if (word.Length == 0) continue; if (col > 0 && col + 1 + word.Length > w) { o.Append('\n'); col = 0; } if (col > 0) { o.Append(' '); col++; } o.Append(word); col += word.Length; } } public static int RunAll() { let o = scope String(); Wrap("the quick  brown fox jumps", 10, o); int lines = 1; for (let c in o.RawChars) if (c == '\n') lines++; let up = scope String(o)..ToUpper()..Replace('\n', '/'); return lines - 3 + (up == "THE QUICK/BROWN FOX/JUMPS" ? 0 : 1); } }
}

namespace P11
{
	class Program { static int Range(int a, int b) => a + b; static int F<T>(T t) { let j = Range(0, 4); return j; } public static int RunAll() { return F(1) - 4; } }
}

namespace P12
{
	class Program { static int Range(int a, int b) => a + b; static int F() { let j = Range(0, 4); return j; } public static int RunAll() { return F() - 4; } }
}

namespace P13
{
	class Program { static int Rng(int a, int b) => a + b; static int F<T>(T t) { let j = Rng(0, 4); return j; } public static int RunAll() { return F(1) - 4; } }
}

namespace P14
{
	class Program { static int Range(int a, int b) => a + b; static int Span(int n) => n; static int Result => 5; int Index = 3; static int Type(int x) => x; static int Event(int a) => a; public static int RunAll() { let p = scope Program(); return Range(1, 2) - 3 + Span(1) - 1 + Result - 5 + p.Index - 3 + Type(2) - 2 + Event(3) - 3; } }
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
		if (P13.Program.RunAll() != 0) { Console.WriteLine("P13: {}", P13.Program.RunAll()); return 13; }
		if (P14.Program.RunAll() != 0) { Console.WriteLine("P14: {}", P14.Program.RunAll()); return 14; }
		return 0;
	}
}
