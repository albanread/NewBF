// expect: 0
// N40: delegates and enums of one name in two types or namespaces; a delegate of a generic type; scope => Type.Method.
using System.Collections;
using System;

namespace P1
{
	namespace P { delegate int Un1(int a);
	class Q { public static int F(Un1 u) { return u(3); } } }
	namespace R { delegate int Un1(int a, int b);
	class Q { public static int F(Un1 u) { return u(4, 5); } } }
	class Program {
		public static int RunAll() { int k = 1; R.Un1 z = scope (a, b) => a - b; P.Un1 y = scope (a) => a * 2; return P.Q.F(scope (n) => n + k) + R.Q.F(scope (n, m) => n * m) - 24 + z(5, 3) - y(1); } }
}

namespace P2
{
	class Button { public enum Kind { Left, Right } public delegate void Handler(Kind k); public Handler mOn ~ delete _; public Event<Handler> mEv ~ _.Dispose(); public void Press() { mOn(.Right); mEv(.Left); } }
	class Lst { public enum Kind { Pick, Drop } public delegate int Handler(int i, Kind k); public Handler mOn ~ delete _; public int Pick(int i) => mOn(i, .Drop); }
	class Program {
		public static int RunAll() { let s = scope String(); let b = scope Button(); b.mOn = new (k) => { s.AppendF("{} ", k); }; b.mEv.Add(new (k) => { s.AppendF("{} ", k); }); let l = scope Lst(); l.mOn = new (i, k) => { s.AppendF("{}{}", i, k); return i + (int)k; }; b.Press(); int n = l.Pick(4); Console.WriteLine(s); Button.Handler h = scope (k) => { s.Append(k == .Left ? "L" : "R"); }; h(.Left); return s == "Right Left 4DropL" && n == 5 ? 0 : 1; } }
}

namespace P3
{
	class Box<T> { public delegate void Seen(T t); public Seen mSeen ~ delete _; public T mT; public void Set(T t) { mT = t; mSeen?.Invoke(t); if (mSeen != null) mSeen(t); } }
	class Program {
		public static int RunAll() { let b = scope Box<int>(); int n = 0; int* p = &n; b.mSeen = new (t) => { *p += t; }; b.Set(4); return n - 8; } }
}

namespace P4
{
	namespace A { function int Op(int a);
	class M { public static int Dbl(int a) => a * 2; public static int Go(Op o) => o(5); } }
	namespace B { function int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; public static int Go(Op o) => o(5, 6); } }
	class Program {
		public static int RunAll() { A.Op f = => A.M.Dbl; B.Op g = => B.M.Add; let l = scope List<B.Op>(); l.Add(g); Dictionary<int, A.Op> d = scope .(); d[1] = f; return A.M.Go(f) + B.M.Go(g) - 21 + l[0](1, 2) - d[1](1) - 1; } }
}

namespace P5
{
	namespace A { enum E { X, Y }
	class P { public static int R() { let s = scope String(); delegate void(E) d = scope (a) => { ((E)(a)).ToString(s); s.AppendF("{}", a); s.Append(a.ToString(.. scope .())); }; d(.Y); Console.WriteLine(s); return s == "YYY" ? 0 : 1; } } }
	namespace B { enum E { Z, W }
	class P { public static int R() { let s = scope String(); delegate void(E) d = scope (a) => { ((E)(a)).ToString(s); s.AppendF("{}", a); s.Append(a.ToString(.. scope .())); }; d(.W); Console.WriteLine(s); return s == "WWW" ? 0 : 1; } } }
	class Program {
		public static int RunAll() { return A.P.R() + B.P.R(); } }
}

namespace P6
{
	namespace A { function int Op(int a);
	class M { public static int Dbl(int a) => a * 2; } }
	namespace B { function int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; } }
	class Program {
		public static int RunAll() { A.Op f = => A.M.Dbl; B.Op g = => B.M.Add; return f(2) + g(3, 4) - 11; } }
}

namespace P7
{
	class M { public static int Add(int a, int b) => a + b; }
	class Program { function int Op(int a, int b);
		public static int RunAll() { Op g = => M.Add; let l = scope List<Op>(); l.Add(g); return l[0](1, 2) - 3; } }
}

namespace P8
{
	class M { public static int Add(int a, int b) => a + b; }
	class Program { function int Op(int a, int b);
		public static int RunAll() { Op g = => M.Add; Op[] l = scope .(g, g); Op[2] k = .(g, g); Dictionary<int, Op> d = scope .(); d[1] = g; let t = (g, 3); for (let o in l) if (o(1, 1) != 2) return 5; return l[0](1, 2) - 3 + k[1](1, 1) - 2 + d[1](4, 4) - 8 + t.0(1, 1) - 2; } }
}

namespace P9
{
	namespace B { function int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; } }
	class Program {
		public static int RunAll() { B.Op g = => B.M.Add; return g(3, 4) - 7; } }
}

namespace P10
{
	namespace B { delegate int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; } }
	class Program {
		public static int RunAll() { B.Op g = scope => B.M.Add; return g(3, 4) - 7; } }
}

namespace P11
{
	namespace A { class M { public static int Dbl(int a) => a * 2; } }
	namespace B { class M { public static int Add(int a, int b) => a + b; } }
	class Program {
		public static int RunAll() { function int(int, int) g = => B.M.Add; return g(3, 4) - 7; } }
}

namespace P12
{
	delegate int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; }
	class Program {
		public static int RunAll() { Op g = scope => M.Add; return g(3, 4) - 7; } }
}

namespace P13
{
	namespace B { class M { public static int Add(int a, int b) => a + b; } }
	class Program { delegate int Op(int a, int b);
		public static int RunAll() { Op g = scope => B.M.Add; return g(3, 4) - 7; } }
}

namespace P14
{
	delegate int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; }
	class Program { static int F(Op g) => g(3, 4);
		public static int RunAll() { return F(scope => M.Add) - 7; } }
}

namespace P15
{
	delegate int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; }
	class Program { static int Add2(int a, int b) => a + b;
		public static int RunAll() { Op g = scope => Add2; return g(3, 4) - 7; } }
}

namespace P16
{
	delegate int Op(int a, int b);
	class M { public int Add(int a, int b) => a + b; }
	class Program { 
		public static int RunAll() { let m = scope M(); Op g = scope => m.Add; return g(3, 4) - 7; } }
}

namespace P17
{
	class M { public static int Add(int a, int b) => a + b; }
	class Program { 
		public static int RunAll() { delegate int(int,int) g = scope => M.Add; return g(3, 4) - 7; } }
}

namespace P18
{
	delegate int Op(int a, int b);
	class M { public static int Add(int a, int b) => a + b; }
	class Program { 
		public static int RunAll() { Op g = new => M.Add; defer delete g; Op h; h = scope => M.Add; return g(3, 4) - h(3, 4); } }
}

namespace P19
{
	class Out { static int sN; static void Hit(int a) { sN += a; } public class In { public delegate void D(int a); public int Go() { D d = scope => Hit; d(4); D e = new => Out.Hit; e(5); delete e; return sN; } } }
	class Program {
		public static int RunAll() { let i = scope Out.In(); return i.Go() - 9; } }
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
		return 0;
	}
}
