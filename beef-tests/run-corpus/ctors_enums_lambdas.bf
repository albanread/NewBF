// expect: 0
// N40: which constructors of the bases run, and once; a property named as its enum; Enum.Parse; enums as a lambda's parameters.
using System.Collections;
using System;

namespace P1
{
	class A { public static int sCount; public this() { sCount++; } }
	class B : A { public this() { Console.Write("B"); } }
	class C : B { public int mOwn = 3; }
	class Program {
		public static int RunAll() { A x = new C(); Console.WriteLine("{}", A.sCount);  delete x;  return 0; } }
}

namespace P2
{
	class A { public static int sCount; public this() { sCount++; } }
	class B : A { public this() { Console.Write("B"); } }
	class C : B { }
	class Program {
		public static int RunAll() { A x = new C(); Console.WriteLine("{}", A.sCount);  delete x;  return 0; } }
}

namespace P3
{
	class A { public static int sCount; public this() { sCount++; } public this(int n) : this() { } }
	class B : A { public this() : base(5) { } }
	class C : B { }
	class Program {
		public static int RunAll() { A x = new C(); Console.WriteLine("{}", A.sCount);  delete x;  return 0; } }
}

namespace P4
{
	class A { public static int sCount; public this() { sCount++; } public this(int n) : this() { } }
	class B : A { public this() : base(5) { } }
	class C : B { public this() { } }
	class Program {
		public static int RunAll() { A x = new C(); Console.WriteLine("{}", A.sCount);  delete x;  return 0; } }
}

namespace P5
{
	class A { public static int sCount; public this() { sCount++; } public this(int n) : this() { } }
	class B : A { public this() : base(5) { } }
	class C : B { public this() { } }
	class Program {
		public static int RunAll() { A x = new B(); Console.WriteLine("{}", A.sCount);  delete x;  return 0; } }
}

namespace P6
{
	class T { public static String sS = new .() ~ delete _; }
	class A { public int mA = 1; public this() { T.sS.Append("A"); mA = 2; } public this(StringView s) { T.sS.Append(s); } }
	class B : A { public this() { T.sS.Append("B"); } public this(int n) : base("x") { T.sS.Append("n"); } public this(float f) { T.sS.Append("f"); } }
	class C : B { }
	class D : C { public this(int n) { T.sS.Append("D"); } public this(StringView s) : base() { T.sS.Append("E"); } }
	class E : C { public int mZ = 1; }
	struct S { public int a; public this() { a = 5; } }
	struct R : S { public int b; public this() { b = a + 1; } public this(int n) : this() { b += n; } }
	struct Q : R { public int c; public this() : base(10) { c = b; } }
	class Program {
		public static int RunAll() { delete new C(); T.sS.Append(" "); delete new D(1); T.sS.Append(" "); delete new D("s"); T.sS.Append(" "); delete new B(2.5f); T.sS.Append(" "); delete new B(2); T.sS.Append(" "); let e = scope E(); Q q = .(); R r = .(); if (q.c != 16 || r.b != 6 || e.mZ != 1 || e.mA != 2) return 1; Console.WriteLine(T.sS); return T.sS == "AB ABD ABE Af xn AB" ? 0 : 2; } }
}

namespace P7
{
	enum State { A, B; public State Next() => .B; public static State From(int i) => .B; public bool Live => this == .B; }
	class M { State mS; public State State { get => mS; set { mS = value; } } public void Go() { State = State.Next(); } public bool Is => State == .B && State == State.B; public bool Un7() => State.Underlying == 1 && State.Live; public State Two() => State.From(1); }
	class Program {
		public static int RunAll() { let m = scope M(); if (m.State != State.A) return 1; m.Go(); if (!m.Un7() || !State.B.Live) return 3; return m.Is && m.Two() == .B ? 0 : 2; } }
}

namespace P8
{
	class Name { public int mN = 3; public int Get() => mN; public static Name Make() => new Name(); }
	class M { public Name Name = new .() ~ delete _; public int G() => Name.Get() + Name.mN; public Name K() => Name.Make(); }
	class Program {
		public static int RunAll() { let m = scope M(); let k = m.K(); defer delete k; return m.G() + k.mN - 9; } }
}

namespace P9
{
	struct Pos { public int x; public int Twice() => x * 2; public static int Zero() => 0; }
	class M { public Pos Pos; public int G() => Pos.Twice() + Pos.x + Pos.Zero(); public void S() { Pos.x = 4; } }
	class Program {
		public static int RunAll() { let m = scope M(); m.S(); return m.G() - 12; } }
}

