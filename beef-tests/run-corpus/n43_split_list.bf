// expect: 42
// N43: `SplitList<T>`, a list whose items lie field by field: `l[i].mA`, a
// `for` over it, `l.Data.mA`, whole items, and what moves them.
using System;
using System.Collections;

struct Part : this(int32 mA, float mB)
{
	int16 mC = 123;
	public String mName = "part";
	public static int sCount = 9;
}

struct Tail { public int64 mA; public int8 mB; }
struct Roomy { public Tail mTail; public int8 mNext; public this(int a, int b) { mTail = .(); mTail.mA = a; mTail.mB = (int8)b; mNext = (int8)(a + b); } }

class Program
{
	static int Sum(SplitList<Part> l)
	{
		int s = 0;
		for (let a in l.Data.mA) s += a;
		return s;
	}

	static int Main()
	{
		bool ok = true;
		SplitList<Part> l = scope .();
		for (int32 i < 10)
			l.Add(.(i, i * 0.5f));
		ok &= l.Count == 10 && l[3].mA == 3 && l[3].mB == 1.5f && l[9].[Friend]mC == 123 && l[4].mName == "part";
		l[3].mA = 30;
		l[4].mA += 5;
		l[5].mA++;
		l[2].mName = "two";
		ok &= l[3].mA == 30 && l[4].mA == 9 && l[5].mA == 6 && l[2].mName.Length == 3;
		Part p = l[3];
		ok &= p.mA == 30 && p.mB == 1.5f;
		p.mA = 31;
		l[3].Value = p;
		ok &= l[3].Value.mA == 31 && Sum(l) == 45 + 28 + 5 + 1;
		ok &= l.Data.mB[1] == 0.5f && l.Data.mA.Length == 10;
		l.Data.mB[1] = 8;
		ok &= l[1].mB == 8;
		for (var e in l)
		{
			if (@e.Index < 2)
				e.mA = 100;
		}
		ok &= l[0].mA == 100 && l[1].mA == 100 && l[2].mA == 2;

		l.RemoveAt(0);
		l.RemoveAtFast(0);
		ok &= l.Count == 8 && l[0].mA == 9 && l[0].mB == 4.5f && l[1].mName == "two" && l[7].mA == 8;
		l.RemoveRange(1, 3);
		ok &= l.Count == 5 && l[1].mA == 6 && l[1].mB == 2.5f;
		for (let e in l)
		{
			if (e.mA == 6)
				@e.Remove();
		}
		ok &= l.Count == 3 && l[1].mA == 7;
		ok &= l.FindIndex(scope (x) => x.mA == 8) == 2;
		let q = l[0].Value;
		ok &= l.IndexOf(q) == 0 && l.Contains(q) && l.Remove(q) && !l.Contains(q);
		l.Clear();
		ok &= l.IsEmpty;

		// The next field lies in the room at the end of a `Tail`.
		let r = scope SplitList<Roomy>();
		for (int i < 20)
			r.Add(.(i, i + 1));
		for (int i < 20)
			ok &= r[i].mTail.mA == i && r[i].mTail.mB == i + 1 && r[i].mNext == 2 * i + 1 && r.Data.mNext[i] == 2 * i + 1;
		return ok ? 42 : 1;
	}
}
