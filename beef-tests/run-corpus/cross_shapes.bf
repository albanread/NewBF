// expect: 0
// N37: enums with payloads in lists and dictionaries, operators on copies from
// a generic stack, defers in a loop left early, overflow of every width.
using System;
using System.Collections;
enum Shape { case Circle(float r); case Rect(float w, float h); case None; public float Area { get { switch (this) { case .Circle(let r): return r * r * 3; case .Rect(let w, let h): return w * h; case .None: return 0; } } } }
interface INamed { String Name { get; } int Rank(int k); }
class Nm : INamed { String mN = new String("nm") ~ delete _; public String Name => mN; public int Rank(int k) => k * 2; }
struct V2 { public float x, y; public this(float a, float b) { x = a; y = b; } public static V2 operator+(V2 a, V2 b) => .(a.x + b.x, a.y + b.y); public static V2 operator*(V2 a, float f) => .(a.x * f, a.y * f); public static bool operator==(V2 a, V2 b) => a.x == b.x && a.y == b.y; public float Len2 => x * x + y * y; }
class Stk<T> { List<T> l = new .() ~ delete _; public void Push(T v) { l.Add(v); } public T Pop() { T r = l[l.Count - 1]; l.RemoveAt(l.Count - 1); return r; } public int Count => l.Count; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Sum<T>(T t) where T : INamed { return t.Name.Length + t.Rank(3); }
	static int Ord(String log) { defer log.Append("1"); { defer log.Append("2"); for (int i < 2) { defer log.Append("i"); if (i == 1) break; } log.Append("a"); } log.Append("b"); return log.Length; }
	static int32 Main() {
		List<Shape> ls = scope .(); ls.Add(.Circle(2)); ls.Add(.Rect(2, 5)); ls.Add(.None); float t = 0; for (let s in ls) t += s.Area; T("area", t == 22);
		ls[0] = .Rect(1, 1); T("set", ls[0].Area == 1 && ls[1].Area == 10);
		let d = scope Dictionary<int, Shape>(); d[3] = .Circle(1); T("dshape", d[3].Area == 3);
		INamed n = scope Nm(); T("iface", Sum(n) == 8 && n.Name == "nm");
		let st = scope Stk<V2>(); st.Push(.(1, 2)); st.Push(V2(3, 4) + V2(1, 1) * 2); V2 p = st.Pop(); T("v2", p == .(5, 6) && p.Len2 == 61 && st.Count == 1);
		V2 q = p; q.x = 0; T("cp", p.x == 5);
		String lg = scope .(); int o = Ord(lg); T("ord", lg == "iia2b1" && o == 5);
		uint8 a = 250; a += 10; T("u8", a == 4);
		int8 b = 127; b++; T("i8", b == -128);
		uint32 u = 1; u <<= 31; T("u32", u == 0x80000000 && u >> 31 == 1);
		int32 m = int32.MinValue; T("min", m < 0 && (m >> 31) == -1);
		uint64 big = 0xFFFFFFFFFFFFFFFF; T("u64", big > 5 && big / 2 == 0x7FFFFFFFFFFFFFFF);
		int16 sh = (int16)40000; T("i16", sh == -25536);
		String f = scope .(); f.AppendF("{0:X} {1:D4} {2,5}|{3,-4}|", 255, 42, 7, "ab"); T(f, f == "FF 0042     7|ab  |"); f.Clear(); f.AppendF($"{a}-{b}-{t:0.0}"); T(f, f == "4--128-22.0");
		int cnt = 0; List<delegate void()> ds = scope .(); for (int i < 4) ds.Add(scope:: [&] () => { cnt += 2; }); for (let e in ds) e(); T("clos", cnt == 8);
		Shape sh2 = .Rect(3, 4); if (sh2 case .Rect(let w, let h)) T("case", w + h == 7);
		else T("case", false);
		Shape c2 = sh2; c2 = .None; T("enumcp", sh2.Area == 12 && c2.Area == 0);
		int? ni = null; ni = ni ?? 4; T("ni", ni == 4 && ni.Value + 1 == 5);
		(int, int) tp = (1, 2); var (x1, y1) = tp; tp.0 = 9; T("tup", x1 == 1 && y1 == 2 && tp.0 == 9);
		return sBad;
	}
}
