// expect: 0
// N40: generic methods of generic extensions and of a field by its bare name; properties of enums in extensions; T.Static; ranges of arrays; raw arrays; look-ups by another type.
using System.Collections;
using System;

namespace P1
{
	class Out { static int sN; static void Hit(int a) { sN += a; } public class In { public delegate void D(int a); public int Go() { D d = scope => Hit; d(4); D e = new => Out.Hit; e(5); delete e; return sN; } } }  class Program { 
		public static int RunAll() { let i = scope Out.In();  return i.Go() - 9 ; } }
}

namespace P2
{
	class Program { static void Swap<T>(ref T a, ref T b) { let t = a; a = b; b = t; }
		public static int RunAll() { var s = "l", t = "r"; Swap(ref s, ref t); return s == "r" ? 0 : 1; } }
}

namespace P3
{
	class Program { static void Swap<T>(ref T a, ref T b) { let t = a; a = b; b = t; }
		public static int RunAll() { var s = 1; var t = 2; Swap(ref s, ref t); int[2] k = .(3, 4); Swap(ref k[0], ref k[1]); return s + k[0] - 6; } }
}

namespace P4
{
	enum K { A, B }
	struct Tok { public K mK; public int mP; public double mV; public this(K k, int p, double v = 0) { mK = k; mP = p; mV = v; } }
	class Program {
		public static int RunAll() { let l = scope List<Tok>(); l.Add(.(.B, 3)); l.Add(.(.B, 3, 2.5)); Tok t = .(.A, 1); return l[0].mP - 3 + (int)t.mK; } }
}

namespace P5
{
	class Program { static int Find(int[] a, int v) { for (let x in a) { if (x == v) return @x.Index; } return -1; }
		public static int RunAll() { return Find(scope .(4, 5, 6), 6) - 2; } }
}

namespace P6
{
	class Program { static int Find(int[] a, int v) { return a[v]; }
		public static int RunAll() { return Find(scope int[](4, 5, 6), 1) - 5 + Find(scope .[2](7, 8), 1) - 8; } }
}

namespace P7
{
	struct Pair7<A, B> { public A mA; public B mB; public this(A a, B b) { mA = a; mB = b; }  public static implicit operator Pair7<A, B>((A a, B b) t) => .(t.a, t.b); }
	class Node7<T> { public T mVal; public this(T v, Node7<T> n = null) { mVal = v; } }
	class Program {
		public static int RunAll() {  let n = scope Node7<Pair7<int, bool>>(.(1, true), new .(.(2, false), null)); return n.mVal.mA - 1; } }
}

namespace P8
{
	class Cache8<K, V> { public V Get(K k, delegate V(K) make) => make(k); }
	class Program {
		public static int RunAll() { int calls = 0; let c = scope Cache8<int, double>(); c.Get(2, scope [&](k) => { calls++; return k * 0.5; }); return calls - 1; } }
}

namespace P9
{
	class Program { static int Count<T, P>(T[] a, P pred) where P : delegate bool(T) { int n = 0; for (let v in a) if (pred(v)) n++; return n; }
		public static int RunAll() { return Count(scope int[](1, 2, 3, 4), scope (x) => x % 2 == 0) - 2; } }
}

namespace P10
{
	enum Day : uint8 { Mon = 1, Tue; public Day Next => (.)(this.Underlying + 1); }
	class Program {
		public static int RunAll() { var d = Day.Mon; return d.Next == .Tue ? 0 : 1; } }
}

namespace P11
{
	interface IShape { static int Corners { get; } }
	struct Sq : IShape {  public static int Corners => 4; }
	class Program { static int C<T>() where T : IShape { return T.Corners; } static int D<T>(T a) where T : IShape => T.Corners * 2;
		public static int RunAll() { return C<Sq>() + D(Sq()) - 12; } }
}

namespace P12
{
	class Program { const int[?] cPrimes = .(2, 3, 5, 7);
		public static int RunAll() { int sum = 0; for (let p in cPrimes) sum += p; return sum - 17 + cPrimes[1] - 3 + cPrimes.Count - 4; } }
}

namespace P13
{
	class Program { 
		public static int RunAll() { int[] a = scope .(1, 2, 3); Span<int> sp = .(a, 1); let s = a[1...2]; String t = "abc"; StringView v = t; return sp[^1] - 3 + s[^2] - 2 + a[^1] - 3 + (t[^1] == 'c' ? 0 : 1) + (v[^2] == 'b' ? 0 : 1) + v[1...].Length - 2 + v[0..<2].Length - 2; } }
}

