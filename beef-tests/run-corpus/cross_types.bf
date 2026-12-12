// expect: 0
// N37: enums with a base and with payloads, a heap over an interface,
// `T?` properties, overloads by type, `[&sum, =i]` captures, tuples.
using System;
using System.Collections;
enum Small : uint8 { A = 250, B, C } enum Neg : int32 { M = -2, N, Z } enum Shape { case Circle(float r); case Rect(float w, float h); case None; public float Area { get { switch (this) { case .Circle(let r): return r * r * 3; case .Rect(let w, let h): return w * h; case .None: return 0; } } } public static Shape Unit => .Rect(1, 1); public Shape Scale(float k) { switch (this) { case .Circle(let r): return .Circle(r * k); case .Rect(let w, let h): return .Rect(w * k, h * k); default: return this; } } }
struct Vec { public float x, y; public this(float x, float y) { this.x = x; this.y = y; } public static Vec operator+(Vec a, Vec b) => .(a.x + b.x, a.y + b.y); public static Vec operator*(Vec a, float k) => .(a.x * k, a.y * k); public static Vec operator*(float k, Vec a) => a * k; public void operator+=(Vec b) mut { x += b.x; y += b.y; } public float Len2 => x * x + y * y; public static readonly Vec One = .(1, 1); public static Vec Zero => default; public float this[int i] { get => i == 0 ? x : y; set mut { if (i == 0) x = value; else y = value; } } }
class Ent { public Vec pos; public Vec Pos { get { return pos; } set { pos = value; } } public Vec Vel { get; set; } public int? Hp { get; set; } public Ent parent; public String name = new .() ~ delete _; public int Depth => parent == null ? 0 : parent.Depth + 1; }
interface ICmp<T> { int Cmp(T o); } struct Wt : ICmp<Wt> { public int w; public this(int a) { w = a; } public int Cmp(Wt o) => w - o.w; }
class Heap<T> where T : ICmp<T> { List<T> mL = new .() ~ delete _; public int Count => mL.Count; public void Push(T v) { mL.Add(v); int i = mL.Count - 1; while (i > 0) { int p = (i - 1) / 2; if (mL[i].Cmp(mL[p]) >= 0) break; { let t0 = mL[i]; mL[i] = mL[p]; mL[p] = t0; }; i = p; } } public T Pop() { T r = mL[0]; let last = mL[mL.Count - 1]; mL.RemoveAt(mL.Count - 1); if (mL.Count > 0) { mL[0] = last; int i = 0; while (true) { int l = i * 2 + 1; if (l >= mL.Count) break; if (l + 1 < mL.Count && mL[l + 1].Cmp(mL[l]) < 0) l++; if (mL[i].Cmp(mL[l]) <= 0) break; { let t0 = mL[i]; mL[i] = mL[l]; mL[l] = t0; }; i = l; } } return r; } }
static class Glob { public static int sCount; public static int Next => ++sCount; static this() { sCount = 100; } public const String cName = "glob"; public static int[] sTab = new int[4] ~ delete _; public static List<int> sL = new .() ~ delete _; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static mixin Sq(var x) { x * x } static mixin Early(int x) { if (x < 0) return -1; x + 1 } static mixin Swap(var a, var b) { let t0 = a; a = b; b = t0; } static int UseE(int x) { let y = Early!(x); return y * 10; }
	static T Clamp<T>(T v, T lo, T hi) where bool : operator T < T { return v < lo ? lo : (hi < v ? hi : v); }
	static int Cnt<T>(params Span<T> s) => s.Length; static int Pick(int a) => 1; static int Pick(float a) => 2; static int Pick(double a) => 3; static int Pick(String a) => 4; static int Pick(Object a) => 5; static int Pick(uint8 a) => 6;
	static int32 Main() {
		T("small", (int)Small.C == 252 && (Small)251 == .B && sizeof(Small) == 1 && Small.C > .A);
		T("neg", (int)Neg.Z == 0 && Neg.M < .N && (Neg)(-1) == .N);
		T("area", Shape.Circle(2).Area == 12 && Shape.Unit.Area == 1 && Shape.Rect(2, 3).Scale(2).Area == 24 && Shape.None.Scale(3).Area == 0);
		Shape sh = .Circle(1); if (sh case .Circle(var r)) { r = 50; } T("nomut", sh.Area == 3);
		Vec v = .(1, 2); v += .(1, 1); v = 2 * v + Vec.One; T("vec", v.x == 5 && v.y == 7 && v.Len2 == 74);
		v[1] = 3; v[0] += 1; T("vidx", v.x == 6 && v.y == 3 && Vec.Zero.x == 0);
		let e = scope Ent(); e.Pos = .(1, 2); e.pos.x += 4; e.Vel += Vec(1, 1); T("ent", e.Pos.x == 5 && e.Vel.y == 1 && e.Hp == null && !e.Hp.HasValue);
		e.Hp = 5; e.Hp -= 2; T("hp", e.Hp == 3 && e.Hp.Value == 3 && e.Hp > 2);
		let ch = scope Ent(); ch.parent = e; T("dep", ch.Depth == 1 && ch.parent.pos.x == 5 && (ch.parent?.Hp ?? 0) == 3);
		Ent no = null; T("nl", no?.parent?.name == null && (no?.Hp ?? 9) == 9);
		let hp = scope Heap<Wt>(); int[6] ks = .(5, 3, 8, 1, 9, 2); for (let k in ks) hp.Push(.(k)); String o = scope .(); while (hp.Count > 0) o.AppendF("{},", hp.Pop().w); T("heap", o == "1,2,3,5,8,9,");
		T("glob", Glob.Next == 101 && Glob.Next == 102 && Glob.cName == "glob" && Glob.sTab.Count == 4);
		Glob.sTab[2] = 7; Glob.sTab[2]++; T("tab", Glob.sTab[2] == 8);
		Glob.sL.Add(4); T("sl", Glob.sL[0] == 4);
		int k1 = 3; T("mix", Sq!(k1 + 1) == 16 || Sq!(k1 + 1) == 7);
		T("early", UseE(-5) == -1 && UseE(2) == 30);
		T("clamp", Clamp(5, 1, 3) == 3 && Clamp(-1.5, -1.0, 1.0) == -1.0);
		T("pick", Pick(1) == 1 && Pick(1.0f) == 2 && Pick(1.0) == 3 && Pick("s") == 4 && Pick(e) == 5 && Pick((uint8)3) == 6);
		int16 i16 = 4; T("pick2", Pick(i16) == 1);
		Object ob = 5; T("is", ob is int && !(ob is String) && (int)ob == 5);
		ob = "str"; T("as", (ob as String) == "str" && (ob as Ent) == null);
		ob = v; if (let vv = ob as Vec?) T("unb", vv.x == 6);
		ob = Small.B; T("eb", ob is Small && (Small)ob == .B);
		String es = scope .(); ob.ToString(es); T("es", es == "B");
		delegate int(int) fs = null; int acc = 0; for (int i < 3) { fs = scope:: [&acc, =i] (x) => { acc += i; return x + i; }; fs(1); } T("caps", acc == 3 && fs(10) == 12);
		function int(int) fp = => Pick; T("mr", fp(2) == 1);
		(int a, String b) tp = (1, "x"); tp.a++; let (ta, tb) = tp; T("tup", ta == 2 && tb == "x" && tp == (2, "x"));
		int[,] md = scope int[2, 3]; md[1, 2] = 5; md[0, 1] = md[1, 2] + 1; T("md", md[0, 1] == 6 && md.Count == 6);
		int[3] fx = default; fx[1] = 2; let fy = fx; fx[1] = 9; T("fx", fy[1] == 2 && fy.Count == 3);
		int[2][3] jj = default; jj[1][2] = 4; T("jj", jj[1][2] == 4 && jj[0][2] == 0);
		uint64 hsh = 14695981039346656037; char8[2] ab = .('a', 'b'); for (let c in ab) { hsh ^= (uint64)c; hsh = hsh &* 1099511628211; } T("fnv", hsh == 0x089c4407b545986a);
		int32 ov = int32.MaxValue; ov = ov &+ 1; T("&+", ov == int32.MinValue);
		T("neg%", -7 % 3 == -1 && (-7 & 3) == 1 && -7 >> 1 == -4);
		char32 uc = 'é'; T("uc", (int)uc == 233);
		String us = "é"; T("ul", us.Length == 2);
		T("esc", "\u{e9}" == "é" && "\x41" == "A" && @"a\b".Length == 3);
		T("raw", """
						ab
						""" == "ab");
		return sBad;
	}
}
