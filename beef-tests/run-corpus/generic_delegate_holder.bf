// expect: 32
// N35: a delegate kept in a generic struct's `T`, from a generic method.
using System;
struct H<T> where T : delegate int(int num)
{
	public T mVal;
	public void Set(T val) mut { mVal = val; }
	public int Use(int num) { return mVal(num); }
}
extension H<T> where T : Delegate { public new void Dispose() { delete mVal; } }
class Program {
	static int Use<T>(T val, int num) where T : delegate int(int num) { T copied = val; copied(num); return val(num); }
	static H<T> Bind<T>(T val) where T : delegate int(int num)
	{
		H<T> bind = .();
		bind.Set(val);
		return bind;
	}
	public static int32 Main() {
		int k = 5;
		int LFunc(int x) { k += x; return k; }
		var b = Bind(=> LFunc);
		delegate int(int num) dlg = scope => LFunc; var c = Bind(dlg); Use(=> LFunc, 1); Use(dlg, 2); return (.)(b.Use(3) + c.Use(4));
	}
}
