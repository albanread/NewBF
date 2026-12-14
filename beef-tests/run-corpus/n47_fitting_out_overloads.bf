// expect: 19
// N47: overloads of one name that differ in a struct that converts, after an `out var`.
using System;
namespace G
{
struct V2 { public float x, y; public this(float a, float b) { x = a; y = b; } }
struct V3 { public float x, y, z; public this(float a, float b, float c) { x = a; y = b; z = c; } public static V3 operator implicit(V2 v) => .(v.x, v.y, 0); }
struct Qu { public float w; public this(float a) { w = a; } }
struct Mx { public float m; public this(float a) { m = a; } }
struct V4
{
	public float x, y, z, w;
	public this(float a, float b, float c, float d) { x = a; y = b; z = c; w = d; }
	public static V4 T(V2 p, Mx m) { V4 r; T(p, m, out r); return r; }
	public static V4 T(V3 p, Mx m) { V4 r; T(p, m, out r); return r; }
	public static V4 T(V4 v, Mx m) { T(v, m, var r); return r; }
	public static void T(V2 p, Mx m, out V4 r) { r = V4(p.x * m.m, p.y, 0, 0); }
	public static void T(V3 p, Mx m, out V4 r) { r = V4(p.x * m.m, p.y, p.z, 1); }
	public static void T(V4 p, Mx m, out V4 r) { r = V4(p.x * m.m, p.y, p.z, 2); }
	public static void T(V4[] s, Mx m, V4[] d) { for (int i < s.Count) T(s[i], m, out d[i]); }
	public static void T(V4[] s, int si, Mx m, V4[] d, int di, int n) { for (int i < n) T(s[i + si], m, out d[i + di]); }
	public static V4 T(V2 p, Qu q) { V4 r; T(p, q, out r); return r; }
	public static V4 T(V3 p, Qu q) { V4 r; T(p, q, out r); return r; }
	public static V4 T(V4 p, Qu q) { V4 r; T(p, q, out r); return r; }
	public static void T(
		V2 p,
		Qu q,
		out V4 r
	) { r = V4(p.x + q.w, p.y, 0, 3); }
	public static void T(V3 p, Qu q, out V4 r) { r = V4(p.x + q.w, p.y, p.z, 4); }
	public static void T(V4 p, Qu q, out V4 r) { r = V4(p.x + q.w, p.y, p.z, 5); }
	public static void T(V4[] s, Qu q, V4[] d) { for (int i < s.Count) T(s[i], q, out d[i]); }
}
class Program
{
	public static int32 Main()
	{
		float r = V4.T(V2(1, 2), Mx(3)).x; // 3
		r += V4.T(V3(1, 2, 3), Mx(3)).w;   // 1
		r += V4.T(V4(1, 2, 3, 4), Mx(3)).w; // 2
		r += V4.T(V2(1, 2), Qu(3)).x;      // 4
		r += V4.T(V3(1, 2, 3), Qu(3)).w;   // 4
		r += V4.T(V4(1, 2, 3, 4), Qu(3)).w; // 5
		return (int32)r; // 19
	}
}
}
