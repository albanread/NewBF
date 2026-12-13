// expect: 0
// ordinary programs: parsers, caches, matrices, visitors, trees, floods
using System.Collections;
using System;

namespace P1
{
	class Matrix<T> where T : operator T + T, operator T * T, var { T[] mD; public readonly int mR, mC; public this(int r, int c) { mR = r; mC = c; mD = new T[r * c]; } public ~this() { delete mD; } public ref T this[int r, int c] { get { return ref mD[r * mC + c]; } } public static Matrix<T> operator*(Matrix<T> a, Matrix<T> b) { let m = new Matrix<T>(a.mR, b.mC); for (int i < a.mR) for (int j < b.mC) { T s = default; for (int k < a.mC) s = s + a[i, k] * b[k, j]; m[i, j] = s; } return m; } } class Program { public static int RunAll() { let a = scope Matrix<int>(2, 2); a[0, 0] = 1; a[0, 1] = 1; a[1, 0] = 1; let b = a * a; defer delete b; return b[0, 0] - 2 + b[1, 1] - 1; } }
}

namespace P2
{
	enum Tok { case Num(double v); case Op(char8 c); case End; } class Lexer { StringView mS; int mP; public this(StringView s) { mS = s; } public Tok Next() { while (mP < mS.Length && mS[mP].IsWhiteSpace) mP++; if (mP >= mS.Length) return .End; let c = mS[mP]; if (c.IsDigit) { let st = mP; while (mP < mS.Length && (mS[mP].IsDigit || mS[mP] == '.')) mP++; return .Num(double.Parse(mS.Substring(st, mP - st))); } mP++; return .Op(c); } } class Parser { Lexer mL ~ delete _; Tok mT; public this(StringView s) { mL = new Lexer(s); mT = mL.Next(); } void Adv() { mT = mL.Next(); } double Prim() { switch (mT) { case .Num(let v): Adv(); return v; case .Op('('): Adv(); let v = Expr(); Adv(); return v; case .Op('-'): Adv(); return -Prim(); default: return 0; } } double Term() { var l = Prim(); while (mT case .Op(let c)) { if (c != '*' && c != '/') break; Adv(); let r = Prim(); if (c == '*') l *= r; else l /= r; } return l; } public double Expr() { var l = Term(); while (true) { if (mT case .Op('+')) { Adv(); l += Term(); } else if (mT case .Op('-')) { Adv(); l -= Term(); } else break; } return l; } } class Program { public static int RunAll() { let p = scope Parser("2 * (3 + 4) - 10 / 4 - -1.5"); return (int)p.Expr() - 13; } }
}

namespace P3
{
	class LRU<K, V> where K : IHashable { class Entry { public K k; public V v; public Entry mPrev, mNext; } Dictionary<K, Entry> mMap = new .() ~ delete _; Entry mHead, mTail; int mCap; public this(int cap) { mCap = cap; } public ~this() { var e = mHead; while (e != null) { let n = e.mNext; delete e; e = n; } } void Unlink(Entry e) { if (e.mPrev != null) e.mPrev.mNext = e.mNext; else mHead = e.mNext; if (e.mNext != null) e.mNext.mPrev = e.mPrev; else mTail = e.mPrev; e.mPrev = e.mNext = null; } void Front(Entry e) { e.mNext = mHead; if (mHead != null) mHead.mPrev = e; mHead = e; if (mTail == null) mTail = e; } public bool Get(K k, out V v) { if (mMap.TryGetValue(k, let e)) { Unlink(e); Front(e); v = e.v; return true; } v = default; return false; } public void Put(K k, V v) { if (mMap.TryGetValue(k, var e)) { e.v = v; Unlink(e); Front(e); return; } if (mMap.Count >= mCap) { let t = mTail; Unlink(t); mMap.Remove(t.k); delete t; } let n = new Entry() { k = k, v = v }; mMap[k] = n; Front(n); } } class Program { public static int RunAll() { let c = scope LRU<int, int>(2); c.Put(1, 10); c.Put(2, 20); c.Get(1, let a); c.Put(3, 30); return (c.Get(2, ?) ? 1 : 0) + a - 10 + (c.Get(3, let z) ? z - 30 : 5); } }
}

