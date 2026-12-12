// expect: 0
// N37: evaluation order, `out`/`ref`, structs in fields, arrays and lists,
// labels, wrapping, shifts, strings, collections.
using System;
using System.Collections;
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int sOrd = 0; static int O(int n) { sOrd = sOrd * 10 + n; return n; }
	static void Three(int a, int b = 5, int c = 6) { sOrd = a * 100 + b * 10 + c; }
	static void Outs(out int a, ref int b) { a = b; b++; }
	static int Sum(params int[] a) { int s = 0; for (let x in a) s += x; return s; }
	static bool TryP(String s, out int v) { if (int.Parse(s) case .Ok(out v)) return true; v = -1; return false; }
	struct Pt { public int x; public int y; public this(int a, int b) { x = a; y = b; } public Pt Moved(int d) { var p = this; p.x += d; return p; } public void Set(int v) mut { x = v; this.y = v; } }
	class Bx { public Pt p = .(1, 2); public Pt[3] ps; public Pt GetP() => p; public ref Pt RefP() => ref p; public List<Pt> l = new .() ~ delete _; }
	static int32 Main() {
		let r = O(1) + O(2) * O(3); T("ord", sOrd == 123 && r == 7); sOrd = 0; Three(O(1), O(2)); T("3", sOrd == 126); Three(1, c: 2); T("named", sOrd == 152);
		int a; int b = 4; Outs(out a, ref b); T("outs", a == 4 && b == 5);
		Outs(out let z, ref b); T("outs2", z == 5 && b == 6);
		T("sum", Sum() == 0 && Sum(1, 2, 3) == 6);
		T("tryp", TryP("42", out let v1) && v1 == 42 && !TryP("x", out let v2) && v2 == -1);
		let bx = scope Bx(); bx.p.x = 9; bx.p.Set(3); T("bxset", bx.p.x == 3 && bx.p.y == 3);
		bx.RefP().x = 8; T("refp", bx.p.x == 8);
		let m = bx.p.Moved(5); T("moved", m.x == 13 && bx.p.x == 8);
		bx.ps[1].Set(4); bx.ps[2] = bx.ps[1]; bx.ps[2].x++; T("ps", bx.ps[1].x == 4 && bx.ps[2].x == 5);
		bx.l.Add(bx.p); bx.l[0].Set(1); T("lset", bx.l[0].y == 1 && bx.p.x == 8);
		Pt* pp = &bx.p; pp.x = 77; (*pp).y = 78; T("ptr", bx.p.x == 77 && bx.p.y == 78);
		Pt[] pa = scope Pt[3]; pa[0].x = 1; var cp = pa[0]; cp.x = 2; T("pa", pa[0].x == 1);
		for (var q in ref bx.ps) q.x = 100; T("frf", bx.ps[0].x == 100);
		for (var q in bx.ps) q.x = 0; T("fcp", bx.ps[0].x == 100);
		ref Pt rr = ref pa[1]; rr.x = 6; T("rl", pa[1].x == 6);
		int i = 10; while (true) { i--; if (i % 2 == 0) continue; if (i < 4) break; } T("wh", i == 3);
		int c = 0; outer: for (int x < 5) { for (int y < 5) { if (y == 3) continue outer; if (x == 3) break outer; c++; } } T("lbl", c == 9);
		repeat { c--; } while (c > 5); T("rep", c == 5);
		int sw = 0; for (int x < 4) { switch (x) { case 0: continue; case 1: break; default: sw += 10; } sw++; } T("swc", sw == 23);
		uint8 u8 = 250; u8 += 10; T("wrap", u8 == 4);
		int8 s8 = 127; s8++; T("wrap2", s8 == -128);
		uint16 u16 = 1; u16 = (uint16)(u16 - 2); T("u16", u16 == 65535);
		int32 i32 = -1; uint32 u32 = (uint32)i32; T("u32", u32 == 0xFFFFFFFF);
		int64 w = u32; T("zext", w == 4294967295);
		w = i32; T("sext", w == -1);
		T("sh", ((uint32)0x80000000 >> 31) == 1 && ((int32)0x80000000 >> 31) == -1);
		uint64 big = uint64.MaxValue; T("udiv", big / 2 == 0x7FFFFFFFFFFFFFFF && big % 10 == 5 && big > 1);
		double bd = big; T("u2d", bd > 1e19);
		T("d2i", (int)-2.9 == -2 && (uint8)200.7 == 200);
		uint32 ua = 3, ub = 5; T("ucmp", ua < ub && (int32)(ua - ub) == -2);
		T("mix", (int64)ua - ub == -2);
		float ff = 16777217; T("f32", ff == 16777216f);
		T("fdiv", 7 / 2 * 2.0 == 6 && 7 / 2.0 == 3.5);
		T("bits", (0xF0 & 0x3C | 1) == 0x31 && (5 ^ 3) == 6 && (~5) == -6 && (1 << 3 + 1) == 16);
		bool f1 = true, f2 = false; T("bool", (f1 ^ f2) && (f1 & !f2) && !(f1 && f2));
		f2 |= f1; T("b|=", f2);
		f1 &= false; T("b&=", !f1);
		String s = scope .("hello world"); T("str", s.IndexOf("wor") == 6 && s.Contains("lo w") && s.StartsWith("he") && s.EndsWith("ld") && s.IndexOf('z') == -1);
		s.Replace("l", "LL"); T("rep", s == "heLLLLo worLLd");
		s.ToLower(); T("low", s == "hellllo worlld");
		T("sv", StringView(s, 3, 3) == "lll");
		StringView tr = "  ab "; tr.Trim(); T("trim", tr == "ab" && tr.Length == 2);
		T("cmp", "abc" < "abd");
		T("pad", s[0] == 'h' && s[s.Length - 1] == 'd');
		T("hash", "ab".GetHashCode() == scope String("ab").GetHashCode());
		let hs = scope HashSet<int>(); hs.Add(1); hs.Add(1); hs.Add(2); T("hs", hs.Count == 2 && hs.Contains(2));
		hs.Remove(1); T("hsr", !hs.Contains(1));
		let li = scope List<int>() { 3, 1, 2 }; li.Sort(); li.Reverse(); T("sort", li[0] == 3 && li[2] == 1);
		li.Reverse(); T("rev", li[0] == 1);
		li.Add(7); li.Add(8); T("ar", li.Count == 5 && li[4] == 8 && li.Back == 8 && li.Front == 1);
		return sBad;
	}
}
