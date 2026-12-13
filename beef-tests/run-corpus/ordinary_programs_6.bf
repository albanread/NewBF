// expect: 0
// ordinary programs: containers walked both ways, trees of widgets, operators, defers
using System.Collections;
using System;

namespace P1
{
	abstract class Widget { public Widget mParent; public List<Widget> mKids = new .() ~ DeleteContainerAndItems!(_); public int mX, mY, mW, mH; public Event<delegate void(Widget)> OnClick ~ _.Dispose(); public T Add<T>(T w) where T : Widget { w.mParent = this; mKids.Add(w); return w; } public virtual bool Click(int x, int y) { if (x < mX || y < mY || x >= mX + mW || y >= mY + mH) return false; for (let k in mKids.Reversed) if (k.Click(x - mX, y - mY)) return true; OnClick(this); return OnClick.HasListeners; } public int Depth => mParent == null ? 0 : mParent.Depth + 1; } class Panel : Widget { } class Button : Widget { public String mT = new .() ~ delete _; public this(StringView t, int x, int y) { mT.Set(t); mX = x; mY = y; mW = 10; mH = 5; } } class Program { static int sC; static void Hit(Widget w) { sC += w.Depth * 10 + ((Button)w).mT.Length; } public static int RunAll() { let p = scope Panel() { mW = 100, mH = 100 }; let q = p.Add(new Panel() { mX = 10, mY = 10, mW = 50, mH = 50 }); let b = q.Add(new Button("ok", 5, 5)); b.OnClick.Add(new => Hit); p.Click(16, 16); p.Click(0, 0); return sC - 22; } }
}

namespace P2
{
	class Program { static void Fill(int[][] g, int r, int c, int v) { if (r < 0 || c < 0 || r >= g.Count || c >= g[r].Count || g[r][c] != 0) return; g[r][c] = v; Fill(g, r + 1, c, v); Fill(g, r - 1, c, v); Fill(g, r, c + 1, v); Fill(g, r, c - 1, v); } public static int RunAll() { let g = scope int[3][]; for (int i < 3) g[i] = scope:: int[4]; g[0][1] = g[1][1] = g[2][1] = 9; Fill(g, 0, 0, 2); int s = 0; for (let row in g) for (let v in row) s += v; return s - 27 - 6; } }
}

namespace P3
{
	class Program { static int Life(bool[,] a, int x, int y) { int n = 0; for (int dx = -1; dx <= 1; dx++) for (int dy = -1; dy <= 1; dy++) { if (dx == 0 && dy == 0) continue; let i = x + dx, j = y + dy; if (i >= 0 && j >= 0 && i < a.GetLength(0) && j < a.GetLength(1) && a[i, j]) n++; } return n; } public static int RunAll() { bool[,] a = scope bool[3, 3]; a[0, 1] = a[1, 1] = a[2, 1] = true; let b = scope bool[3, 3]; for (int x < 3) for (int y < 3) { let n = Life(a, x, y); b[x, y] = n == 3 || (n == 2 && a[x, y]); } return (b[1, 0] && b[1, 1] && b[1, 2] && !b[0, 1] && !b[2, 1]) ? 0 : 1; } }
}

namespace P4
{
	class FileLike { String mB = new .() ~ delete _; int mP; public void Write(StringView s) => mB.Append(s); public Result<void> ReadLine(String o) { if (mP >= mB.Length) return .Err; let e = mB.IndexOf('\n', mP); if (e < 0) { o.Append(mB, mP); mP = mB.Length; } else { o.Append(mB, mP, e - mP); mP = e + 1; } return .Ok; } } class Program { public static int RunAll() { let f = scope FileLike(); f.Write("one\ntwo\n\nfour"); int n = 0, c = 0; let l = scope String(); while (f.ReadLine(l..Clear()) case .Ok) { n++; c += l.Length; } return n - 4 + c - 10; } }
}