namespace P4
{
	class Program { [Inline] static uint32 Rotl(uint32 x, int32 r) => (x << r) | (x >> (32 - r)); static uint32 Hash(Span<uint8> d, uint32 seed = 0) { uint32 h = seed ^ 0x9E3779B9; for (let b in d) { h ^= b; h *= 0x01000193; h = Rotl(h, 5); } h ^= h >> 16; h &*= 0x85ebca6b; return h; } public static int RunAll() { uint8[4] d = .(1, 2, 3, 4); let h = Hash(d); let h2 = Hash(.(&d, 4)); let s = "abcd"; let h3 = Hash(.((uint8*)s.Ptr, s.Length), 7); uint64 w = ((uint64)h << 32) | h3; return h == h2 && h != 0 && (uint32)w == h3 && (uint32)(w >> 32) == h ? 0 : 1; } }
}

namespace P5
{
	interface IVisitor<R> { R Visit(Num n); R Visit(Add n); } abstract class Ex { public abstract int AcceptI(IVisitor<int> v); } class Num : Ex { public int v; public this(int n) { v = n; } public override int AcceptI(IVisitor<int> t) => t.Visit(this); } class Add : Ex { public Ex a ~ delete _, b ~ delete _; public this(Ex x, Ex y) { a = x; b = y; } public override int AcceptI(IVisitor<int> t) => t.Visit(this); } class Ev : IVisitor<int> { public int Visit(Num n) => n.v; public int Visit(Add n) => n.a.AcceptI(this) + n.b.AcceptI(this); } class Depth : IVisitor<int> { public int Visit(Num n) => 1; public int Visit(Add n) => 1 + Math.Max(n.a.AcceptI(this), n.b.AcceptI(this)); } class Program { public static int RunAll() { Ex e = scope Add(new Num(1), new Add(new Num(2), new Num(3))); return e.AcceptI(scope Ev()) - 6 + e.AcceptI(scope Depth()) - 3; } }
}

namespace P6
{
	class Program { public static int RunAll() { String s = scope .("the quick brown fox the end the"); let counts = scope Dictionary<String, int>(); defer { for (let k in counts.Keys) delete k; } for (let w in s.Split(' ')) { if (counts.TryAddAlt(w, let kp, let vp)) { *kp = new String(w); *vp = 1; } else (*vp)++; } let ks = scope List<String>(); for (let kv in counts) ks.Add(kv.key); ks.Sort(scope (a, b) => { int c = counts[b] <=> counts[a]; return c != 0 ? c : String.Compare(a, b, false); }); let o = scope String(); for (let k in ks) { if (@k.Index > 0) o.Append(','); o.AppendF("{}:{}", k, counts[k]); } return o == "the:3,brown:1,end:1,fox:1,quick:1" ? 0 : 1; } }
}

namespace P7
{
	struct Vec2 { public float x, y; public this(float a, float b) { x = a; y = b; } public float Len => Math.Sqrt(x * x + y * y); public static Vec2 operator+(Vec2 a, Vec2 b) => .(a.x + b.x, a.y + b.y); public static Vec2 operator*(Vec2 a, float s) => .(a.x * s, a.y * s); public static Vec2 operator-(Vec2 a) => .(-a.x, -a.y); public static bool operator==(Vec2 a, Vec2 b) => a.x == b.x && a.y == b.y; public void operator+=(Vec2 o) mut { x += o.x; y += o.y; } public static implicit operator Vec2((float, float) t) => .(t.0, t.1); } class Body { public Vec2 mPos, mVel; public float mMass = 1; public void Step(float dt) { mPos += mVel * dt; if (mPos.y < 0) { mPos.y = -mPos.y; mVel = .(mVel.x, -mVel.y * 0.5f); } } } class Program { public static int RunAll() { let b = scope Body() { mPos = .(0, 1), mVel = .(1, -2) }; for (int i < 4) b.Step(0.5f); Vec2 v = (3f, 4f); return (b.mPos.x == 2 ? 0 : 1) + (int)v.Len - 5 + ((-v) == Vec2(-3, -4) ? 0 : 1) + (b.mVel.y > 0 ? 0 : 1); } }
}

