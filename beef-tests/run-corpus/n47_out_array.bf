// expect: 106
// N47: an 'out T[] m' is an array in the body, and so is a local copy of one.
using System;
struct CD { public char8 c; public uint8 d; }
class C { public CD[] a; public ~this() { delete a; } 
 public void R(out int32[] m, int n) { int32[4] q = .(1, 2, 3, 4); int32* p = &q; m = new int32[n]; for (int32 i = 0; i < m.Count; i++) m[i] = p[i]; }
 public void S(CD[] src) { var s = src; a = new CD[s.Count]; for (int32 i = 0; i < a.Count; i++) { s[i].d = 5; a[i] = s[i]; } } 
 public void T(CD[] dest, bool f) { var d = dest; var s = a; for (int i < d.Count) { if (d[i].d == 5) { } else { uint8 pf = d[i].d; if (!f) d[i] = s[i]; d[i].d |= pf; } } } }
class Program { public static int32 Main() { let c = scope C(); c.R(var m, 4); defer delete m; CD[] x = scope CD[2]; x[1].c = 'a'; c.S(x); CD[] y = scope CD[2]; c.T(y, false); return (int32)(m[3] + (int)c.a[1].d + (int)(uint8)y[1].c); } } // 4+5+97=106
