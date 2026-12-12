// expect: 0
// N37: properties and indexers through an interface: read, written, `+=`,
// defaults in the interface that name the others, overrides, explicit ones,
// structs in a box; a `<=>` alone gives the comparisons.
using System;

interface IA
{
	int Ar { get; }
	int Two => Ar * 2;
	int W { get; set; }
	int this[int i] { get; set; }
	String Nm { get; }
}
interface IC : IA { int Three { get { return Ar * 3; } } }

class Ca : IC
{
	public int mA = 4;
	public virtual int Ar { get { return mA; } }
	public int W { get { return mA; } set { mA = value; } }
	public int this[int i] { get { return mA * i; } set { mA = value * i; } }
	public String Nm => "ca";
}
class Cb : Ca { public override int Ar => 100; }
class Cx : IA
{
	public int IA.Ar => 1;
	public int Ar => 2;
	public int W { get; set; }
	public int this[int i] { get { return i; } set { } }
	public String Nm => "cx";
}
struct Sx : IA
{
	public int v;
	public int Ar { get { return v; } }
	public int W { get { return v; } set mut { v = value; } }
	public int this[int i] { get { return i + v; } set mut { v = i + value; } }
	public String Nm => "sx";
}
struct Ord
{
	public int a;
	public this(int x) { a = x; }
	public static int operator <=>(Ord x, Ord y) => x.a <=> y.a;
}

class Program
{
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }

	static int32 Main()
	{
		IC a = scope Ca();
		T("read", a.Ar == 4 && a.Two == 8 && a.Three == 12 && a.Nm == "ca");
		a.W = 7;
		T("write", a.Ar == 7 && a[3] == 21);
		a.W += 3;
		a.W++;
		T("compound", a.Ar == 11);
		a[2] = 5;
		a[1] += 1;
		T("indexer", a.Ar == 11);
		a = scope Cb();
		T("override", a.Ar == 100 && a.Two == 200 && a.Three == 300);
		IA x = scope Cx();
		T("explicit", x.Ar == 1 && x.Two == 2);
		x = Sx() { v = 6 };
		x.W = 9;
		T("boxed struct", x.Ar == 9 && x[1] == 10 && x.Nm == "sx");
		Ord s = .(3);
		T("<=>", s > Ord(1) && s >= .(3) && !(s < .(3)) && s <= .(4) && s == .(3) && s != .(4));
		return sBad;
	}
}