namespace P8
{
	class Program { enum State { Idle, Running, Paused, Done; public bool IsFinal => this == .Done; public static State Parse(StringView s) { switch (s) { case "run": return .Running; case "pause": return .Paused; default: return .Idle; } } } static State Step(State s, StringView cmd) { switch ((s, cmd)) { case (.Idle, "start"): return .Running; case (.Running, "pause"): return .Paused; case (.Paused, "start"): return .Running; case (_, "stop"): return .Done; default: return s; } } public static int RunAll() { State s = .Idle; for (let c in StringView[?]("start", "pause", "bad", "start", "stop")) s = Step(s, c); return s.IsFinal && State.Parse("pause") == .Paused ? 0 : 1; } }
}

namespace P9
{
	class Pool<T> where T : class, new, delete { List<T> mFree = new .() ~ DeleteContainerAndItems!(_); int mMade; public int Made => mMade; public T Get() { if (mFree.Count > 0) return mFree.PopBack(); mMade++; return new T(); } public void Put(T t) => mFree.Add(t); } class Bullet { public int x; } class Program { public static int RunAll() { let p = scope Pool<Bullet>(); let a = p.Get(); let b = p.Get(); a.x = 5; p.Put(a); let c = p.Get(); int r = c.x - 5; p.Put(b); p.Put(c); return r + p.Made - 2; } }
}

namespace P10
{
	class Program { static void Quick<T>(Span<T> a) where int : operator T <=> T { if (a.Length < 2) return; let p = a[a.Length / 2]; int i = 0, j = a.Length - 1; while (i <= j) { while (a[i] < p) i++; while (a[j] > p) j--; if (i <= j) { Swap!(a[i], a[j]); i++; j--; } } Quick(a.Slice(0, j + 1)); Quick(a.Slice(i)); } public static int RunAll() { int[] a = scope .(5, 2, 9, 1, 5, 6, -3); Quick<int>(a); for (int i = 1; i < a.Count; i++) if (a[i - 1] > a[i]) return 1; let f = scope float[](2, 1); Quick<float>(f); return f[0] == 1 ? 0 : 2; } }
}

namespace P11
{
	class Program { static int Collatz(int n, Dictionary<int, int> memo) { if (n == 1) return 0; if (memo.TryGetValue(n, let v)) return v; int r = 1 + Collatz(n % 2 == 0 ? n / 2 : 3 * n + 1, memo); memo[n] = r; return r; } public static int RunAll() { let m = scope Dictionary<int, int>(); (int n, int len) best = (0, 0); for (int i in 1...30) { let l = Collatz(i, m); if (l > best.len) best = (i, l); } return best.n - 27 + best.len - 111; } }
}

namespace P12
{
	class Program { const int W = 8, H = W / 2; static char8[W * H] sG; static void Put(int x, int y, char8 c) { if (x >= 0 && x < W && y >= 0 && y < H) sG[y * W + x] = c; } static int Flood(int x, int y) { if (x < 0 || y < 0 || x >= W || y >= H || sG[y * W + x] != '.') return 0; sG[y * W + x] = '#'; return 1 + Flood(x + 1, y) + Flood(x - 1, y) + Flood(x, y + 1) + Flood(x, y - 1); } public static int RunAll() { for (var c in ref sG) c = '.'; for (int y < H) Put(3, y, '|'); return Flood(0, 0) - 12 + Flood(7, 3) - 16; } }
}

