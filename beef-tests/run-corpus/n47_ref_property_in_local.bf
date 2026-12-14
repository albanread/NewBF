// expect: 54
// N47: a `ref` property read in a local function.
using System;
struct ES { public int a, b; public this(int x, int y) { a = x; b = y; } public void Fwd(out int x, out int y) { x = Math.Min(a, b); y = Math.Max(a, b); } }
class Cur { public ES? mSel; }
class EC { public Cur mCur = new .() ~ delete _; public ref ES? Sel => ref mCur.mSel; }
class DEC : EC
{
	public int D1() { Sel.Value.Fwd(var s, var e); return s * 10 + e; }
	public int D2() { int DS() { Sel.Value.Fwd(var s, var e); return s * 10 + e; } return DS(); }
}
class Program { public static int32 Main() { let d = scope DEC(); d.Sel = ES(7, 2); int r = d.D1(); r += d.D2(); return (int32)r; } }
