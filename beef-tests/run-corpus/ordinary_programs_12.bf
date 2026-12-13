// expect: 0
// ordinary programs: caches, text search, images, cells that depend on cells, parsers, entities, binary readers
using System.Collections;
using System;

namespace P1
{
	class Cache<K, V> where K : IHashable where V : class, delete { struct Item { public V v; public int64 t; } Dictionary<K, Item> mD = new .() ~ { for (let kv in _) delete kv.value.v; delete _; }; int64 mT; delegate V(K) mMake ~ delete _; public int Hits { get; private set; } public this(delegate V(K) f) { mMake = f; } public V Get(K k) { mT++; if (mD.TryGetValue(k, var it)) { Hits++; it.t = mT; mD[k] = it; return it.v; } let v = mMake(k); mD.Add(k, .() { v = v, t = mT }); return v; } public void Trim(int64 age) { let old = scope List<K>(); for (let (k, it) in mD) if (mT - it.t >= age) old.Add(k); for (let k in old) { delete mD[k].v; mD.Remove(k); } } public int Count => mD.Count; } class Program { public static int RunAll() { let c = scope Cache<int, String>(new (k) => new String()..AppendF("<{}>", k)); c.Get(1); c.Get(2); let s = c.Get(1); bool ok = s == "<1>"; c.Trim(1); return (ok ? 0 : 1) + c.Hits - 1 + c.Count - 1; } }
}

namespace P2
{
	class Program { static int Count(StringView hay, StringView needle) { int n = 0, at = 0; while ((at = hay.IndexOf(needle, at)) != -1) { n++; at += needle.Length; } return n; } static void Subst(String s, StringView from, StringView to) { int at = 0; while (true) { let i = s.IndexOf(from, at); if (i < 0) break; s.Remove(i, from.Length); s.Insert(i, to); at = i + to.Length; } } public static int RunAll() { let s = scope String("one two one"); Subst(s, "one", "three"); return Count("abababa", "aba") - 2 + (s == "three two three" ? 0 : 1) + s.LastIndexOf('t') - 10; } }
}

namespace P3
{
	struct Color : uint32 { public uint8 R => (uint8)((uint32)this >> 16); public static Color Rgb(uint8 r, uint8 g, uint8 b) => (Color)(((uint32)r << 16) | ((uint32)g << 8) | b); } struct Img { public int w, h; Color[] px; public this(int ww, int hh) { w = ww; h = hh; px = new Color[ww * hh]; } public void Dispose() { delete px; } public Color this[int x, int y] { get => px[y * w + x]; set { px[y * w + x] = value; } } public void Fill(Color c) { for (int i < px.Count) px[i] = c; } } class Program { public static int RunAll() { var i = Img(4, 3); defer i.Dispose(); i.Fill(Color.Rgb(1, 2, 3)); i[2, 1] = Color.Rgb(200, 0, 0); return i[2, 1].R - 200 + (int)(uint32)i[0, 0] - 0x010203; } }
}

namespace P4
{
	class Program { class Cell { public List<Cell> mDeps = new .() ~ delete _; public int mVal; public Func<int> mF ~ delete _; public bool mDirty = true; public int Get() { if (mDirty) { mVal = mF(); mDirty = false; } return mVal; } public void Touch() { mDirty = true; for (let d in mDeps) d.Touch(); } } public static int RunAll() { int src = 2; let a = scope Cell(); a.mF = new [&] () => src; let b = scope Cell(); b.mF = new () => a.Get() * 10; a.mDeps.Add(b); let x = b.Get(); src = 3; let y = b.Get(); a.Touch(); return x - 20 + y - 20 + b.Get() - 30; } }
}

namespace P5
{
	class Program { static double Parse(StringView s, ref int i) { double l = Term(s, ref i); while (i < s.Length) { let c = s[i]; if (c == '+') { i++; l += Term(s, ref i); } else if (c == '-') { i++; l -= Term(s, ref i); } else break; } return l; } static double Term(StringView s, ref int i) { double l = Atom(s, ref i); while (i < s.Length && (s[i] == '*' || s[i] == '/')) { let op = s[i++]; let r = Atom(s, ref i); l = op == '*' ? l * r : l / r; } return l; } static double Atom(StringView s, ref int i) { if (s[i] == '(') { i++; let v = Parse(s, ref i); i++; return v; } int st = i; while (i < s.Length && (s[i].IsNumber || s[i] == '.')) i++; return double.Parse(s[st..<i]).Value; } public static int RunAll() { int i = 0; let v = Parse("2*(3+4)-6/4", ref i); return v == 12.5 && i == 11 ? 0 : 1; } }
}