namespace P14
{
	class Program {  static T* New<T>(void* m) where T : struct { let p = (T*)m; *p = default; return p; }
		public static int RunAll() { int q = 5; int* r = New<int>(&q); return q + *r; } }
}

namespace P15
{
	class Program {  static T* New<T>(void* m) where T : struct { T* p = (T*)m; if (p != null) *p = default; return p; } static T Get<T>(void* m) => *(T*)m;
		public static int RunAll() { int q = 5; int* r = New<int>(&q); q = 6; return Get<int>(&q) - *r; } }
}

namespace P16
{
	class Program {  static int sQ = 5; static void* Take(int n) => &sQ; static T* New<T>() where T : struct { let p = (T*)Take(sizeof(T)); *p = default; return p; }
		public static int RunAll() { int* r = New<int>();  return *r; } }
}

namespace P17
{
	class Program {  static int sQ = 5; static void* Take(int n) => &sQ; static T* New<T>() where T : struct { let p = (T*)Take(sizeof(T)); if (p != null) *p = default; return p; }
		public static int RunAll() { int* r = New<int>();  return *r; } }
}

namespace P18
{
	class Arena { int mQ; public void* Take(int n) { return &mQ; } public T* New<T>() where T : struct { let p = (T*)Take(sizeof(T)); if (p != null) *p = default; return p; } }
	class Program { 
		public static int RunAll() { let a = scope Arena(); int* r = a.New<int>();  return *r; } }
}

namespace P19
{
	class Program { static void Rev<T>(Span<T> s) { }
		public static int RunAll() {int[] a = scope .(1, 2, 3, 4, 5); Rev<int>(a); Rev<int>(.(a, 1, 3)); return a[0] -1 ; } }
}

namespace P20
{
	class Program { static void Rev<T>(Span<T> s) { s[0] = s[1]; }
		public static int RunAll() {int[] a = scope .(1, 2, 3, 4, 5);  Rev<int>(.(a, 1, 3)); Span<int> sp = .(a, 2); return a[1] - 3 + sp[^1] - 5; } }
}

namespace P21
{
	class Program {  static int sQ = 5; static void* Take(int n) => &sQ;
		public static int RunAll() { let p = (int*)Take(4); *p = default; int* r = (int*)Take(1); return *p + *r; } }
}

namespace P22
{
	class Program { 
		public static int RunAll() { int[] a = scope .(1, 2, 3); return a[1...2].Length - 2 + a[1...][0] - 2; } }
}

namespace P23
{
	enum Day : uint8 { Mon = 1, Tue, Wed}
	extension Day { public static int Cn => 4;  }
	class Program {
		public static int RunAll() { return Day.Cn - 4; } }
}

namespace P24
{
	enum Day : uint8 { Mon = 1, Tue, Wed; public static int Cn => 4;}
	class Program {
		public static int RunAll() { return Day.Cn - 4; } }
}

namespace P25
{
	enum Day : uint8 { Mon = 1, Tue, Wed; public static int Cn { get { return 4; } } public static int Count => 3; }
	class Program {
		public static int RunAll() { return Day.Cn - 4 + Day.Count - 3; } }
}

namespace P26
{
	enum Day : uint8 { Mon = 1, Tue, Wed}
	extension Day { public int Cnt => 4; public int M() => 4; public static int S() => 4; }
	class Program {
		public static int RunAll() { return Day.S() - 4 + Day.Mon.Cnt - 4 + Day.Tue.M() - 4; } }
}

namespace P27
{
	class Program {
		public static int RunAll() { var q = new int32[3]*; q[1] = 8; q[2] = 0; defer delete q; if (q[1] != 8) return 3; return q[2]; } }
}

namespace P28
{
	class Program {
		public static int RunAll() { int32* q = new int32[3]*; q[1] = 8; q[2] = 0; defer delete q; if (q[1] != 8) return 3; return q[2]; } }
}

namespace P29
{
	class Program {
		public static int RunAll() { int32* q = new .[3]*; q[1] = 8; q[2] = 0; delete q; return 0; } }
}

namespace P30
{
	class Program {
		public static int RunAll() { int32* q = scope .[3]*; q[1] = 8; q[2] = 0; return q[2]; } }
}

namespace P31
{
	enum Day : uint8 { Mon = 1, Tue, Last = Tue }
	class Program {
		public static int RunAll() { if ((uint8)Day.Last != 2) return 4; return 0; } }
}

