// expect: 0
// N41: small forms that answered wrongly or were refused: a second local of
// the same name hides the first (upstream only warns), and a class with an
// overload of `ToString` keeps its base's text.
using System;

class T {
	public override void ToString(String s) { s.Append("T"); }
	public virtual void ToString(String s, int k) { s.AppendF("k{}", k); }
}
class W : T { public override void ToString(String s, int k) { s.AppendF("w{}", k); } }

class Program {
	public static int32 Main() {
		int32 bad = 0;
		int x = 1;
		int y = x + 1;
		int x = y * 10;
		if (x != 20) { bad |= 1; }
		{
			StringView x = "inner";
			if (x.Length != 5) { bad |= 2; }
		}
		if (x != 20) { bad |= 4; }
		String s = scope .();
		Object o = scope W();
		T t = scope W();
		o.ToString(s);
		t.ToString(s, 1);
		s.AppendF("{}", o);
		if (s != "Tw1T") { bad |= 8; }
		return bad;
	}
}
