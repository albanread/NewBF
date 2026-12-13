// expect: 0
// N40: type arguments left to the call (`F<int, ?>`, `F<int...>`), `a.b == .() { x = 1 }`, and mixins with a `params` list or an array made in the call.
using System; using System.Collections;

namespace P1
{
	class Program {
		static TOut Conv<TOut, TIn>(TIn val) where TOut : operator explicit TIn => (TOut)val;
		static C Three<A, B, C>(A a, B b) where C : operator explicit B => (C)b;
		static A First<A, B>(B b) where A : new, class { String s = typeof(B).GetName(.. scope .()); Console.WriteLine(s); return new A(); }
		public static int RunAll() {
			int bad = 0;
			if (Conv<int...>(12.34f) != 12) { bad |= 1; }
			if (Conv<int,?>(12.34f) != 12) { bad |= 2; }
			let a = Conv<int8, ?>((int)300); if (a != 44 || typeof(decltype(a)) != typeof(int8)) bad |= 4;
			float f = Three<?, ?, float>("a", 3); if (f != 3) bad |= 8;
			let l = First<String...>((int16)3); delete l;
			int x = 3, y = 4; bool b = x < y; int q = b ? x : y; if (q != 3) bad |= 16;
			return bad;
		}
	}
}

namespace P2
{
	struct R { public int x, y; public this() { this = default; } public this(int a, int b) { x = a; y = b; } }
	class H { public R mA = .(1, 2); public List<R> mL = new .() ~ delete _; }
	class Program {
		static H G(H h) => h;
		public static int RunAll() {
			int bad = 0;
			let h = scope H(); h.mL.Add(.(3, 4));
			if (h.mA != .(1, 2)) bad |= 1;
			if (G(h).mA != .(1, 2)) bad |= 2;
			if (h.mL[0] != .(3, 4)) bad |= 4;
			if (h.mA != .() { x = 1, y = 2 }) bad |= 8;
			if (G(h).mL[0] != .() { x = 3, y = 4 }) bad |= 16;
			var v = G(h); if (v.mA != .() { x = 1, y = 2 }) bad |= 32;
			if (!(.(3, 4) == h.mL[0])) bad |= 64;
			return bad;
		}
	}
}

namespace P3
{
	class Program {
		static mixin ExtendSpan<T>(Span<T> args, params Span<T> newArgs) { T[] agg = scope:mixin T[args.Length + newArgs.Length]; args.CopyTo(agg); newArgs.CopyTo(.(agg.Ptr + args.Length, newArgs.Length)); agg }
		static mixin Sum(params int[] a) { int t = 0; for (let x in a) t += x; t }
		static int Acc(params Span<int> a) { int t = 0; for (int v in a) t += v; return t; }
		public static int RunAll() {
			int[] arr = scope .(1000, 200);
			if (Acc(params ExtendSpan!(arr, 30, 4)) != 1234) return 1;
			if (Sum!(1, 2, 3) != 6) return 2;
			if (Sum!() != 0) return 3;
			if (Sum!(params arr) != 1200) return 4;
			return 0;
		}
	}
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		return 0;
	}
}