namespace P5
{
	class Ini { public Dictionary<String, Dictionary<String, String>> mS = new .() ~ { for (let kv in _) { delete kv.key; DeleteDictionaryAndKeysAndValues!(kv.value); } delete _; }; public void Parse(StringView t) { Dictionary<String, String> cur = null; for (var line in t.Split('\n')) { line.Trim(); if (line.IsEmpty || line.StartsWith('#')) continue; if (line.StartsWith('[') && line.EndsWith(']')) { cur = new .(); mS[new String(line[1...^2])] = cur; continue; } let eq = line.IndexOf('='); if (eq > 0 && cur != null) { let k = new String(line[0..<eq]); let v = new String(line.Substring(eq + 1)); k.Trim(); v.Trim(); cur[k] = v; } } } public StringView Get(String s, String k, StringView d = "") { if (mS.TryGetValue(s, let m) && m.TryGetValue(k, let v)) return v; return d; } } class Program { public static int RunAll() { let i = scope Ini(); i.Parse("# c\n[a]\nx = 1\n y=two words \n[b]\nx=3\n"); return (i.Get("a", "y") == "two words" && i.Get("b", "x") == "3" && i.Get("b", "y", "-") == "-" && i.Get("a", "x") == "1") ? 0 : 1; } }
}

namespace P6
{
	struct Vec2 { public float x, y; public this(float x, float y) { this.x = x; this.y = y; } public float Len => Math.Sqrt(x * x + y * y); public static Vec2 operator +(Vec2 a, Vec2 b) => .(a.x + b.x, a.y + b.y); public static Vec2 operator *(Vec2 a, float s) => .(a.x * s, a.y * s); [Commutable] public static Vec2 operator -(Vec2 a, Vec2 b) => .(a.x - b.x, a.y - b.y); public void operator +=(Vec2 o) mut { x += o.x; y += o.y; } public Vec2 Norm() { let l = Len; return l > 0 ? .(x / l, y / l) : .(0, 0); } public override void ToString(String s) => s.AppendF("({}, {})", x, y); } class Program { public static int RunAll() { Vec2 a = .(3, 4); a += .(0, 0); let n = a.Norm(); let b = a + Vec2(1, 1) * 2; let o = scope String(); o.AppendF("{}", b); Vec2 c = .(1, 2) + .(3, 4); return (int)a.Len - 5 + (int)(n.x * 10) - 6 + (o == "(5, 6)" ? 0 : 1) + (int)c.y - 6; } }
}

namespace P7
{
	class Sched { class Job { public int mAt; public delegate void(Sched, int) mF ~ delete _; } List<Job> mJ = new .() ~ DeleteContainerAndItems!(_); public int mNow; public int mLog; public void At(int t, delegate void(Sched, int) f) { let j = new Job(); j.mAt = t; j.mF = f; let i = mJ.FindIndex(scope (o) => o.mAt > t); if (i < 0) mJ.Add(j); else mJ.Insert(i, j); } public void Run() { while (mJ.Count > 0) { let j = mJ.PopFront(); mNow = j.mAt; j.mF(this, mNow); delete j; } } } class Program { public static int RunAll() { let s = scope Sched(); s.At(5, new (s, t) => { s.mLog = s.mLog * 10 + t; }); s.At(2, new (s, t) => { s.mLog = s.mLog * 10 + t; s.At(t + 1, new (s, t) => { s.mLog = s.mLog * 10 + t; }); }); s.Run(); return s.mLog - 235; } }
}

namespace P8
{
	class Program { static T[] Filter<T>(Span<T> s, delegate bool(T) f) { let l = scope List<T>(); for (let v in s) if (f(v)) l.Add(v); let r = new T[l.Count]; l.CopyTo(r); return r; } static U Fold<T, U>(Span<T> s, U z, delegate U(U, T) f) { var a = z; for (let v in s) a = f(a, v); return a; } public static int RunAll() { int[6] a = .(1, 2, 3, 4, 5, 6); int k = 2; let e = Filter<int>(a, scope (v) => v % k == 0); defer delete e; let s = Fold<int, int>(e, 0, scope (x, y) => x + y); let t = Fold<int, String>(e, scope .(), scope (o, v) => o..AppendF("{},", v)); return e.Count - 3 + s - 12 + (t == "2,4,6," ? 0 : 1); } }
}

namespace P9
{
	class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; int t = 0; for (let v in l.Reversed) t = t * 10 + v; for (var v in ref l) v *= 2; l.RemoveAt(1); l.Insert(0, 9); Swap!(l[0], l[1]); int s = 0; for (let v in l) { if (v == 2) @v.Remove(); else s += v; } return t - 321 + s - 15 + l.Count - 2; } }
}