namespace P32
{
	enum Day : uint8 { Mon = 1, Tue, Last = Tue; public bool Free => this == .Mon; public StringView Short => this == .Tue ? "TU" : "MO"; }
	class Program {
		public static int RunAll() { let d = Day.Tue; if (d.Free || d.Short != "TU") return 4; return 0; } }
}

namespace P33
{
	enum Day : uint8 { Mon = 1, Tue, Last = Tue; public bool Free => this == .Mon;  public StringView Short { get { switch (this) { case .Mon: return "MO"; default: return "TU"; } } } }
	class Program {
		public static int RunAll() { var d = Day.Tue; if (d.Free || Day.Last != .Tue || d.Short != "TU") return 4; return 0; } }
}

namespace P34
{
	class Program {
		public static int RunAll() { let d = scope Dictionary<String, int>(); d["ab"] = 4; StringView v = "xab"; let k = v.Substring(1); if (!d.ContainsKeyAlt(k) || !d.TryGetValueAlt(k, let x) || x != 4) return 1; if (d.GetValueAlt(k) case .Ok(let z)) { if (z != 4) return 2; } else return 3; if (d.ContainsKeyAlt(v) || !d.RemoveAlt(k) || d.Count != 0) return 4; return 0; } }
}

namespace P35
{
	class Program {
		public static int RunAll() { let d = scope Dictionary<String, int>(); StringView v = "xab"; for (int i < 40) { let s = scope String(); i.ToString(s); if (d.TryAddAlt((StringView)s, var kp, var vp)) { *kp = new String(s); *vp = i; } } if (d.Count != 40 || d["31"] != 31) return 1; for (let kv in d) delete kv.key; return 0; } }
}

namespace P36
{
	class Program {
		public static int RunAll() { let h = scope HashSet<String>(); h.Add("ab"); if (!h.ContainsAlt(StringView("ab")) || h.ContainsAlt(StringView("b"))) return 1; if (h.GetAndRemoveAlt(StringView("ab")) case .Err) return 2; return h.Count; } }
}

namespace P37
{
	extension List<T> { public R Fold<R>(R a, delegate R(R, T) f) { R r = a; for (let t in this) r = f(r, t); return r; } }
	class Program {
		public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Fold<int>(0, scope (a, b) => a + b) - 6; } }
}

namespace P38
{
	extension List<T> { public R Fold<R>(R a, delegate R(R, T) f) { R r = a; for (let t in this) r = f(r, t); return r; } }
	class Program {
		public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Fold(0, scope (a, b) => a + b) - 6; } }
}

namespace P39
{
	class Box39<T> { public T mV; }
	extension Box39<T> { public bool Is<O>(O o) where bool : operator T == O => mV == o; public static int S<Q>() => sizeof(Q); }
	class Program {
		public static int RunAll() { let l = scope Box39<String>(); l.mV = "a"; return l.Is((StringView)"a") && Box39<int>.S<int32>() == 4 ? 0 : 1; } }
}

namespace P40
{
	class Ini { Dictionary<String, Dictionary<String, int>> mS = new .() ~ DeleteDictionaryAndKeysAndValues!(_); public int this[StringView s, StringView k] { get { if (mS.TryGetValueAlt(s, let d) && d.TryGetValueAlt(k, let v)) return v; return 0; } } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i["a", "b"]; } }
}

namespace P41
{
	class Ini { Dictionary<String, Dictionary<String, int>> mS = new .() ~ DeleteDictionaryAndKeysAndValues!(_); public int G(StringView s, StringView k) { if (mS.TryGetValueAlt(s, let d) && d.TryGetValueAlt(k, let v)) return v; return 0;  } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G("a", "b"); } }
}

namespace P42
{
	class Ini { Dictionary<String, int> mS = new .() ~ DeleteDictionaryAndKeys!(_); public int G(StringView s, StringView k) { if (mS.TryGetValueAlt(s, let d) ) return d; return 0;  } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G("a", "b"); } }
}

namespace P43
{
	class Ini { Dictionary<String, int> mS = new .() ~ DeleteDictionaryAndKeys!(_); public int G(StringView s, StringView k) { if (mS.TryGetValueAlt<StringView>(s, let d) ) return d; return 0;  } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G("a", "b"); } }
}

namespace P44
{
	class B44<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); }
	class Ini { B44<int> mB = new .() ~ delete _; public int G() { return mB.S<int32>(1); } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G() - 4; } }
}

namespace P45
{
	class B45<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); }
	class Ini { B45<int> mB = new .() ~ delete _; public int G() { return mB.S((int32)1); } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G() - 4; } }
}

