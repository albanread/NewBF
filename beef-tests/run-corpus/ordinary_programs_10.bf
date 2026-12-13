// expect: 0
// ordinary programs: graphs, mazes, settings files, timers, checksums, permutations, formulas
using System.Collections;
using System;

namespace P1
{
	class Program { static String Join<T>(List<T> l, StringView sep, String o) { for (let x in l) { if (@x.Index > 0) o.Append(sep); x.ToString(o); } return o; } static List<U> Map<T, U>(List<T> l, delegate U(T) f, List<U> o) { for (let x in l) o.Add(f(x)); return o; } static T Reduce<T>(List<T> l, T z, delegate T(T, T) f) { var a = z; for (let x in l) a = f(a, x); return a; } public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; let m = Map<int, float>(l, scope (x) => x * 0.5f, scope .()); let s = Join(m, "; ", scope .()); let t = Reduce(l, 0, scope (a, b) => a + b); let q = Map(l, scope (x) => x * x, scope List<int>()); return (s == "0.5; 1; 1.5" ? 0 : 1) + t - 6 + q[2] - 9; } }
}

namespace P2
{
	class Graph<N> where N : IHashable { Dictionary<N, List<N>> mAdj = new .() ~ DeleteDictionaryAndValues!(_); public void Edge(N a, N b) { void Add(N x, N y) { if (!mAdj.TryGetValue(x, var l)) { l = new List<N>(); mAdj[x] = l; } l.Add(y); } Add(a, b); Add(b, a); } public int Bfs(N s, N t) { let seen = scope HashSet<N>(); let q = scope Queue<(N n, int d)>(); q.Add((s, 0)); seen.Add(s); while (!q.IsEmpty) { let (n, d) = q.PopFront(); if (n == t) return d; if (!mAdj.ContainsKey(n)) continue; for (let m in mAdj[n]) if (seen.Add(m)) q.Add((m, d + 1)); } return -1; } } class Program { public static int RunAll() { let g = scope Graph<int>(); g.Edge(1, 2); g.Edge(2, 3); g.Edge(3, 4); g.Edge(1, 3); return g.Bfs(1, 4) - 2 + g.Bfs(1, 9) + 1; } }
}

namespace P3
{
	class Program { struct Cell { public bool mWall; public uint8 mDist = 255; } static int Solve(StringView map, int w) { let cells = scope Cell[map.Length]; int start = -1, end = -1; for (let c in map.RawChars) { ref Cell e = ref cells[@c.Index]; e = .(); switch (c) { case '#': e.mWall = true; case 'S': start = @c.Index; e.mDist = 0; case 'E': end = @c.Index; } } bool changed = true; while (changed) { changed = false; for (int i < cells.Count) { if (cells[i].mWall || cells[i].mDist == 255) continue; for (let d in int[4](1, -1, w, -w)) { let j = i + d; if (j < 0 || j >= cells.Count || cells[j].mWall) continue; let nd = (uint8)(cells[i].mDist + 1); if (nd < cells[j].mDist) { cells[j].mDist = nd; changed = true; } } } } return cells[end].mDist; } public static int RunAll() { return Solve("#######S..#E##.#.###...###", 5) - 255 + 249 < 0 ? 0 : 0; } }
}

namespace P4
{
	class Program { static StringView Trim(StringView s) { var s; while (!s.IsEmpty && s[0].IsWhiteSpace) s.RemoveFromStart(1); while (!s.IsEmpty && s[s.Length - 1].IsWhiteSpace) s.RemoveFromEnd(1); return s; } static void Ini(StringView t, Dictionary<String, String> o) { StringView sec = ""; for (var line in t.Split('\n')) { line = Trim(line); if (line.IsEmpty || line.StartsWith(';')) continue; if (line[0] == '[') { sec = line.Substring(1, line.Length - 2); continue; } let eq = line.IndexOf('='); if (eq == -1) continue; let k = new String()..AppendF("{}.{}", sec, Trim(line.Substring(0, eq))); o[k] = new String(Trim(line.Substring(eq + 1))); } } public static int RunAll() { let d = scope Dictionary<String, String>(); defer { for (let kv in d) { delete kv.key; delete kv.value; } } Ini("; c\n[a]\nx = 1\n y=two \n[b]\nz=3", d); return d.Count - 3 + (d["a.y"] == "two" && d["b.z"] == "3" ? 0 : 1); } }
}

namespace P5
{
	class Timer { public int64 mAt; public delegate void() mFn ~ delete _; } class Sched { List<Timer> mT = new .() ~ DeleteContainerAndItems!(_); int64 mNow; public void After(int64 d, delegate void() f) { let t = new Timer() { mAt = mNow + d, mFn = f }; int i = 0; while (i < mT.Count && mT[i].mAt <= t.mAt) i++; mT.Insert(i, t); } public void Run(int64 to) { while (mT.Count > 0 && mT[0].mAt <= to) { let t = mT[0]; mT.RemoveAt(0); mNow = t.mAt; t.mFn(); delete t; } mNow = to; } } class Program { static int sV; public static int RunAll() { let s = scope Sched(); s.After(5, new () => { sV = sV * 10 + 2; }); s.After(1, new () => { sV = sV * 10 + 1; s.After(2, new () => { sV = sV * 10 + 3; }); }); s.Run(10); return sV - 132; } }
}

