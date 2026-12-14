// expect: 42
// N47: `base.ToString(s)` in an enum, `x < default`, `Nullable<T>` as `T?`, and `var x` for an `out` before a default.
using System;
struct Rc<T> where T : operator T + T, operator T - T, operator implicit int8 where int : operator T <=> T
{
	public T x, w;
	public this(T a, T b) { x = a; w = b; }
	public Self Inter(Self o)
	{
		T a = Math.Max(x, o.x);
		T b = Math.Min(x + w, o.x + o.w);
		if ((b - a) < default || default > (b - a)) return default;
		return Self(a, b - a);
	}
	public static Rc<T> operator implicit <T2>(Rc<T2> v) where T : operator implicit T2 where T2 : operator T2 + T2, operator T2 - T2, operator implicit int8 where int : operator T2 <=> T2
	{
		return .((T)v.x, (T)v.w);
	}
}
typealias Rc = Rc<float>;
enum KC { A = 65, B, Z = 90; public override void ToString(String s) { if (this == .Z) { s.Append("zed"); return; } int n = s.Length; base.ToString(s); s.Append(s.Length > n ? "!" : "?"); } }
class W { public Rc<int32> CR => .(3, 4); }
class Program
{
	static int Take(Nullable<Rc> r, Nullable<int> n) { return Take2(r, n); }
	static int Take2(Rc? r, int? n) { return (r.HasValue ? 1 : 0) + (n ?? 0); }
	static bool Over(W w, int t, out Rc<float> at, bool c = false) { at = .(t, 1); return w != null; }
	public static int32 Main()
	{
		var w = scope W();
		Rc<float> c = w.CR;
		int r = (int)c.w; // 4
		r += (int)Rc(1, 5).Inter(Rc(2, 9)).w; // 4
		r += (int)Rc(1, 5).Inter(Rc(20, 9)).w; // 0
		r += Take(Rc(1, 2), 5); // 6
		String s = scope .(); KC.B.ToString(s); KC k = .Z; k.ToString(s);
		if (s == "B!zed") r += 20;
		if (w != null)
		{
			if (Over(w, 8, var mp)) { r += (int)mp.x; }
		}
		return (int32)r; // 42
	}
}
