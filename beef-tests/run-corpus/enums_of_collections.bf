// expect: 0
// payloads that are collections, of the enum itself too
using System.Collections;
using System;

namespace P1
{
	class Program { public static int RunAll() { char8[8] b = default; b[0] = 'a'; let s = scope String(&b, 5); return s.Length - 5; } }
}

namespace P2
{
	class Program { public static int RunAll() { char8[8] b = default; b[0] = 'a'; let s = scope String(&b); let v = StringView(&b, 1); return s.Length - 1 + v.Length - 1; } }
}

namespace P3
{
	class Program { public static int RunAll() { char8[8] b = .('a', ); let sp = Span<char8>(&b[2], 3); var q = Span<char8>(&b, 8); return sp.Length - 3 + q.Length - 8; } }
}

namespace P4
{
	class Program { enum Json { case Null; case Arr(List<Json> l); } public static int RunAll() { Json j = .Arr(scope .() { .Null }); if (j case .Arr(let l)) return l.Count - 1; return 1; } }
}

namespace P5
{
	class Program { enum Json { case Null; case Arr(List<Json> l); } public static int RunAll() { let k = scope List<Json>(); k.Add(.Null); Json j = .Arr(k); if (j case .Arr(let l)) { for (let x in l) if (x case .Null) return 0; } return 1; } }
}

namespace P6
{
	class Program { struct S { public List<S> mL; public int n; } public static int RunAll() { S s = default; s.mL = scope .(); s.mL.Add(.() { n = 3 }); for (let x in s.mL) return x.n - 3; return 1; } }
}

namespace P7
{
	enum Json { case Null; case Arr(List<Json> l); } class Program { public static int RunAll() { let k = scope List<Json>(); k.Add(.Null); Json j = .Arr(k); if (j case .Arr(let l)) { for (let x in l) if (x case .Null) return 0; } return 1; } }
}

namespace P8
{
	enum Json { case Null; case Obj(Dictionary<String, Json> d); } class Program { public static int RunAll() { let k = scope Dictionary<String, Json>(); k["a"] = .Null; Json j = .Obj(k); if (j case .Obj(let l)) { for (let x in l) if (x.value case .Null) return 0; } return 1; } }
}

namespace P9
{
	class Program { static int F(List<int> l) => l.Count; public static int RunAll() { return F(scope .() { 1, 2 }) - 2; } }
}

namespace P10
{
	class Program { class R { public int a; } static int F(R l) => l.a; public static int RunAll() { return F(scope .() { a = 2 }) - 2; } }
}

namespace P11
{
	class Program { class R { public int a; } enum E { case A(R r); case B; } public static int RunAll() { E e = .A(scope .() { a = 2 }); if (e case .A(let r)) return r.a - 2; return 1; } }
}

namespace P12
{
	class Program { class R { public int a; } enum E { case A(List<int> r); case B; } public static int RunAll() { E e = .A(scope .() { 2 }); if (e case .A(let r)) return r[0] - 2; return 1; } }
}

namespace P13
{
	class Program { enum E { case A(List<E> r); case B; } public static int RunAll() { let l = scope List<E>(){ .B, .B }; l.Add(.A(scope .())); return l.Count - 3; } }
}

namespace P14
{
	class Program { enum E { case A(List<E> r); case B; } static int F(List<E> l) => l.Count; public static int RunAll() { return F(scope .(){ .B, .B }) - 2; } }
}

namespace P15
{
	class Program { enum E { case A(List<int> r); case B; } public static int RunAll() { E e = .A(scope .()); if (e case .A(let r)) return r.Count; return 1; } }
}

namespace P16
{
	class Program { enum E { case A(List<int> r); case B; } public static int RunAll() { E e = .A(scope .() { 2 }); return 0; } }
}

namespace P17
{
	class Program { enum E { case A(List<int> r); case B; } public static int RunAll() { E e = .A(scope List<int>() { 2 }); return 0; } }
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
		return 0;
	}
}
