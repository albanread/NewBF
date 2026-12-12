// expect: 0
// N29: a value read through `?.` is nullable: no value when the chain meets
// null. Fields, properties and method results; `(a?.b?.f).GetValueOrDefault()`;
// a declaration as a condition; `str ?? view` takes the value struct.
using System;

class Program {
	class B {
		public int mInt = 123;
		public String mStr;
		public int Val { get { return 234; } }
		public int GetVal() { return 345; }
		public StringView View { get { return "B"; } }
	}
	class A { public B mB; public B mB2; }

	public static int32 Main() {
		int32 bad = 0;
		A a = scope .();
		a.mB = scope .();
		if (int i = a?.mB?.mInt) { if (i != 123) { bad |= 1; } } else { bad |= 1; }
		if (int i = a?.mB2?.mInt) { bad |= 2; }
		int? v = a?.mB2?.mInt;
		if (v.HasValue) { bad |= 4; }
		var p = a?.mB?.Val;
		if (p.Value != 234) { bad |= 8; }
		var m = a?.mB?.GetVal();
		if (m.Value != 345) { bad |= 16; }
		var m2 = a?.mB2?.GetVal();
		if (m2.HasValue) { bad |= 32; }
		if ((a?.mB?.mInt).GetValueOrDefault() != 123) { bad |= 64; }
		if ((a?.mB2?.mInt).GetValueOrDefault() != 0) { bad |= 128; }
		if (a?.mB?.mStr?.Length != null) { bad |= 256; }
		B b = a.mB;
		StringView sv = b.mStr ?? b.View;
		if (sv != "B") { bad |= 512; }
		b.mStr = scope String("Str");
		sv = b.mStr ?? b.View;
		if (sv != "Str") { bad |= 1024; }
		return bad;
	}
}
