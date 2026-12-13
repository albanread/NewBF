using System;

// N42: a name declared twice in one type, or in a type and its extension.
// With `new` the second field has storage of its own, but nothing that sees
// both can say which it means.
class A
{
	public int mA = 1;
	public int mB = 2;
	public int mA = 3; // refuse: a field named `mA` has already been declared in `A`
	public int P { get; set; }
	public int P { get; set; } // refuse: a property named `P` has already been declared in `A`
}
extension A
{
	public int32 mB = 4; // refuse: a field named `mB` has already been declared in `A`, at
	public int mC = 5;
}
class N
{
	public int mN = 1;
}
extension N
{
	public new int mN = 2;
}
enum E
{
	One,
	Two,
	One // refuse: a case named `One` has already been declared in `E`
}
class Program
{
	static int Main()
	{
		N n = scope N();
		return n.mN; // refuse: ambiguous: `N` has a field `mN` at
	}
}
