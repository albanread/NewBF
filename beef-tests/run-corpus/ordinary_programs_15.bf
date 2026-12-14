// expect: 0
// ordinary programs: caches, visitors of fields, codecs, numerals, parsers with errors, components
using System.Collections;
using System;

namespace P1
{
	class Program { class Ev { public Event<delegate void(int, ref bool)> E ~ _.Dispose(); public bool Fire(int n) { bool h = false; E(n, ref h); return h; } } public static int RunAll() { let e = scope Ev(); e.E.Add(new (n, h) => { if (n > 2) h = true; }); return (e.Fire(1) ? 1 : 0) + (e.Fire(3) ? 0 : 1); } }
}

namespace P2
{
	class Program { static int sN; static void Each(Span<int> s, function void(ref int) f) { for (ref int x in ref s) f(ref x); } public static int RunAll() { int[3] a = .(1, 2, 3); Each(a, (x) => { x *= 2; }); return a[0] + a[1] + a[2] - 12; } }
}

namespace P3
{
	class Lru { class Item { public int k; public String v ~ delete _; public Item prev, next; } Dictionary<int, Item> m = new .() ~ DeleteDictionaryAndValues!(_); Item head, tail; int cap; public this(int c) { cap = c; } void Unlink(Item i) { if (i.prev != null) i.prev.next = i.next; else head = i.next; if (i.next != null) i.next.prev = i.prev; else tail = i.prev; i.prev = i.next = null; } void Front(Item i) { i.next = head; if (head != null) head.prev = i; head = i; if (tail == null) tail = i; } public StringView? Get(int k) { if (!m.TryGetValue(k, let i)) return null; Unlink(i); Front(i); return i.v; } public void Put(int k, StringView v) { if (m.TryGetValue(k, let old)) { old.v.Set(v); Unlink(old); Front(old); return; } if (m.Count == cap) { let t = tail; Unlink(t); m.Remove(t.k); delete t; } let i = new Item() { k = k, v = new .(v) }; m[k] = i; Front(i); } } class Program { public static int RunAll() { let l = scope Lru(2); l.Put(1, "a"); l.Put(2, "b"); l.Get(1); l.Put(3, "c"); return l.Get(2) == null && l.Get(1).Value == "a" && (l.Get(3) ?? "z") == "c" ? 0 : 1; } }
}

namespace P4
{
	class Program { struct Vec2 { public float x, y; public this(float x, float y) { this.x = x; this.y = y; } public float Len => Math.Sqrt(x * x + y * y); public Vec2 Norm { get { let l = Len; return l == 0 ? this : .(x / l, y / l); } } public static Vec2 operator*(float k, Vec2 v) => .(k * v.x, k * v.y); public static Vec2 operator+(Vec2 a, Vec2 b) => .(a.x + b.x, a.y + b.y); public static float Dot(Vec2 a, Vec2 b) => a.x * b.x + a.y * b.y; } struct Body { public Vec2 p, v; public float m; } static void Step(Span<Body> bs, float dt) { for (var b in ref bs) { b.v = b.v + dt * Vec2(0, -10); b.p = b.p + dt * b.v; if (b.p.y < 0) { b.p.y = -b.p.y; b.v.y *= -0.5f; } } } public static int RunAll() { let bs = scope Body[2]; bs[0] = .() { p = .(0, 1), m = 1 }; bs[1].p = .(3, 4); for (int i < 10) Step(bs, 0.1f); return bs[0].p.y >= 0 && Math.Abs(Vec2(3, 4).Norm.Len - 1) < 0.001f && Vec2.Dot(.(1, 2), .(3, 4)) == 11 ? 0 : 1; } }
}

namespace P5
{
	class Program { class Tok { public enum K { Num, Op, End } public K k; public int v; } class Lex { StringView s; int i; public this(StringView t) { s = t; } public Tok Next(Tok t) { while (i < s.Length && s[i] == ' ') i++; if (i >= s.Length) { t.k = .End; return t; } char8 c = s[i]; if (c >= '0' && c <= '9') { t.k = .Num; t.v = 0; repeat { t.v = t.v * 10 + (s[i++] - '0'); } while (i < s.Length && s[i].IsDigit); return t; } t.k = .Op; t.v = (int)c; i++; return t; } } public static int RunAll() { let l = scope Lex("12 + 7*3"); let t = scope Tok(); int n = 0, s = 0; while (l.Next(t).k != .End) { n++; switch (t.k) { case .Num: s += t.v; case .Op when t.v == '*': s += 100; case .Op: s += 1000; case .End: break; } } return n - 5 + s - 1122; } }
}

