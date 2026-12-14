// N43: what is wrong in a field's destructor.
using System;

class Holder
{
	String mA = new .("a") ~ { _.Lengh; delete _; }; // refuse: `String` has no member `Lengh`
	int mB = 1 ~ { int x = "a"; };                   // refuse: cannot convert `String` to `int`
}

class Program
{
	static int Main() { scope Holder(); return 0; }
}