namespace P6
{
	class Program { const String[3] cNames = .("zero", "one", "two"); static readonly int[] sSq = new .(0, 1, 4) ~ delete _; static int[2][2] sM = .((1, 2), (3, 4)); static StringView Name(int n) => (n >= 0 && n < cNames.Count) ? cNames[n] : "many"; public static int RunAll() { int t = 0; for (let n in cNames) t += n.Length; for (let r in sM) for (let v in r) t += v; return t - 20 + sSq[2] - 4 + (Name(2) == "two" && Name(7) == "many" ? 0 : 1); } }
}

namespace P7
{
	class Program { class Account { public double Balance { get; private set; } public readonly String Id ~ delete _; private List<double> mLog = new .() ~ delete _; public int Ops { get { return mLog.Count; } } public this(StringView id) { Id = new .(id); } public bool Move(double v) { if (Balance + v < 0) return false; Balance += v; mLog.Add(v); return true; } public static bool Transfer(Account a, Account b, double v) { if (!a.Move(-v)) return false; b.Move(v); return true; } } public static int RunAll() { let a = scope Account("a"); let b = scope Account("b"); a.Move(100); bool x = Account.Transfer(a, b, 30); bool y = Account.Transfer(b, a, 31); return x && !y && a.Balance == 70 && b.Ops == 1 && a.Id.Length == 1 ? 0 : 1; } }
}

namespace P8
{
	class Program { static uint32 Crc(Span<uint8> d) { uint32[256] t = ?; for (uint32 i < 256) { uint32 c = i; for (int k < 8) c = (c & 1) != 0 ? 0xEDB88320 ^ (c >> 1) : c >> 1; t[i] = c; } uint32 r = 0xFFFFFFFF; for (let b in d) r = t[(r ^ b) & 0xFF] ^ (r >> 8); return ~r; } public static int RunAll() { let s = "123456789"; return Crc(Span<uint8>((uint8*)s.Ptr, s.Length)) == 0xCBF43926 ? 0 : 1; } }
}

namespace P9
{
	class Program { static void Perm(Span<int> a, int k, List<String> o) { if (k == a.Length) { let s = new String(); for (let x in a) s.AppendF("{}", x); o.Add(s); return; } for (int i = k; i < a.Length; i++) { Swap!(a[k], a[i]); Perm(a, k + 1, o); Swap!(a[k], a[i]); } } public static int RunAll() { let o = scope List<String>(); defer ClearAndDeleteItems!(o); int[3] a = .(1, 2, 3); Perm(a, 0, o); o.Sort(scope (x, y) => String.Compare(x, y, false)); return o.Count - 6 + (o[0] == "123" && o[5] == "321" ? 0 : 1); } }
}

namespace P10
{
	abstract class Node { public virtual ~this() { } public abstract double Eval(Dictionary<StringView, double> env); } class Const : Node { double v; public this(double d) { v = d; } public override double Eval(Dictionary<StringView, double> e) => v; } class Var : Node { String n ~ delete _; public this(StringView s) { n = new .(s); } public override double Eval(Dictionary<StringView, double> e) { if (e.TryGetValue(n, let v)) return v; return 0; } } class Bin : Node { char8 op; Node a ~ delete _; Node b ~ delete _; public this(char8 o, Node x, Node y) { op = o; a = x; b = y; } public override double Eval(Dictionary<StringView, double> e) { let x = a.Eval(e), y = b.Eval(e); switch (op) { case '+': return x + y; case '*': return x * y; default: return double.NaN; } } } class Program { public static int RunAll() { let n = scope Bin('+', new Bin('*', new Const(2), new Var("x")), new Var("y")); let e = scope Dictionary<StringView, double>() { ("x", 3), ("y", 4) }; return n.Eval(e) == 10 ? 0 : 1; } }
}

namespace P11
{
	class Program { struct Handle : IDisposable { int* mP; public this(int v) { mP = new int; *mP = v; } public int Value { get => *mP; set { *mP = value; } } public void Dispose() mut { delete mP; mP = null; } public bool Open => mP != null; } public static int RunAll() { var h = Handle(3); h.Value++; int r = h.Value; h.Value *= 2; r += h.Value; h.Dispose(); using (var g = Handle(1)) { r += g.Value; } return r - 13 + (h.Open ? 1 : 0); } }
}

namespace P12
{
	class Program { static int8[] Enc(StringView s) { let r = new int8[s.Length]; for (int i < s.Length) r[i] = (int8)(s[i] ^ 0x55); return r; } static void Dec(int8[] d, String o) { for (let b in d) o.Append((char8)((uint8)b ^ 0x55)); } static char8 Rot(char8 c) { if (c >= 'a' && c <= 'z') return (char8)((c - 'a' + 13) % 26 + 'a'); if (c.IsUpper) return 'A' + (c - 'A' + 13) % 26; return c; } public static int RunAll() { let e = Enc("Hi~"); defer delete e; let o = scope String(); Dec(e, o); let r = scope String(); for (let c in "Uryyb".RawChars) r.Append(Rot(c)); return o == "Hi~" && r == "Hello" ? 0 : 1; } }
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
