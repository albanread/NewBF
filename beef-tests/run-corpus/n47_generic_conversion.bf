// expect: 9
// N47: a generic conversion operator: `Rc<T> operator implicit<T2>(Rc<T2> v)`.
using System;
struct Rc<T>
{
	public T x;
	public this(T a) { x = a; }
	public static Rc<T> operator implicit <T2>(Rc<T2> v) where T : operator implicit T2
	{
		return .((T)v.x);
	}
}
class Program
{
	public static Rc<int32> CR => .(3);
	static float G(Rc<float> r) => r.x;
	public static int32 Main()
	{
		Rc<float> c = CR;
		Rc<float> d; d = CR;
		return (int32)(c.x + d.x + G(CR));
	}
}
