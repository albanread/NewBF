// expect: 0
// `in` parameters and structs of more than three fields are the caller's own
// storage, also through a vtable, an interface, a `function`, a delegate, an
// event, a lambda and a method that only hands them on.
using System;

struct Big {
	public int[4] mData;
	public int mSum;
}

struct Four {
	public int32 a, b, c, d;
}

interface IBump {
	void Bump(Big b);
	void Inc(in int n);
}

class Base : IBump {
	public virtual void Bump(Big b) { int* p = (int*)&b.mData; p[0] += 1; }
	public virtual void Inc(in int n) { int* p = (int*)&n; *p += 1; }
}

class Derived : Base {
	public override void Bump(Big b) { int* p = (int*)&b.mData; p[0] += 10; }
	public override void Inc(in int n) { int* p = (int*)&n; *p += 10; }
}

struct Boxed : IBump {
	public int mN;
	public void Bump(Big b) { int* p = (int*)&b.mData; p[0] += mN; }
	public void Inc(in int n) { int* p = (int*)&n; *p += mN; }
}

delegate void BigEvent(Big b);
delegate void InEvent(in int n);
delegate void Gen<T>(in T v);

class Program {
	static void Set(Big b) { int* p = (int*)&b.mData; p[1] += 100; }
	static void HandOn(Big b) { Set(b); }
	static void SetFour(Four f) { int32* p = (int32*)&f.b; *p += 7; }
	static void Plus(in int n) { int* p = (int*)&n; *p += 1; }
	static void Copy(Big b) {
		var b;
		b.mData[0] = 999;
		b.mSum = 5;
	}
	[CallingConvention(.Cdecl)]
	static void CSet(Big b) { int* p = (int*)&b.mData; p[1] += 100; }
	static int SumOf(Big b) => b.mData[0] + b.mData[1] + b.mSum;
	static Big Make(int n) { Big b = .(); b.mData[0] = n; b.mSum = 2; return b; }

	static int32 Main() {
		int32 bad = 0;
		Big b = .();

		Base o = scope Derived();
		o.Bump(b);
		if (b.mData[0] != 10) { bad |= 1; }
		IBump i = scope Base();
		i.Bump(b);
		if (b.mData[0] != 11) { bad |= 2; }
		int n = 0;
		o.Inc(n);
		i.Inc(n);
		if (n != 11) { bad |= 4; }
		Boxed bx = .();
		bx.mN = 1000;
		i = bx;
		i.Bump(b);
		i.Inc(n);
		if (b.mData[0] != 1011 || n != 1011) { bad |= 8; }

		function void(Big) f = => Set;
		f(b);
		HandOn(b);
		if (b.mData[1] != 200) { bad |= 16; }
		function [CallingConvention(.Cdecl)] void(Big) cf = => CSet;
		cf(b);
		CSet(b);
		if (b.mData[1] != 200) { bad |= 32; }
		Copy(b);
		if (b.mData[0] != 1011 || b.mSum != 0) { bad |= 64; }

		Four q = .();
		function void(Four) ff = => SetFour;
		ff(q);
		SetFour(q);
		if (q.b != 14) { bad |= 128; }

		function void(in int) g = => Plus;
		n = 5;
		g(n);
		Plus(n);
		if (n != 7) { bad |= 256; }
		delegate void(in int) d = scope (x) => { int* p = (int*)&x; *p += 20; };
		d(n);
		if (n != 27) { bad |= 512; }
		delegate void(Big) db = scope [&] (x) => { int* p = (int*)&x.mData; p[2] += 3; n++; };
		db(b);
		if (b.mData[2] != 3 || n != 28) { bad |= 1024; }

		Event<BigEvent> ev = default;
		ev.Add(new => Set);
		ev.Add(new (x) => { Set(x); });
		ev(b);
		ev.Dispose();
		if (b.mData[1] != 400) { bad |= 2048; }
		InEvent ie = scope => Plus;
		ie(n);
		if (n != 29) { bad |= 4096; }
		Gen<int> gi = scope => Plus;
		gi(n);
		if (n != 30) { bad |= 8192; }

		// A value with no storage gets some.
		function int(Big) sum = => SumOf;
		if (sum(Make(3)) != 5 || SumOf(Make(4)) != 6) { bad |= 16384; }
		g(3 + 4);
		d(n * 2);
		if (n != 30) { bad |= 32768; }
		return bad;
	}
}
