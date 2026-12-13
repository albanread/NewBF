// expect: 0
// N41: `Span<A>` and `Span<B>`, `A?` and `B?` of two enums of one size are
// types of their own.
using System;
using System.Collections;

enum A { One, Two }
enum B { Uno, Dos }
class Box<T> { public T? mV; public void Show(String s) { s.AppendF("{}:{} ", mV, typeof(T)); } }

class Program {
	static A[] sA = new .(.Two, .One) ~ delete _;
	static B[] sB = new .(.Uno, .Dos) ~ delete _;
	static String sOut = new .() ~ delete _;

	static A? FindA(int i) { if (i < 0) { return null; } return sA[i]; }
	static B? FindB(int i) => i < 0 ? null : (B?)sB[i];
	static void All<T>(Span<T> s) { for (let x in s) { sOut.AppendF("{} ", x); } sOut.AppendF("{};", typeof(T)); }
	static void One<T>(T? n) where T : struct { sOut.AppendF("{} {};", n, typeof(T)); }
	static void Show(Span<B> s) { for (let x in s) { sOut.AppendF("b{} ", x); } }
	static void Show(Span<A> s) { for (let x in s) { sOut.AppendF("a{} ", x); } }

	static int32 Check(String want, int32 bit) {
		bool same = sOut == want;
		if (!same) { Console.WriteLine("{}: {}", bit, sOut); }
		sOut.Clear();
		return same ? 0 : bit;
	}

	public static int32 Main() {
		int32 bad = 0;
		Span<A> a = sA;
		Span<B> b = sB;
		All(a); All(b);
		bad |= Check("Two One A;Uno Dos B;", 1);
		One(FindA(0)); One(FindB(1)); One(FindB(-1));
		bad |= Check("Two A;Dos B;null B;", 2);
		Show(sA); Show(sB); Show(sA[0..<1]); Show(sB[1...]);
		bad |= Check("aTwo aOne bUno bDos aTwo bDos ", 4);
		Object o = FindA(1);
		Object p = FindB(1);
		sOut.AppendF("{} {} {} {} {}", o, p, a[1], b[1], typeof(B?));
		bad |= Check("One Dos One Dos B?", 8);
		if (typeof(A?) == typeof(B?) || typeof(Span<A>) == typeof(Span<B>)) { bad |= 16; }
		Dictionary<A, B?> d = scope .();
		d[.One] = .Dos;
		d[.Two] = null;
		for (let (k, v) in d) { sOut.AppendF("{}={} ", k, v); }
		List<A?> l = scope .() { .One, null };
		for (let x in l) { sOut.AppendF("{} ", x); }
		bad |= Check("One=Dos Two=null One null ", 32);
		Box<A> ba = scope .(); ba.mV = .Two; ba.Show(sOut);
		Box<B> bb = scope .(); bb.mV = .Dos; bb.Show(sOut);
		bad |= Check("Two:A Dos:B ", 64);
		char8? c = 'a';
		uint8? u = 97;
		String s = scope .();
		c.ToString(s); s.Append(' '); u.ToString(s);
		u.ValueRef += 2;
		u.ValueRef++;
		sOut.AppendF("{} {} {} {}", s, c, u, u.ValueOrDefault);
		bad |= Check("a 97 a 100 100", 128);
		return bad;
	}
}