namespace P10
{
	class Program { public static int RunAll() { let d = scope Dictionary<String, int>(); d.Add("a", 1); d["b"] = 2; if (!d.TryAdd("a", 5)) d["a"]++; int s = 0; for (let k in d.Keys) s += k.Length; for (let v in d.Values) s += v; for (let (k, v) in d) s += v; for (var kv in ref d) *kv.valueRef += 10; if (!d.Remove("b")) return 1; if (d.TryGet("a", let kk, let vv)) s += vv; return s - 2 - 4 - 4 - 12 + d.Count - 1; } }
}

namespace P11
{
	class Program { public static int RunAll() { let a = scope String("a-b-c"); int n = 0; for (let p in a.Split('-')) n += p.Length; let parts = scope List<StringView>(a.Split('-')); let l = a.Split('-'); var e = l; if (e.GetNext() case .Ok(let f)) n += f == "a" ? 0 : 10; let x = scope String(); x.AppendF($"{n:D3}|{3.14159:F2}|{255:X}|{n}"); return n - 3 + parts.Count - 3 + (x == "003|3.14|FF|3" ? 0 : 1); } }
}

namespace P12
{
	class Program { static void Mod(ref int a, out int b, int* c) { b = a++; *c = b * 2; } struct Q { public int[3] v; public int this[int i] { get => v[i]; set mut { v[i] = value; } } public void Inc() mut { for (var x in ref v) x++; } } public static int RunAll() { int a = 1; int c = 0; Mod(ref a, var b, &c); Q q = default; q[1] = 5; q.Inc(); q[1] += 2; var p = &q; p.Inc(); p.v[2] = 9; (*p)[0] = 3; return a - 2 + b - 1 + c - 2 + q[1] - 9 + q.v[2] - 9 + q[0] - 3; } }
}

namespace P13
{
	class Node { public int mV; public Node mNext ~ delete _; public this(int v, Node n) { mV = v; mNext = n; } } class Program { static Node Rev(Node n) { Node p = null; var c = n; while (c != null) { let t = c.mNext; c.mNext = p; p = c; c = t; } return p; } public static int RunAll() { Node l = null; for (int i < 4) l = new Node(i, l); l = Rev(l); defer delete l; int s = 0; for (var n = l; n != null; n = n.mNext) s = s * 10 + n.mV; return s - 123; } }
}

namespace P14
{
	class Program { [Packed] struct H { public uint8 a; public uint32 b; } static int P(uint8* d, int n) { int s = 0; for (int i < n) s += d[i]; return s; } public static int RunAll() { uint8[8] buf = .(1, 2, 3, 4, 5, 6, 7, 8); uint32 v = *(uint32*)&buf[0]; H* h = (H*)&buf; let sp = Span<uint8>(&buf, 8); uint8* q = sp.Ptr + 2; int64 l = 0; Internal.MemCpy(&l, &buf, 8); return P(&buf, 8) - 36 + (v == 0x04030201 ? 0 : 1) + (h.b == 0x05040302 ? 0 : 1) + *q - 3 + (int)(q - sp.Ptr) - 2 + (l == 0x0807060504030201 ? 0 : 1) + sizeof(H) - 5; } }
}

namespace P15
{
	class Program { static int Try(int n, String log) { defer log.Append('e'); for (int i < n) { defer:: log.Append('r'); if (i == 1) continue; log.Append('a' + i); } defer { log.Append('x'); } if (n > 2) return 1; log.Append('z'); return 0; } public static int RunAll() { let l = scope String(); Try(2, l); return l == "azxrre" ? 0 : 1; } }
}

namespace P16
{
	class Program { static int sN; static int N() => ++sN; public static int RunAll() { int[3] a = .(N(), N(), N()); let t = (N(), N()); let s = scope List<int>() { N(), N() }; int i = 0; a[i++] += 10; int j = i++ + ++i; a[1] = a[2] = 7; int k = (i > 0) ? (i < 2 ? 1 : 2) : 3; return a[0] - 11 + a[1] - 7 + t.1 - 5 + s[1] - 7 + j - 4 + k - 2; } }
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
		if (P15.Program.RunAll() != 0) { Console.WriteLine("P15: {}", P15.Program.RunAll()); return 15; }
		if (P16.Program.RunAll() != 0) { Console.WriteLine("P16: {}", P16.Program.RunAll()); return 16; }
		return 0;
	}
}