namespace P13
{
	class Program { static Result<int> Div(int a, int b) { if (b == 0) return .Err; return a / b; } static Result<int> Calc(int a, int b, int c) { let x = Try!(Div(a, b)); int y = Try!(Div(x, c)); return x + y; } public static int RunAll() { int r = 0; if (Calc(8, 2, 2) case .Ok(let v)) r = v; if (Calc(1, 0, 1) case .Err) r += 10; switch (Calc(1, 1, 0)) { case .Ok: r += 100; case .Err: r += 20; } int d = Calc(1, 0, 0).GetValueOrDefault(); return r + d - 36; } }
}

namespace P14
{
	class Program { static int sLog; class Res : IDisposable { int mN; public this(int n) { mN = n; } public void Dispose() { sLog = sLog * 10 + mN; } } static void Use() { using (let a = scope Res(1)) { using (let b = scope Res(2)) { sLog = sLog * 10 + 5; } } let c = scope Res(3); defer c.Dispose(); sLog = sLog * 10 + 4; } public static int RunAll() { Use(); return sLog - 52143; } }
}

namespace P15
{
	class Program { [CRepr] struct Hdr { public char8[4] mMagic; public uint16 mVer; public uint16 mN; } static int Write(List<uint8> o, Hdr h) { var h; o.AddRange(Span<uint8>((uint8*)&h, sizeof(Hdr))); return o.Count; } static bool Read(Span<uint8> s, out Hdr h) { h = ?; if (s.Length < sizeof(Hdr)) return false; Internal.MemCpy(&h, s.Ptr, sizeof(Hdr)); return h.mMagic[0] == 'B'; } public static int RunAll() { let l = scope List<uint8>(); Hdr h = .() { mMagic = .('B', 'E', 'E', 'F'), mVer = 3, mN = 0x1234 }; Write(l, h); if (!Read(l, let g)) return 1; return g.mVer - 3 + (g.mN >> 8) - 0x12 + l.Count - 8; } }
}

namespace P16
{
	class Program { delegate int BinOp(int a, int b); static int Fold(Span<int> s, int init, BinOp f) { int a = init; for (let x in s) a = f(a, x); return a; } static void Each<T>(List<T> l, delegate void(T, int) f) { for (let x in l) f(x, @x.Index); } static delegate int(int) Adder(int n) { return new (x) => x + n; } public static int RunAll() { int[4] a = .(1, 2, 3, 4); int m = Fold(a, 1, scope (x, y) => x * y); int s = Fold(a, 0, scope (x, y) => Math.Max(x, y)); let l = scope List<String>() { "a", "bb" }; int t = 0; Each(l, scope [&t](w, i) => { t += w.Length * (i + 1); }); let add = Adder(5); defer delete add; return m - 24 + s - 4 + t - 5 + add(1) - 6; } }
}

namespace P17
{
	class Grid { int mW, mH; uint8[] mC ~ delete _; public this(int w, int h) { mW = w; mH = h; mC = new .[w * h]; } public int At(int x, int y) => mC[((y + mH) % mH) * mW + (x + mW) % mW]; public void Set(StringView rows) { int y = 0; for (let r in rows.Split('\n')) { for (let c in r.RawChars) mC[y * mW + @c.Index] = c == '#' ? 1 : 0; y++; } } public void Step() { let n = new uint8[mC.Count]; for (int y < mH) for (int x < mW) { int s = 0; for (int dy = -1; dy <= 1; dy++) for (int dx = -1; dx <= 1; dx++) if (dx != 0 || dy != 0) s += At(x + dx, y + dy); n[y * mW + x] = (s == 3 || s == 2 && At(x, y) == 1) ? 1 : 0; } delete mC; mC = n; } public int Live { get { int s = 0; for (let c in mC) s += c; return s; } } } class Program { public static int RunAll() { let g = scope Grid(5, 5); g.Set(".....\n..#..\n..#..\n..#..\n....."); g.Step(); return g.Live - 3 + g.At(1, 2) - 1 + g.At(2, 1); } }
}

