// expect: 0
// N37: what a method or a getter gives is known to be a `T[]` (`Make(3).Count`,
// `var a = Make(3); delete a;` freed a pointer inside the block), so is
// `var b = a;`, and `defer delete a;`. A `new` method hides a virtual one.
using System;

class Holder
{
	int[] mAr = new int[2] ~ delete _;
	public int[] Ar => mAr;
	public int[] Get() => mAr;
	public int Own() { let a = Ar; a[0]++; return Ar.Count * 10 + a[0]; }
	public static int[] Make(int n) { let r = new int[n]; for (int i < n) r[i] = i * 3; return r; }
}
class A { public virtual int C(int n) => n; public virtual int D() => 1; }
class B : A { public new int C(int n) => -1; public new virtual int D() => 2; }
class E : B { public override int D() => 3; }

class Program
{
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }

	static int32 Main()
	{
		var a = Holder.Make(3);
		defer delete a;
		int sum = 0;
		for (let x in a) sum += x;
		T("made", a.Count == 3 && a[2] == 6 && sum == 9);
		var b = Holder.Make(4);
		var c = b;
		T("copied", c.Count == 4);
		delete c;
		let h = scope Holder();
		h.Ar[1] = 5;
		for (let x in h.Get()) sum += x;
		T("given", h.Ar.Count == 2 && h.Get().Count == 2 && sum == 14 && h.Own() == 21);
		int[] d = Holder.Make(2);
		defer:: delete d;

		A p = scope E();
		B q = (B)p;
		T("hidden", p.C(3) == 3 && q.C(3) == -1 && p.D() == 1 && q.D() == 3);
		return sBad;
	}
}