namespace P10
{
	enum St { Idle, Run = 5, Stop }
	class Program {
		public static int RunAll() { if (Enum.Parse<St>("Stop") case .Ok(let s)) { if (s != .Stop) return 1; } else return 2; if (Enum.Parse<St>("run") case .Ok) return 3; St t = Enum.Parse<St>("run", true).Value; if (t != .Run || Enum.Parse<St>("5").Value != .Run || !(Enum.Parse<St>("") case .Err)) return 4; return 0; } }
}

namespace P11
{
	enum E { A, B }
	class Program { static String sS = new .() ~ delete _; delegate void OnE(E a, char8 c); static void Run(OnE f) { f(.B, 'x'); } static void Run2(delegate void(E) f) { f(.B); }
		public static int RunAll() { let s = sS; Run(scope (a, c) => { s.AppendF("{}{} ", a, c); }); Run2(scope (a) => { s.AppendF("{} ", a); }); OnE q = scope (a, c) => { s.AppendF("{}{} ", a, c); }; q(.A, 'y'); function void(E, char8) g = (a, c) => { sS.AppendF("{}{} ", a, c); }; g(.B, 'z'); Event<OnE> ev = default; ev.Add(new (a, c) => { s.AppendF("{}{} ", a, c); }); ev(.A, 'w'); ev.Dispose(); let l = scope List<E>() { .B, .A }; l.Sort(scope (a, b) => { s.AppendF("{} ", a); return a <=> b; }); if (l.FindIndex(scope (a) => { s.Append(a.ToString(.. scope .())); return a == .A; }) != 0) return 1; Console.WriteLine(s); return s.StartsWith("Bx B Ay Bz Aw ") && s.EndsWith("A") && !s.Contains("0") && !s.Contains("1") ? 0 : 2; } }
}

namespace P12
{
	enum E { A, B }
	class Program {
		public static int RunAll() { let l = scope List<E>() { .B, .A }; let s = scope String(); l.FindIndex(scope (a) => { s.Append(a.ToString(.. scope .())); return a == .A; }); Console.WriteLine(s); return s == "BA" ? 0 : 1; } }
}

namespace P13
{
	enum E { A, B }
	class Program { delegate void OnE(E a, char8 c);
		public static int RunAll() { let s = scope String(); Event<OnE> ev = default; ev.Add(new (a, c) => { s.AppendF("{}{} ", a, c); }); ev(.A, 'w'); ev.Dispose(); Console.WriteLine(s); return s == "Aw " ? 0 : 1; } }
}

namespace P14
{
	enum E { A, B }
	class Program { delegate void OnE(E a, char8 c);
		public static int RunAll() { let s = scope String(); let l = scope List<OnE>(); l.Add(scope (a, c) => { s.AppendF("{}{} ", a, c); }); l[0](.B, 'w'); Console.WriteLine(s); return s == "Bw " ? 0 : 1; } }
}

namespace P15
{
	enum E { A, B }
	class Program { static String sS = new .() ~ delete _; delegate void OnE(E a, char8 c); static void Run(OnE f) { f(.B, 'x'); } static void Run2(delegate void(E) f) { f(.B); }
		public static int RunAll() { let s = sS; Run(scope (a, c) => { s.AppendF("{}{} ", a, c); }); Run2(scope (a) => { s.AppendF("{} ", a); }); OnE q = scope (a, c) => { s.AppendF("{}{} ", a, c); }; q(.A, 'y'); function void(E, char8) g = (a, c) => { sS.AppendF("{}{} ", a, c); }; g(.B, 'z'); Event<OnE> ev = default; ev.Add(new (a, c) => { s.AppendF("{}{} ", a, c); }); ev(.A, 'w'); ev.Dispose(); let l = scope List<E>() { .B, .A }; l.Sort(scope (a, b) => { s.AppendF("{} ", a); return a <=> b; }); if (l.FindIndex(scope (a) => { s.Append(a.ToString(.. scope .())); return a == .A; }) != 0) return 1; Console.WriteLine(s); return s.StartsWith("Bx B Ay Bz Aw ") && s.EndsWith("A") && !s.Contains("0") && !s.Contains("1") ? 0 : 2; } }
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
		return 0;
	}
}
