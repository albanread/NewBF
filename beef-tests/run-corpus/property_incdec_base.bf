// expect: 0
// N11: `obj.Prop++` / `--` call the getter and setter, and `base.Prop`
// (read or assigned) calls the parent's accessor, not the override. Both
// were "not a storable place".
using System;
class B {
	int mV;
	public virtual int Val { get => mV; set { mV = value; } }
}
class D : B {
	public override int Val { get => base.Val; set { base.Val = value + 1; } }
}
class G { public int test { get; set; } public float F { get; set; } }
class Program {
	public static int32 Main() {
		int32 bad = 0;
		G g = scope G();
		g.test = 4;
		if (g.test++ != 4) bad += 1;
		if (++g.test != 6) bad += 2;
		g.test--;
		g.test += 2;
		if (g.test != 7) bad += 4;
		g.F = 1.5f;
		g.F++;
		if (g.F != 2.5f) bad += 8;
		D d = scope D();
		d.Val = 5;
		if (d.Val != 6) bad += 16;
		return bad;
	}
}
