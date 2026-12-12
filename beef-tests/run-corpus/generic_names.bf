// expect: 0
// N37: a `T` that stands for an enum, a `char8` or a `uint8` is shown and
// boxed as what the code that uses the generic says, through calls of
// generics in generics, fields, lists and lambdas.
using System;
using System.Collections;
enum E { A, B }
enum F : uint8 { X, Y }
class Pair<K, V> { public K mK; public V mV; public this(K k, V v) { mK = k; mV = v; } public void Say(String s) { s.AppendF($"{mK}={mV};"); } public Object Box() { return new box mK; } public V Val => mV; }
class Deep<T> { Pair<T, int> mP ~ delete _; public this(T t) { mP = new .(t, 1); } public void Say(String s) { s.AppendF($"<{mP.mK}>"); mP.Say(s); } }
class Program {
	static bool Is<T>(T v) { Object o = v; return o is E; }
	static bool IsT<T>(Object o) { return o is T; }
	static void Show<T>(T v, String s) { s.AppendF($"{v} "); s.AppendF("{} ", v); }
	static void Outer<T>(T v, String s) { Show(v, s); Show<T>(v, s); }
	static void Lst<T>(List<T> l, String s) { for (var x in l) s.AppendF($"{x},"); s.AppendF("{}", l[0]); }
	static T Id<T>(T v) => v;
	static void Lam<T>(T v, String s) { delegate void() d = scope () => { s.AppendF($"{v}!"); }; d(); }
	static int32 Main() {
		E e = .B; F f = .Y; 
		String s = scope .();
		if (!Is<E>(E.B) || !IsT<E>(E.A) || IsT<int16>(E.A)) return 1;
		Show(f, s); Show((int16)3, s); Show<F>(F.X, s); Outer(e, s); if (s != "Y Y 3 3 X X B B B B ") { Console.WriteLine(s); return 2; }
		s.Clear();
		let p = scope Pair<E, char8>(.B, 'z'); p.Say(s); s.AppendF($"{p.mK}{p.Val}"); Object o = p.Box(); s.AppendF("{}", o is E); delete o; if (s != "B=z;Bztrue") { Console.WriteLine(s); return 3; }
		s.Clear();
		let d = scope Deep<E>(.B); d.Say(s); if (s != "<B>B=1;") { Console.WriteLine(s); return 4; }
		s.Clear();
		List<E> l = scope .(); l.Add(e); l.Add(E.A); Lst(l, s); s.AppendF($"{Id(e)} {Id<E>(E.A)}"); Lam(e, s); if (s != "B,A,BB AB!") { Console.WriteLine(s); return 5; }
		s.Clear();
		return 0;
	}
}
