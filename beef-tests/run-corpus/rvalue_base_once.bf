// expect: 0
// N36: the object of `f().Prop`, `f().Value.Length` and `a[i++].Prop` is
// evaluated once (it ran twice, or six times), and a literal or a derived
// object is the value of a returned `Result`.
using System;
using System.Collections;

struct S {
	public int mA;
	public int P { get { return mA; } }
	public int F() { return mA; }
}

class Animal { public virtual int Legs() => 4; }
class Bird : Animal { public override int Legs() => 2; }

class Holder {
	public int mN;
	public int Size { get { return mN; } set { mN = value; } }
}

class Program {
	static int sN;
	static Holder sH;
	static S G() { sN++; S s; s.mA = 1; return s; }
	static Result<int> R() { sN++; return 5; }
	static Result<String> T() { sN++; return "bc"; }
	static Holder H() { sN++; return sH; }
	static Result<Animal> Make(bool b) { if (!b) return .Err; return new Bird(); }

	static int Nine() { return 9; }

	static int32 Once(int32 bit) {
		int n = sN;
		sN = 0;
		return n == 1 ? 0 : bit;
	}

	public static int32 Main() {
		int32 bad = 0;
		sH = scope Holder();
		if (G().P != 1) { bad |= 1; } bad |= Once(2);
		if (R().Value != 5) { bad |= 1; } bad |= Once(4);
		String s = T().Value;
		bad |= Once(8);
		if (T().Value != "bc") { bad |= 1; } bad |= Once(16);
		if (T().Value.Length != 2) { bad |= 1; } bad |= Once(32);
		H().Size = 7; bad |= Once(64);
		H().Size += 2; bad |= Once(128);
		H().mN++; bad |= Once(256);
		if (H().Size != 10) { bad |= 1; } bad |= Once(512);
		H().Size = Nine(); if (sH.mN != 9) { bad |= 1; } bad |= Once(4096);
		H().mN = Nine() + 1; if (sH.mN != 10) { bad |= 1; } bad |= Once(8192);
		H().mN += Nine(); if (sH.mN != 19) { bad |= 1; } bad |= Once(16384);
		S[] a = scope S[3];
		a[1].mA = 8;
		int i = 0;
		if (a[++i].P != 8 || i != 1) { bad |= 1024; }
		Animal b = Make(true).Value;
		if (b.Legs() != 2 || s != "bc") { bad |= 2048; }
		delete b;
		return bad;
	}
}
