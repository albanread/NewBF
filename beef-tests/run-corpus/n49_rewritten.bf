// expect: 70
// N49: what the compiler writes anew and reads again: an iterator, a lambda, a
// type in a generic one, a tuple, a mixin, a method in a method, a type with a
// corlib name.
using System; using System.Collections;
class Stopwatch
{
#if DEBUG
	public int mTime = 5;
#else
	public int mTime = 500;
#endif
}
class Box<T>
{
	public struct Cursor
	{
		public T mAt;
#if NO
		public Nothing mNone;
#endif
	}
}
class Program
{
	static List<int> Some()
	{
#if DEBUG
		yield return 1;
#else
		yield return 1000;
#endif
		for (int i < 3)
		{
#if !NO
			yield return i * 2;
#endif
		}
	}

	static mixin Twice(int a)
	{
#if DEBUG
		a * 2
#else
		a * 2000
#endif
	}

	static (int, int) Pair()
	{
#if NO
		return (0, 0, 0);
#else
		return (3, 4);
#endif
	}

	public static int32 Main()
	{
		int sum = 0;
		let all = Some();
		for (let v in all) sum += v; // 7
		delete all;
		delegate int(int) f = scope (n) =>
			{
#if DEBUG
				return n + 1;
#else
				return n + 1000;
#endif
			};
		sum += f(9); // 17
		Box<int>.Cursor c = .();
		c.mAt = Twice!(4); // 8
		sum += c.mAt; // 25
		let (a, b) = Pair();
		sum += a * b; // 37
		int Inner(int n)
		{
#if NO
			return 0;
#endif
			return n * 4;
		}
		sum += Inner(7); // 65
		return (int32)(sum + scope Stopwatch().mTime); // 70
	}
}
