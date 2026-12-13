// expect: 0
// N40: chains of generic extension methods, as upstream's BeefLinq has them:
// `decltype(default(T).GetEnumerator())` in what one gives, types nested in
// generic ones, `SelfOuter`, overloads that differ by `where` inside generic
// code, and `using` with such a call.
using System; using System.Collections;
static class X {
	public static void ToL<TC, TS>(this TC items, List<TS> output) where TC : concrete, IEnumerable<TS> { for (var i in items) output.Add(i); }
	public static void ToL<TE, TS>(this TE items, List<TS> output) where TE : concrete, IEnumerator<TS> { for (var i in items) output.Add(i); }
	struct It<TE, TS> : IDisposable where TE : concrete, IEnumerator<TS> { internal TE mEnum; public this(TE e) { mEnum = e; } public void Dispose() mut {} }
	struct Tk<TS, TE> : It<TE, TS>, IEnumerable<TS> where TE : concrete, IEnumerator<TS> {
		int mC; public this(TE e, int c) : base(e) { mC = c; }
		public Result<TS> GetNext() mut { while (mC-- > 0 && mEnum.GetNext() case .Ok(let val)) return val; return .Err; }
		public Enumerator GetEnumerator() => .(this);
		public struct Enumerator : IEnumerator<TS> { SelfOuter mEnum; public this(SelfOuter e) { mEnum = e; } public Result<TS> GetNext() mut => mEnum.GetNext(); }
	}
	public static Tk<TS, decltype(default(TC).GetEnumerator())> Tak<TC, TS>(this TC items, int c) where TC : concrete, IEnumerable<TS> { return .(items.GetEnumerator(), c); }
	public static Tk<TS, TE> Tak<TE, TS>(this TE items, int c) where TE : concrete, IEnumerator<TS> { return .(items, c); }
}
static class En { struct It { public static It<TE, TS> Wrap<TE, TS>(TE e) where TE : concrete, IEnumerator<TS> { return .(e); }
 public static It<decltype(default(TC).GetEnumerator()), TS> Wrap<TC, TS>(TC c) where TC : concrete, IEnumerable<TS> { return .(c.GetEnumerator()); } }
struct It<TE, TS> : IDisposable where TE : concrete, IEnumerator<TS> { public TE mEnum; public this(TE e) { mEnum = e; } public void Dispose() mut {} }
	public static TS F2<TC, TS>(this TC items) where TC : concrete, IEnumerable<TS> { return First<decltype(default(TC).GetEnumerator()), TS>(items.GetEnumerator()); }
	public static TS First<TL, TS>(TL items) where TL : concrete, IEnumerator<TS> {
		using (var it = It.Wrap<TL, TS>(items)) {
		var e = it.mEnum;
		if (e.GetNext() case .Ok(let v)) return v;
		} return default;
	}
}
static class Y {
	public static bool Eq<TL, TR, TS>(this TL l, TR r) where TL : concrete, IEnumerable<TS> where TR : concrete, IEnumerable<TS> where bool : operator TS == TS { return true; }
	public static bool Eq<TL, TR, TS>(this TL l, TR r) where TL : concrete, IEnumerator<TS> where TR : concrete, IEnumerable<TS> where bool : operator TS == TS { return false; }
}
class Program {
	public static int Main() {
		let d = scope List<int>(); d.Add(4); d.Add(5); d.Add(6);
		let a = d.Tak(2).ToL(.. scope .());
		if (a.Count != 2) return 1;
		let b = d.Tak(3).Tak(1).ToL(.. scope .());
		if (b.Count != 1 || b[0] != 4) return 2;
		let e = scope List<int>(); e.Add(4); e.Add(5);
		if (!e.Eq(a)) return 3;
		if (d.F2() != 4) return 4;
		if (En.First<ListEnumerator<int>, int>(a.GetEnumerator()) != 4) return 5;
		IDisposable r = scope Res();
		using (r) { if (Res.sGone != 0) return 6; }
		return Res.sGone - 1;
	}
}
class Res : IDisposable { public static int sGone; public void Dispose() { sGone++; } }