namespace P46
{
	class B46<T> { public T mV; }
	extension B46<T> { public int S<Q>(Q q) => sizeof(Q); }
	class Ini { B46<int> mB = new .() ~ delete _; public int G() { return mB.S<int32>(1); } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G() - 4; } }
}

namespace P47
{
	class B47<T> { public T mV; }
	extension B47<T> { public bool S<Q>(Q q, out T k) { k = default; return true; } }
	class Ini { B47<int> mB = new .() ~ delete _; public int G(StringView s) { if (mB.S(s, let v)) return v; return 2; } }
	class Program {
		public static int RunAll() { let i = scope Ini(); return i.G("a"); } }
}

namespace P48
{
	class B48<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public void G(out B48<T> b) { b = this; } }
	class Program {
		public static int RunAll() { let i = scope B48<int>(); i.G(let k); return k.S<int32>(1) - 4; } }
}

namespace P49
{
	class B49<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public bool G(out B49<T> b) { b = this; return true; } }
	class Program {
		public static int RunAll() { let i = scope B49<int>(); if (i.G(let k) && k.S<int32>(1) == 4) return 0; return 1; } }
}

namespace P50
{
	class B50<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public bool G(out B50<T> b) { b = this; return true; } }
	class P { B50<int> mB = new .() ~ delete _; public int F(int q) { if (mB.G(let k) && k.S<int32>(1) == 4) return 0; return 1; } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
}

namespace P51
{
	class B51<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public bool G<A>(A a, out T b) { b = mV; return true; } }
	class P { B51<B51<int>> mB = new .() ~ delete _; public int F(int q) { mB.mV = scope B51<int>(); if (mB.G<int8>(1, let k) && k.S<int32>(1) == 4) return 0; return 1; } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
}

namespace P52
{
	class B52<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public bool G<A>(A a, out T b) { b = mV; return true; } }
	class P { B52<B52<int>> mB = new .() ~ delete _; public int F(int q) { mB.mV = scope B52<int>(); mB.G<int8>(1, let k); return k.S<int32>(1) - 4; } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
}

namespace P53
{
	class B53<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public bool G<A>(A a, out T b) { b = mV; return true; } }
	class P { B53<B53<int>> mB = new .() ~ delete _; public int F(int q) { mB.mV = scope B53<int>(); B53<int> k; mB.G<int8>(1, out k); return k.S<int32>(1) - 4; } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
}

namespace P54
{
	class B54<T> { public T mV; public int S<Q>(Q q) => sizeof(Q);  }
	class P { public int F(B54<int> k) {  return (/*:B54<int>*/k).S<int32>(1) - 4; } }
	class Program {
		public static int RunAll() { return (scope P()).F(scope B54<int>()); } }
}

namespace P55
{
	class B55<T> { public T mV; public int S<Q>(Q q) => sizeof(Q); public B55<int> Get<Q>(Q q) => null; }
	class Program {
		public static int RunAll() { let b = scope B55<int8>(); return b.Get<int>(1) == null ? 0 : 1; } }
}

