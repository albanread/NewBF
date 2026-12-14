// expect: 38
// N47: `base.M(x)` is the nearest base's overload that takes `x`.
using System;
abstract class A { public abstract int En(char32 c, int n); public virtual int En(StringView s, int n) { int k = 0; for (let c in s.DecodedChars) k += En(c, n); return k; } }
class B : A { public override int En(char32 c, int n) => n; }
class C : B { public override int En(StringView s, int n) { return 1 + base.En(s, n); } public int Both(StringView s) => base.En(s, 2) + base.En('a', 1) + En('b', 1); }
class Program
{
	public static int32 Main()
	{
		let c = scope C(); B b = c; A a = scope B();
		return (int32)(c.En("abc", 2) + b.En("ab", 3) + a.En("ab", 10) + c.Both("a")); // 7 + 7 + 20 + 4
	}
}