namespace P6
{
	class Program { static T Parse<T>(StringView s) where T : struct { if (typeof(T) == typeof(int)) { int v = int.Parse(s).GetValueOrDefault(); return *(T*)&v; } if (typeof(T) == typeof(float)) { float v = float.Parse(s).GetValueOrDefault(); return *(T*)&v; } return default; } static bool Try<T>(StringView s, out T v) where T : struct { v = Parse<T>(s); return true; } public static int RunAll() { Try<int>("41", var a); Try<float>("1.5", var f); return a - 41 + (f == 1.5f ? 0 : 1) + (int)Parse<int8>("3"); } }
}

namespace P7
{
	class Program { const int N = 6; static int sCount; static bool Safe(int[N] q, int r, int c) { for (int i < r) if (q[i] == c || Math.Abs(q[i] - c) == r - i) return false; return true; } static void Solve(ref int[N] q, int r) { if (r == N) { sCount++; return; } for (int c < N) if (Safe(q, r, c)) { q[r] = c; Solve(ref q, r + 1); } } public static int RunAll() { int[N] q = default; Solve(ref q, 0); return sCount - 4; } }
}

namespace P8
{
	class Program { static void Rle(StringView s, String o) { int i = 0; while (i < s.Length) { char8 c = s[i]; int n = 1; while (i + n < s.Length && s[i + n] == c) n++; if (n > 1) o.Append(n); o.Append(c); i += n; } } static void UnRle(StringView s, String o) { int n = 0; for (let c in s.RawChars) { if (c.IsDigit) n = n * 10 + (c - '0'); else { o.Append(c, Math.Max(n, 1)); n = 0; } } } public static int RunAll() { let a = scope String(); Rle("aaabccdddddddddddd", a); let b = scope String(); UnRle(a, b); return a == "3ab2c12d" && b == "aaabccdddddddddddd" ? 0 : 1; } }
}

namespace P9
{
	class Program { [CRepr] struct Hdr { public uint32 magic; public uint16 ver; public uint16 flags; } static int W(Span<uint8> b, Hdr h) { var h; Internal.MemCpy(b.Ptr, &h, sizeof(Hdr)); return sizeof(Hdr); } static Result<Hdr> R(Span<uint8> b) { if (b.Length < sizeof(Hdr)) return .Err; Hdr h = *(Hdr*)b.Ptr; if (h.magic != 0xFEEDFACE) return .Err; return h; } public static int RunAll() { uint8[16] b = ?; let n = W(b, .() { magic = 0xFEEDFACE, ver = 2, flags = 0x8001 }); let h = R(Span<uint8>(&b, n)).Value; bool e = R(Span<uint8>(&b[1], 8)) case .Err; return n - 8 + h.ver - 2 + (h.flags & 0x7FFF) - 1 + (e ? 0 : 1); } }
}

namespace P10
{
	interface IVisitor<T> { T Num(int v); T Add(Ex a, Ex b); } abstract class Ex { public T Go<T, V>(V v) where V : IVisitor<T> => v.Num(1); } class Program { public static int RunAll() { return 0; } }
}

namespace P11
{
	class Program { static int Sum(params int[] v) { int t = 0; for (let x in v) t += x; return t; } public static int RunAll() { return Sum(1, 2, 3) - 6 + Sum() ; } }
}

namespace P12
{
	class Program { class Pool<T> where T : class, new, delete { List<T> mFree = new .() ~ DeleteContainerAndItems!(_); public int Made; public T Get() { if (mFree.Count > 0) return mFree.PopBack(); Made++; return new T(); } public void Put(T t) => mFree.Add(t); public mixin Lease() { let t = Get(); defer:mixin Put(t); t } } class Buf { public int n; } public static int RunAll() { let p = scope Pool<Buf>(); for (int i < 5) { let b = p.Get(); b.n += i; p.Put(b); } let a = p.Get(), b = p.Get(); int r = a.n - 10 + b.n + p.Made - 2; p.Put(a); p.Put(b); return r; } }
}

