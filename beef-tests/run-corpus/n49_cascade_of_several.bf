// expect: 63
// N49: `F(.. x)` where the check says which `F` is meant (upstream's FilePack.bf,
// which `BF_DEPENDS_MINIZ` brought in).
using System;
class Base
{
	public virtual void Name(String s) { s.Append("base"); }
}
class Derived : Base
{
	public override void Name(String s) { s.Append("der"); }
	public static void F(Object o) { }
	public static void F(String s) { s.Append("string"); }
	public static void G(int a, String s) { s.Append("int"); }
	public static void G(String a, String s) { s.Append("str"); s.Append(a); }

	public int32 Try()
	{
		int32 r = 0;
		let n = Name(.. scope .());
		if (n == "der") r |= 1;
		if (this.Name(.. scope String()) == "der") r |= 2;
		if (F(.. scope String()) == "string") r |= 4;
		if (G(3, .. scope .()) == "int") r |= 8;
		if (G("a", .. scope .()) == "stra") r |= 16;
		let kept = scope String("k");
		F(.. kept).Append("!");
		if (kept == "kstring!") r |= 32;
		return r;
	}
}
class Program
{
	public static int32 Main() => scope Derived().Try();
}