namespace P56
{
	class B56<T> { public T mV; public bool G<A>(A a, out T b) { b = mV; return true; } }
	class P { B56<B56<int>> mB = new .() ~ delete _; public int F(int q) { mB.mV = scope B56<int>(); mB.G<int8>(1, let k); return k.mV; } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
}

namespace P57
{
	class B57<T> { public T mV; public int S() => 0; public bool G(int a, out T b) { b = mV; return true; } }
	class P { B57<B57<int>> mB = new .() ~ delete _; public int F(int q) { mB.mV = scope B57<int>(); mB.G(1, let k); return k.S(); } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
}

namespace P58
{
	class B58<T> { public T mV; public int S<Q>(Q q) => 0; public bool G(int a, out T b) { b = mV; return true; } }
	class P { B58<B58<int>> mB = new .() ~ delete _; public int F(int q) { mB.mV = scope B58<int>(); mB.G(1, let k); return k.S<int>(1); } }
	class Program {
		public static int RunAll() { return (scope P()).F(1); } }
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
		if (P20.Program.RunAll() != 0) { Console.WriteLine("P20: {}", P20.Program.RunAll()); return 20; }
		if (P21.Program.RunAll() != 0) { Console.WriteLine("P21: {}", P21.Program.RunAll()); return 21; }
		if (P22.Program.RunAll() != 0) { Console.WriteLine("P22: {}", P22.Program.RunAll()); return 22; }
		if (P23.Program.RunAll() != 0) { Console.WriteLine("P23: {}", P23.Program.RunAll()); return 23; }
		if (P24.Program.RunAll() != 0) { Console.WriteLine("P24: {}", P24.Program.RunAll()); return 24; }
		if (P25.Program.RunAll() != 0) { Console.WriteLine("P25: {}", P25.Program.RunAll()); return 25; }
		if (P26.Program.RunAll() != 0) { Console.WriteLine("P26: {}", P26.Program.RunAll()); return 26; }
		if (P27.Program.RunAll() != 0) { Console.WriteLine("P27: {}", P27.Program.RunAll()); return 27; }
		if (P28.Program.RunAll() != 0) { Console.WriteLine("P28: {}", P28.Program.RunAll()); return 28; }
		if (P29.Program.RunAll() != 0) { Console.WriteLine("P29: {}", P29.Program.RunAll()); return 29; }
		if (P30.Program.RunAll() != 0) { Console.WriteLine("P30: {}", P30.Program.RunAll()); return 30; }
		if (P31.Program.RunAll() != 0) { Console.WriteLine("P31: {}", P31.Program.RunAll()); return 31; }
		if (P32.Program.RunAll() != 0) { Console.WriteLine("P32: {}", P32.Program.RunAll()); return 32; }
		if (P33.Program.RunAll() != 0) { Console.WriteLine("P33: {}", P33.Program.RunAll()); return 33; }
		if (P34.Program.RunAll() != 0) { Console.WriteLine("P34: {}", P34.Program.RunAll()); return 34; }
		if (P35.Program.RunAll() != 0) { Console.WriteLine("P35: {}", P35.Program.RunAll()); return 35; }
		if (P36.Program.RunAll() != 0) { Console.WriteLine("P36: {}", P36.Program.RunAll()); return 36; }
		if (P37.Program.RunAll() != 0) { Console.WriteLine("P37: {}", P37.Program.RunAll()); return 37; }
		if (P38.Program.RunAll() != 0) { Console.WriteLine("P38: {}", P38.Program.RunAll()); return 38; }
		if (P39.Program.RunAll() != 0) { Console.WriteLine("P39: {}", P39.Program.RunAll()); return 39; }
		if (P40.Program.RunAll() != 0) { Console.WriteLine("P40: {}", P40.Program.RunAll()); return 40; }
		if (P41.Program.RunAll() != 0) { Console.WriteLine("P41: {}", P41.Program.RunAll()); return 41; }
		if (P42.Program.RunAll() != 0) { Console.WriteLine("P42: {}", P42.Program.RunAll()); return 42; }
		if (P43.Program.RunAll() != 0) { Console.WriteLine("P43: {}", P43.Program.RunAll()); return 43; }
		if (P44.Program.RunAll() != 0) { Console.WriteLine("P44: {}", P44.Program.RunAll()); return 44; }
		if (P45.Program.RunAll() != 0) { Console.WriteLine("P45: {}", P45.Program.RunAll()); return 45; }
		if (P46.Program.RunAll() != 0) { Console.WriteLine("P46: {}", P46.Program.RunAll()); return 46; }
		if (P47.Program.RunAll() != 0) { Console.WriteLine("P47: {}", P47.Program.RunAll()); return 47; }
		if (P48.Program.RunAll() != 0) { Console.WriteLine("P48: {}", P48.Program.RunAll()); return 48; }
		if (P49.Program.RunAll() != 0) { Console.WriteLine("P49: {}", P49.Program.RunAll()); return 49; }
		if (P50.Program.RunAll() != 0) { Console.WriteLine("P50: {}", P50.Program.RunAll()); return 50; }
		if (P51.Program.RunAll() != 0) { Console.WriteLine("P51: {}", P51.Program.RunAll()); return 51; }
		if (P52.Program.RunAll() != 0) { Console.WriteLine("P52: {}", P52.Program.RunAll()); return 52; }
		if (P53.Program.RunAll() != 0) { Console.WriteLine("P53: {}", P53.Program.RunAll()); return 53; }
		if (P54.Program.RunAll() != 0) { Console.WriteLine("P54: {}", P54.Program.RunAll()); return 54; }
		if (P55.Program.RunAll() != 0) { Console.WriteLine("P55: {}", P55.Program.RunAll()); return 55; }
		if (P56.Program.RunAll() != 0) { Console.WriteLine("P56: {}", P56.Program.RunAll()); return 56; }
		if (P57.Program.RunAll() != 0) { Console.WriteLine("P57: {}", P57.Program.RunAll()); return 57; }
		if (P58.Program.RunAll() != 0) { Console.WriteLine("P58: {}", P58.Program.RunAll()); return 58; }
		return 0;
	}
}