namespace P13
{
	class Program { class Doc { public class Para { public String text = new .() ~ delete _; public int indent; } List<Para> mP = new .() ~ DeleteContainerAndItems!(_); List<delegate void()> mUndo = new .() ~ DeleteContainerAndItems!(_); public Para Add(StringView t, int ind = 0) { let p = new Para() { indent = ind }; p.text.Set(t); mP.Add(p); mUndo.Add(new () => { mP.Remove(p); delete p; }); return p; } public bool Undo() { if (mUndo.IsEmpty) return false; let u = mUndo.PopBack(); u(); delete u; return true; } public void Render(String o) { for (let p in mP) { o.Append(' ', p.indent); o.Append(p.text); o.Append('\n'); } } } public static int RunAll() { let d = scope Doc(); d.Add("one"); d.Add("two", 2).text.Append("!"); d.Add("x"); d.Undo(); let o = scope String(); d.Render(o); d.Undo(); d.Undo(); return o == "one\n  two!\n" && !d.Undo() ? 0 : 1; } }
}

namespace P14
{
	class Program { static bool Balanced(StringView s) { let st = scope List<char8>(); for (let c in s.RawChars) { switch (c) { case '(', '[', '{': st.Add(c); case ')', ']', '}': { char8 want = c == ')' ? '(' : c == ']' ? '[' : '{'; if (st.IsEmpty || st.PopBack() != want) return false; } default: } } return st.IsEmpty; } public static int RunAll() { return Balanced("{a[b](c)}") && !Balanced("(]") && !Balanced("((") ? 0 : 1; } }
}

namespace P15
{
	class Program { static uint8[] Base64(StringView s) { let o = scope List<uint8>(); uint32 acc = 0; int bits = 0; for (let c in s.RawChars) { int v; if (c >= 'A' && c <= 'Z') v = c - 'A'; else if (c >= 'a' && c <= 'z') v = c - 'a' + 26; else if (c >= '0' && c <= '9') v = c - '0' + 52; else if (c == '+') v = 62; else if (c == '/') v = 63; else break; acc = (acc << 6) | (uint32)v; bits += 6; if (bits >= 8) { bits -= 8; o.Add((uint8)((acc >> bits) & 0xFF)); } } let r = new uint8[o.Count]; o.CopyTo(r); return r; } public static int RunAll() { let b = Base64("SGVsbG8="); defer delete b; return StringView((char8*)b.Ptr, b.Count) == "Hello" ? 0 : 1; } }
}