namespace P18
{
	class Bank { public enum Err { case NoFunds; case NoAccount(int id); case Frozen; } Dictionary<int, double> mA = new .() ~ delete _; public void Open(int id, double v) => mA[id] = v; public Result<double, Err> Draw(int id, double v) { if (!mA.ContainsKey(id)) return .Err(.NoAccount(id)); var b = ref mA[id]; if (b < v) return .Err(.NoFunds); b -= v; return b; } } class Program { public static int RunAll() { let b = scope Bank(); b.Open(1, 10); int r = 0; switch (b.Draw(1, 4)) { case .Ok(let v): r += (int)v; case .Err: return 1; } if (b.Draw(1, 100) case .Err(let e)) { if (e case .NoFunds) r += 10; } switch (b.Draw(7, 1)) { case .Err(.NoAccount(let id)): r += id * 100; case .Err(let o): return 3; case .Ok: return 2; } return r - 716; } }
}

namespace P19
{
	class Big { const int N = 8; uint32[N] mD; public this(uint32 v = 0) { mD[0] = v; } public void Mul(uint32 m) { uint64 c = 0; for (var d in ref mD) { uint64 t = (uint64)d * m + c; d = (uint32)t; c = t >> 32; } } public uint32 DivMod(uint32 q) { uint64 r = 0; for (int i = N - 1; i >= 0; i--) { uint64 t = (r << 32) | mD[i]; mD[i] = (uint32)(t / q); r = t % q; } return (uint32)r; } bool Zero { get { for (let d in mD) if (d != 0) return false; return true; } } public override void ToString(String s) { char8[100] b = default; int n = 0; repeat { b[n++] = (char8)('0' + (int32)DivMod(10)); } while (!Zero); while (n > 0) s.Append(b[--n]); } } class Program { public static int RunAll() { let b = scope Big(1); for (uint32 i = 2; i <= 25; i++) b.Mul(i); let s = b.ToString(.. scope .()); return s == "15511210043330985984000000" ? 0 : 1; } }
}

namespace P20
{
	class Program { struct Span2 { public int a, b; public int Len => b - a; } static List<Span2> Merge(List<Span2> l) { let o = new List<Span2>(); l.Sort(scope (x, y) => x.a <=> y.a); for (let s in l) { if (o.Count > 0 && o.Back.b >= s.a) { var t = ref o[o.Count - 1]; t.b = Math.Max(t.b, s.b); } else o.Add(s); } return o; } public static int RunAll() { let l = scope List<Span2>(); l.Add(.() { a = 5, b = 7 }); l.Add(.() { a = 1, b = 3 }); l.Add(Span2() { a = 2, b = 4 }); let m = Merge(l); defer delete m; return m.Count - 2 + m[0].Len - 3 + m[1].a - 5; } }
}

namespace P21
{
	class Emitter { public Event<delegate void(StringView, int)> mOn ~ _.Dispose(); public void Fire(StringView n, int v) => mOn(n, v); } class Log { public String mS = new .() ~ delete _; public void Take(StringView n, int v) { if (!mS.IsEmpty) mS.Append("; "); mS.AppendF("{0}={1}", n, v); } } class Program { public static int RunAll() { let e = scope Emitter(); let l = scope Log(); e.mOn.Add(new => l.Take); e.Fire("a", 1); e.Fire("b", 2); return l.mS == "a=1; b=2" ? 0 : 1; } }
}

namespace P22
{
	class Heap<T> where bool : operator T < T { List<T> mL = new .() ~ delete _; public bool IsEmpty => mL.IsEmpty; public void Push(T v) { mL.Add(v); int i = mL.Count - 1; while (i > 0) { int p = (i - 1) / 2; if (!(mL[i] < mL[p])) break; Swap!(mL[i], mL[p]); i = p; } } public T Pop() { T r = mL[0]; mL[0] = mL.Back; mL.PopBack(); int i = 0; while (true) { int l = i * 2 + 1, b = i; if (l < mL.Count && mL[l] < mL[b]) b = l; if (l + 1 < mL.Count && mL[l + 1] < mL[b]) b = l + 1; if (b == i) break; Swap!(mL[i], mL[b]); i = b; } return r; } } struct Job { public int p; public StringView n; public this(int a, StringView b) { p = a; n = b; } public static bool operator<(Job a, Job b) => a.p < b.p; } class Program { public static int RunAll() { let h = scope Heap<Job>(); h.Push(.(3, "c")); h.Push(.(1, "a")); h.Push(.(2, "b")); let s = scope String(); while (!h.IsEmpty) s.Append(h.Pop().n); let g = scope Heap<int>(); for (let x in int[?](4, 2, 8)) g.Push(x); return (s == "abc" ? 0 : 1) + g.Pop() - 2; } }
}

