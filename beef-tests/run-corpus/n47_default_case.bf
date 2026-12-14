// expect: 5
// N47: `Kind k = .Normal` of two enums of one name, left out in another type.
using System;
class B { public enum Kind { Hide, Normal } }
class A { public enum Kind { case Hide; case Normal; public bool Vis => this == .Normal; } public int n; public virtual void Re(int x, Kind k = .Normal) { n += x + (k == .Normal ? 1 : 0); } }
class Program { public static int32 Main() { var a = scope A(); a.Re(4); return (int32)a.n; } }
