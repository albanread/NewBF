// expect: 42
// N45: which overload is meant where a generic method passes its `T` on, or
// where one wants a constant. (Each took the first that would do.)
using System;
using System.Collections;

enum Color { case Red, Green; }

class Animal { }
class Dog : Animal { }

struct Pair { public int mA; }

class Show
{
	public int mTimes = 3;
	public int One<T>(T v) => 1;
	public int One(int v) => v * mTimes;
	public int One(String v) => v.Length * mTimes;
}

class Program
{
	static int Kind<T>(T v) => 1;
	static int Kind(int v) => 2;
	static int Kind(String v) => 3;
	static int Kind(Color v) => 4;
	static int Kind(Animal v) => 5;
	static int Kind(Pair v) => 6 + v.mA;
	static int KindOf<T>(T v) => Kind(v);

	static int Two<A, B>(A a, B b) => 1;
	static int Two(int a, int b) => 2;
	static int Two(String a, int b) => 3;
	static int TwoOf<A, B>(A a, B b) => Two(a, b);

	static int OneOf<T>(Show s, T v) => s.One(v);

	static int Size<T>(T v, int n) => 1;
	static int Size<T, N>(T v, N n) where N : const int => 10 + N;
	static int Size<T>(List<T> v, int n) => 3;
	static int Size<T, N>(List<T> v, N n) where N : const int => 20 + N;

	static int Twice<N>(N n) where N : const int => Half(N) * 4;
	static int Half<N>(N n) where N : const int => N / 2;

	static void Check(bool ok, int n)
	{
		if (!ok)
		{
			Console.WriteLine("wrong: {}", n);
			System.Environment.Exit(n);
		}
	}

	static int Main()
	{
		// Beside an overload for any `T`, the one for what `T` is.
		Check(KindOf(1.5f) == 1, 1);
		Check(KindOf(7) == 2, 2);
		Check(KindOf("abc") == 3, 3);
		Check(KindOf(Color.Green) == 4, 4);
		Check(KindOf(scope Animal()) == 5, 5);
		Check(KindOf(scope Dog()) == 1, 6);
		Pair p = .();
		p.mA = 2;
		Check(KindOf(p) == 8, 7);
		int32 narrow = 1;
		Check(KindOf(narrow) == 1, 8);

		Check(TwoOf("a", 1) == 3, 10);
		Check(TwoOf(1, 1) == 2, 11);
		Check(TwoOf("a", 'b') == 1, 12);

		let show = scope Show();
		Check(OneOf(show, 5) == 15 && OneOf(show, "ab") == 6 && OneOf(show, 2.0) == 1, 13);

		// A parameter that wants a constant.
		const int cN = 7;
		int n = 3;
		List<int> list = null;
		Check(Size("a", 5) == 15 && Size("a", cN) == 17 && Size("a", cN + 1) == 18, 14);
		Check(Size("a", n) == 1, 15);
		Check(Size(list, 5) == 25 && Size(list, n) == 3, 16);
		Check(Twice(6) == 12 && Twice(-6) == -12, 17);

		Console.WriteLine("the closer overload: good");
		return 42;
	}
}
