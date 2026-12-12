// expect: 0
// N39: generic methods that differ only in their `where` clauses; a type
// argument from what a list goes over (`where TList : IEnumerable<T>`), and
// from what a lambda takes and gives (`where F : delegate R(T)`).
using System;
using System.Collections;
interface ILeft { int V(); }
interface IRight { int W(); }
struct A : ILeft { public int V() => 1; }
struct B : IRight { public int W() => 2; }
class C : ILeft { public int V() => 5; }
struct Up : IEnumerator<int> { int mAt = 0; public Result<int> GetNext() mut { if (mAt == 3) return .Err; return .Ok(mAt++); } }
static class Seq {
	public static int G<T>(this T x) where T : concrete, ILeft => x.V();
	public static int G<T>(this T x) where T : concrete, IRight => x.W() * 10;
	public static T Total<TList, T>(this TList c) where TList : concrete, IEnumerable<T> where T : operator T + T { T s = default; for (var i in c) s += i; return s; }
	public static T Total<TEnum, T>(this TEnum c) where TEnum : concrete, IEnumerator<T> where T : operator T + T { T s = default; for (var i in c) s += i; return s + 100; }
	public static bool Any<TList, T, F>(this TList a, F p) where TList : concrete, IEnumerable<T> where F : delegate bool(T) { for (var i in a) if (p(i)) return true; return false; }
	public static R Apply<T, F, R>(T a, F p) where F : delegate R(T) => p(a);
}
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int F<T>(T x) where T : ILeft => x.V();
	static int F<T>(T x) where T : IRight => x.W() * 10;
	static int H<T>(T x) where T : struct => 1;
	static int H<T>(T x) where T : class => 2;
	static int K<T>(T x) where T : struct => H(x);
	static int K2<T>(T x) => H(x);
	static int32 Main() {
		let c = scope C();
		A a = .(); B b = .();
		T("interface", F(A()) == 1 && F(B()) == 20 && F(c) == 5 && Program.F(b) == 20);
		T("kind", H(A()) == 1 && H(c) == 2);
		T("inside", K(A()) == 1 && K2(b) == 1 && K2(c) == 2);
		T("extension", a.G() == 1 && b.G() == 20);
		let l = scope List<int>() { 1, 2 };
		T("list", l.Total() == 3 && l.GetEnumerator().Total() == 103 && Up().Total() == 103);
		T("lambda", l.Any((i) => i == 2) && !l.Any((i) => i > 2) && Seq.Any(l, (i) => i == 1));
		T("result", Seq.Apply(3, (i) => i * 2) == 6 && Seq.Apply(3, (i) => i == 3) && Seq.Apply("abc", (s) => s.Length) == 3);
		return sBad;
	}
}
