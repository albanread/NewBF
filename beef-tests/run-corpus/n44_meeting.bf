// expect: 0
// N44: forms that were right alone and wrong or refused where two met.
using System;
using System.Collections;

// `>>` after a constant argument; a constant argument that shifts; an alias.
struct Fixed<TBits> where TBits : const int {
	public int32 mRaw;
	public const int32 One = 1 << TBits;
	public this(double v) { mRaw = (.)Math.Round(v * One); }
	public static Self operator+(Self a, Self b) { Self r = default; r.mRaw = a.mRaw + b.mRaw; return r; }
	public static implicit operator Self(int v) => .((double)v);
	public static explicit operator double(Self v) => v.mRaw / (double)One;
	public static int operator<=>(Self a, Self b) => a.mRaw <=> b.mRaw;
	// `(double)this`, whose `this` is an address: it was refused.
	public override void ToString(String s) => ((double)this).ToString(s);
	public int Bits => TBits;
}
typealias Q8 = Fixed<const 8>;

// The same conversions from `this`: an integer was the address.
struct Wrap {
	public int mN;
	public static explicit operator int32(Wrap w) => (.)w.mN;
	public static implicit operator String(Wrap w) => "wrap";
	public int32 Number() => (int32)this;
	public int Length() { String s = this; return s.Length; }
}

enum Suit { Clubs, Hearts; public StringView Label => this == .Clubs ? "c" : "h"; public int Twice() => Underlying * 2; }
class Key { public int mA; public this(int a) { mA = a; } }
class Table { public int mLast; public int this[Key k] { get { defer delete k; return k.mA; } set { mLast = k.mA + value; delete k; } } }

class Program {
	static int Apply(delegate int(int) f) => f(6);
	static int Len(StringView s) => s.Length;

	static int Main() {
		let list = scope List<Fixed<const 8>>() { .(3.25), -1, .(1.5) };
		list.Sort();
		if (scope $"{list[0]} {list[1] + list[2]}" != "-1 4.75") return 1;
		Q8 a = .(2.5), b = 2;
		if ((double)(a + b) != 4.5 || scope $"{a}" != "2.5" || Fixed<const (16 >> 2)>(1).Bits != 4 || Fixed<const 1 << 3>(1).Bits != 8) return 2;

		Wrap w = .() { mN = 9 };
		if (w.Number() != 9 || w.Length() != 4) return 3;

		// A fixed-size array made in a lambda, or in a hole of a text.
		if (Apply((x) => int[2](x, 1)[0] + 1) != 7) return 4;
		if (Len(scope $"<{StringView[2]("ab", "cde")[1]}>") != 5) return 5;

		// Texts that are an object's only where a member asks.
		bool yes = list.Count > 0;
		if ((yes ? "ab" : "c").Length != 2 || (yes ? "ab" : "c")[1] != 'b' || !("ab" + "cd").EndsWith("cd")) return 6;

		// An array without a name.
		if ((scope int[](1, 7))[1] != 7 || (scope int[7]).Count != 7) return 7;

		// The enum of a loop over an array made there.
		String s = scope .();
		for (let k in Enum.GetValues<Suit>()) s.AppendF("{}{}", k.Label, k.Twice());
		for (let k in Suit[2](.Hearts, .Clubs)) s.Append(k.Label);
		if (s != "c0h2hc") return 8;

		// `new .(…)` as an index.
		let t = scope Table();
		t[new .(4)] = 3;
		if (t.mLast != 7 || t[new .(5)] != 5) return 9;
		let d = scope Dictionary<String, int>();
		d[scope .("k")] = 1;
		if (d["k"] != 1) return 10;
		return 0;
	}
}