namespace P6
{
	class Program { static void Print<T>(T[,] m, String o) { for (int r < m.GetLength(0)) { for (int c < m.GetLength(1)) { if (c > 0) o.Append(','); o.AppendF("{}", m[r, c]); } o.Append(';'); } } static T[,] Transpose<T>(T[,] m) { let r = new T[m.GetLength(1), m.GetLength(0)]; for (int i < m.GetLength(0)) for (int j < m.GetLength(1)) r[j, i] = m[i, j]; return r; } public static int RunAll() { int[,] m = new int[2, 3]((1, 2, 3), (4, 5, 6)); defer delete m; let t = Transpose(m); defer delete t; let o = scope String(); Print(t, o); return o == "1,4;2,5;3,6;" ? 0 : 1; } }
}

namespace P7
{
	class Entity { [Flags] public enum F { Solid = 1, Visible = 2, Moving = 4 } public F mF = .Solid | .Visible; public float[3] mPos; public virtual void Tick(float dt) { } } class Mover : Entity { public float[3] mVel = .(1, 0, -1); public this() { mF |= .Moving; } public override void Tick(float dt) { base.Tick(dt); for (int i < 3) mPos[i] += mVel[i] * dt; if (mPos[2] < -1) { mF &= ~.Moving; mVel = default; } } } class Program { public static int RunAll() { let l = scope List<Entity>() { scope Entity(), scope Mover() }; for (int i < 6) for (let e in l) if (e.mF.HasFlag(.Moving)) e.Tick(0.5f); let m = (Mover)l[1]; return (int)(m.mPos[0] * 2) - 3 + (m.mF == .Solid | .Visible ? 0 : 1); } }
}

namespace P8
{
	static class Util { public static int Clamp2(this int v, int lo, int hi) => v < lo ? lo : v > hi ? hi : v; public static T Last2<T>(this List<T> l) => l[l.Count - 1]; public static bool In<T>(this T v, params Span<T> s) where bool : operator T == T { for (let x in s) if (x == v) return true; return false; } } class Program { public static int RunAll() { let l = scope List<int>() { 3, 14 }; return l.Last2().Clamp2(0, 10) - 10 + (3.In(1, 2, 3) ? 0 : 1) + (4.In(1, 2) ? 1 : 0); } }
}

namespace P9
{
	class Program { static int64 Fact(int n) => n <= 1 ? 1 : n * Fact(n - 1); static double Exp(double x) { double s = 0; for (int i <= 20) s += Math.Pow(x, i) / Fact(i); return s; } static float Lerp(float a, float b, float t) => a + (b - a) * t; static (double lo, double hi) Bounds(double[] v) { double lo = double.MaxValue, hi = double.MinValue; for (let x in v) { lo = Math.Min(lo, x); hi = Math.Max(hi, x); } return (lo, hi); } public static int RunAll() { let (lo, hi) = Bounds(scope .(3.5, -1, 2)); let e = Exp(1); return Math.Abs(e - Math.E_d) < 1e-9 && lo == -1 && hi == 3.5 && Lerp(1, 3, 0.25f) == 1.5f && Fact(20) == 2432902008176640000 ? 0 : 1; } }
}

namespace P10
{
	class Reader { uint8* mP; int mN; int mAt; public this(Span<uint8> s) { mP = s.Ptr; mN = s.Length; } public Result<T> Read<T>() where T : struct { if (mAt + sizeof(T) > mN) return .Err; T v = *(T*)(mP + mAt); mAt += sizeof(T); return v; } public Result<void> ReadStr(String o) { let n = Try!(Read<uint8>()); if (mAt + n > mN) return .Err; o.Append((char8*)mP + mAt, n); mAt += n; return .Ok; } } class Program { public static int RunAll() { uint8[10] b = .(1, 0, 3, (.)'a', (.)'b', (.)'c', 5, 0, 0, 0); let r = scope Reader(.(&b, 10)); int v = r.Read<uint16>(); let s = scope String(); if (r.ReadStr(s) case .Err) return 1; let w = r.Read<int32>().Value; return v - 1 + w - 5 + (s == "abc" ? 0 : 1) + (r.Read<int8>() case .Err ? 0 : 1); } }
}

namespace P11
{
	class Program { interface ILog { void Log(StringView s); } class Buf : ILog { public String mS = new .() ~ delete _; public void Log(StringView s) { mS.Append(s, "\n"); } } class Tee : ILog { ILog[] mL ~ delete _; public this(params ILog[] l) { mL = new ILog[l.Count]; l.CopyTo(mL); } public void Log(StringView s) { for (let x in mL) x.Log(s); } } static void Do(ILog l, int n) { for (int i < n) l.Log(scope $"line {i}"); } public static int RunAll() { let a = scope Buf(); let b = scope Buf(); Do(scope Tee(a, b), 2); return a.mS == "line 0\nline 1\n" && a.mS == b.mS ? 0 : 1; } }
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
