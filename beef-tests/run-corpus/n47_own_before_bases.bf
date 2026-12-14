// expect: 10146
// N47: a class's own method that fits goes before a base's that fits better.
using System;
class W0 { public int n; public virtual void K(String e) { n += 100; } public virtual void K(int k) { n += k; } public void F(int k) { n += 1; } public int G(int a) => a; }
class W2 : W0 { public override void K(String e) { base.K(e); n += 10000; } public void F(double d) { n += 2; } public int G(int a, int b) => a * b; public int H() { K(5); F(1); return G(4) + G(5, 6); }  }
class Program { public static int32 Main() { W2 w = scope W2(); w.K(3); w.F(1); w.K("x"); return (int32)(w.n + w.H() + w.G(7)); } }