namespace P23
{
	class Program { static void Dijkstra(int[,] w, int src, int[] d) { let n = w.GetLength(0); let done = scope bool[n]; for (var x in ref d) x = int.MaxValue; d[src] = 0; for (int it < n) { int u = -1; for (int i < n) if (!done[i] && d[i] != int.MaxValue && (u == -1 || d[i] < d[u])) u = i; if (u < 0) break; done[u] = true; for (int v < n) { let c = w[u, v]; if (c > 0 && d[u] + c < d[v]) d[v] = d[u] + c; } } } public static int RunAll() { let w = scope int[4, 4]; w[0, 1] = 1; w[1, 2] = 2; w[0, 2] = 9; let d = scope int[4]; Dijkstra(w, 0, d); return d[2] - 3 + (d[3] == int.MaxValue ? 0 : 1); } }
}

namespace P24
{
	class Program { static int Lev(StringView a, StringView b) { int[] p = scope .[b.Length + 1], c = scope .[b.Length + 1]; for (int i <= b.Length) p[i] = i; for (int i = 1; i <= a.Length; i++) { c[0] = i; for (int j = 1; j <= b.Length; j++) { int cost = a[i - 1] == b[j - 1] ? 0 : 1; c[j] = Math.Min(Math.Min(c[j - 1] + 1, p[j] + 1), p[j - 1] + cost); } Swap!(p, c); } return p[b.Length]; } public static int RunAll() { return Lev("kitten", "sitting") - 3 + Lev("", "abc") - 3; } }
}

namespace P25
{
	abstract class Shape { public abstract float Area { get; } public virtual StringView Name => "shape"; public static int operator<=>(Shape a, Shape b) => a.Area <=> b.Area; } class Sq : Shape { float s; public this(float x) { s = x; } public override float Area => s * s; public override StringView Name => "sq"; } class Ci : Shape { float r; public this(float x) { r = x; } public override float Area { get { return Math.PI_f * r * r; } } } class Program { public static int RunAll() { let l = scope List<Shape>() { scope Sq(3), scope Ci(1), scope Sq(1) }; l.Sort(scope (a, b) => a <=> b); let s = scope String(); for (let x in l) s.AppendF("{} ", x.Name); s.TrimEnd(); return s == "sq shape sq" ? 0 : 1; } }
}

namespace P26
{
	class Program { static bool Match(StringView p, StringView s) { if (p.IsEmpty) return s.IsEmpty; let c = p[0]; let rest = p.Substring(1); if (c == '*') { for (int i <= s.Length) if (Match(rest, s.Substring(i))) return true; return false; } return !s.IsEmpty && (c == '?' || c == s[0]) && Match(rest, s.Substring(1)); } public static int RunAll() { return Match("a*c?", "abbcd") && !Match("a*z", "abc") && Match("*", "") ? 0 : 1; } }
}

namespace P27
{
	class Program { static int sN; static this() { sN = 5; } static ~this() { } class A { public static int sC; public int mI = ++sC; public ~this() { sC--; } } public static int RunAll() { { let a = scope A(); let b = scope A[2]; b[0] = scope .(); if (A.sC != 2) return 1; } if (A.sC != 0) return 2; let x = new A(); delete x; return sN - 5 + A.sC; } }
}