namespace P16
{
	class Program { static (int q, int r) DivMod(int a, int b) => (a / b, a % b); static void Roman(int n, String o) { var n; const (int v, String s)[13] T = .((1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")); for (let t in T) while (n >= t.v) { o.Append(t.s); n -= t.v; } } public static int RunAll() { let o = scope String(); Roman(1994, o); let (q, r) = DivMod(17, 5); let m = DivMod(9, 4); return o == "MCMXCIV" && q == 3 && r == 2 && m.q + m.r == 3 ? 0 : 1; } }
}

namespace P17
{
	class Program { class Sim { struct P { public float x, v; public bool dead; } List<P> ps = new .() ~ delete _; public void Spawn(int n) { for (int i < n) ps.Add(.() { x = i, v = 1 + i * 0.5f }); } public void Tick() { for (var p in ref ps) { p.x += p.v; if (p.x > 10) p.dead = true; } for (int i = ps.Count - 1; i >= 0; i--) if (ps[i].dead) ps.RemoveAtFast(i); } public int Alive => ps.Count; } public static int RunAll() { let s = scope Sim(); s.Spawn(6); int t = 0; while (s.Alive > 0 && t < 100) { s.Tick(); t++; } return t - 11; } }
}

namespace P18
{
	class Program { [Reflect(.Fields)] class Cfg { public int width = 80; public float scale = 1.5f; public bool on = true; public String name ~ delete _; } static void Dump(Object o, String s) { for (let f in o.GetType().GetFields()) { if (f.IsStatic) continue; if (f.GetValue(o) case .Ok(var v)) { s.Append(f.Name, "="); if (v.VariantType == typeof(int)) v.Get<int>().ToString(s); else if (v.VariantType == typeof(float)) v.Get<float>().ToString(s); else s.Append("?"); s.Append(";"); v.Dispose(); } } } public static int RunAll() { let c = scope Cfg(); let s = scope String(); Dump(c, s); return s == "width=80;scale=1.5;on=?;name=?;" ? 0 : 1; } }
}

namespace P19
{
	class Program { static int Find(int[] a, int x) { int lo = 0, hi = a.Count - 1; while (lo <= hi) { int m = lo + ((hi - lo) >> 1); switch (a[m] <=> x) { case 0: return m; case -1: lo = m + 1; default: hi = m - 1; } } return ~lo; } public static int RunAll() { int[] a = scope .(1, 3, 5, 7); return Find(a, 5) - 2 + Find(a, 4) - ~2 + Find(a, 9) - ~4; } }
}

namespace P20
{
	class Program { class Parser { StringView s; int p; public this(StringView t) { s = t; } bool Eat(char8 c) { while (p < s.Length && s[p].IsWhiteSpace) p++; if (p < s.Length && s[p] == c) { p++; return true; } return false; } public Result<int, String> Expr() { var l = Try!(Term()); while (true) { if (Eat('+')) l += Try!(Term()); else if (Eat('-')) l -= Try!(Term()); else return l; } } Result<int, String> Term() { if (Eat('(')) { let v = Try!(Expr()); if (!Eat(')')) return .Err(new $"missing ) at {p}"); return v; } if (Eat('-')) return -Try!(Term()); int st = p; while (p < s.Length && s[p].IsDigit) p++; if (st == p) return .Err(new $"number expected at {p}"); return int.Parse(s.Substring(st, p - st)).Value; } } public static int RunAll() { int r = scope Parser("1+(2 - -3)").Expr().Value - 6; switch (scope Parser("(1").Expr()) { case .Ok: r += 10; case .Err(let e): r += e == "missing ) at 2" ? 0 : 1; delete e; } if (scope Parser("+").Expr() case .Err(let e)) { r += e.EndsWith("at 0") ? 0 : 1; delete e; } return r; } }
}

namespace P21
{
	namespace Engine { abstract class Comp { public Ent Owner { get; protected set; } public virtual void OnAdd(Ent e) { Owner = e; } public abstract void Upd(); } class Ent { List<Comp> mC = new .() ~ DeleteContainerAndItems!(_); public int hp = 10; public T Add<T>() where T : Comp, new, class { let c = new T(); mC.Add(c); c.OnAdd(this); return c; } public T Get<T>() where T : Comp { for (let c in mC) if (let t = c as T) return t; return null; } public void Upd() { for (let c in mC) c.Upd(); } } class Poison : Comp { public int dmg = 1; public override void Upd() { Owner.hp -= dmg; } } class Regen : Comp { int n; public override void Upd() { if (++n % 3 == 0) Owner.hp++; } } } class Program { public static int RunAll() { let e = scope Engine.Ent(); e.Add<Engine.Poison>().dmg = 2; e.Add<Engine.Regen>(); for (int i < 3) e.Upd(); return e.hp - 5 + (e.Get<Engine.Poison>().dmg == 2 && e.Get<Engine.Regen>() != null ? 0 : 1); } }
}

namespace P22
{
	class Program { public static int RunAll() { (int v, String s)[2] t = .((1, "a"), (2, "b")); return t[1].v - 2; } }
}

namespace P23
{
	class Program { public static int RunAll() { const (int v, int w)[2] t = .((1, 5), (2, 6)); return t[1].v - 2; } }
}

namespace P24
{
	class Program { public static int RunAll() { const (int v, int w) t = (1, 5); return t.v - 1; } }
}

namespace P25
{
	class Program { const (int v, String s)[2] t = .((1, "a"), (2, "b")); public static int RunAll() { return t[1].v - 2; } }
}

namespace P26
{
	class Program { public static int RunAll() { (int, int) t = (1, 5); return t.0 - 1; } }
}

namespace P27
{
	class Program { public static int RunAll() { const int A = 1, B = 2; static int c = 4; const String s = "ab"; const uint8[3] d = .(1, 2, 3); return A + B - 3 + c - 4 + s.Length - 2 + d[2] - 3; } }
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
		return 0;
	}
}