namespace P28
{
	class Program { static void Fmt(String o, params Object[] a) { for (let x in a) { if (x == null) { o.Append("nil"); continue; } switch (x.GetType()) { case typeof(int32): o.AppendF("i{}", (int32)x); case typeof(String): o.Append((String)x); default: x.ToString(o); } o.Append('|'); } } public static int RunAll() { let o = scope String(); Fmt(o, (int32)4, "s", 2.5f, 'c'); return o == "i4|s|2.5|c|" ? 0 : 1; } }
}

namespace P29
{
	class Program { struct Rgb : this(uint8 r, uint8 g, uint8 b) { public uint32 Packed => ((uint32)r << 16) | ((uint32)g << 8) | b; public static Rgb Lerp(Rgb a, Rgb c, float t) => .((uint8)(a.r + (c.r - a.r) * t), (uint8)Math.Round(a.g + (c.g - a.g) * t), (uint8)(a.b * (1 - t) + c.b * t)); } public static int RunAll() { let m = Rgb.Lerp(.(0, 0, 0), .(200, 100, 50), 0.5f); return m.r - 100 + m.g - 50 + m.b - 25 + (m.Packed == 0x643219 ? 0 : 1); } }
}

namespace P30
{
	class Tree<K, V> where int : operator K <=> K { class N { public K k; public V v; public N l ~ delete _, r ~ delete _; } N mRoot ~ delete _; public int Count { get; private set; } public bool Add(K k, V v) { N* at = &mRoot; while (*at != null) { let c = k <=> (*at).k; if (c == 0) { (*at).v = v; return false; } at = c < 0 ? &(*at).l : &(*at).r; } *at = new .() { k = k, v = v }; Count++; return true; } public void Walk(delegate void(K, V) f) { Go(mRoot, f); void Go(N n, delegate void(K, V) f) { if (n == null) return; Go(n.l, f); f(n.k, n.v); Go(n.r, f); } } } class Program { public static int RunAll() { let t = scope Tree<int, int>(); for (let k in int[?](5, 2, 8, 1, 2)) t.Add(k, k * k); int s = 0; t.Walk(scope [&](k, v) => { s = s * 10 + k; }); return s - 1258 + t.Count - 4; } }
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
		if (P17.Program.RunAll() != 0) { Console.WriteLine("P17: {}", P17.Program.RunAll()); return 17; }
		if (P18.Program.RunAll() != 0) { Console.WriteLine("P18: {}", P18.Program.RunAll()); return 18; }
		if (P19.Program.RunAll() != 0) { Console.WriteLine("P19: {}", P19.Program.RunAll()); return 19; }
		if (P20.Program.RunAll() != 0) { Console.WriteLine("P20: {}", P20.Program.RunAll()); return 20; }
		if (P21.Program.RunAll() != 0) { Console.WriteLine("P21: {}", P21.Program.RunAll()); return 21; }
		if (P22.Program.RunAll() != 0) { Console.WriteLine("P22: {}", P22.Program.RunAll()); return 22; }
		if (P23.Program.RunAll() != 0) { Console.WriteLine("P23: {}", P23.Program.RunAll()); return 23; }
		if (P24.Program.RunAll() != 0) { Console.WriteLine("P24: {}", P24.Program.RunAll()); return 24; }
		if (P25.Program.RunAll() != 0) { Console.WriteLine("P25: {}", P25.Program.RunAll()); return 25; }
		if (P26.Program.RunAll() != 0) { Console.WriteLine("P26: {}", P26.Program.RunAll()); return 26; }
		if (P27.Program.RunAll() != 0) { Console.WriteLine("P27: {}", P27.Program.RunAll()); return 27; }
		if (P28.Program.RunAll() != 0) { Console.WriteLine("P28: {}", P28.Program.RunAll()); return 28; }
		if (P29.Program.RunAll() != 0) { Console.WriteLine("P29: {}", P29.Program.RunAll()); return 29; }
		if (P30.Program.RunAll() != 0) { Console.WriteLine("P30: {}", P30.Program.RunAll()); return 30; }
		return 0;
	}
}
