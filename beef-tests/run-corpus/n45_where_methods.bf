// expect: 42
// N45: a method of a generic type that asks an interface of the type's `T`
// is there for the types that have it; what an array of a fixed size gives
// its type and its length to; and overloads that differ in what they ask.
using System;

struct Handle : IDisposable
{
	public int mClosed;
	public void Dispose() mut { mClosed++; }
}

class File : IDisposable
{
	public static int sClosed = 0;
	public void Dispose() { sClosed++; }
}

class LogFile : File { }

struct Closer<T>
{
	public int mCount;

	static void Close(IDisposable item) { item.Dispose(); }

	public static void Both(mut T item) where T : IDisposable
	{
		item.Dispose();
		Close(item);
	}

	public int Counted() where T : IDisposable => mCount + 1;
	public int Plain() => mCount;
	public static int OfClass(T item) where T : class => 2;
}

enum Level { case Low, High; }

class Program
{
	static float Sum<N>(float[N] values) where N : const int
	{
		float total = 0;
		for (int i < values.Count)
			total += values[i];
		return total + N;
	}
	static int Longer<T, N>(T[N] values) where N : const int => N + 1;

	static int Sort<T>(T v) where T : var => 1;
	static int Sort<T>(T v) where T : struct => 2;
	static int Sort<T>(T v) where T : enum => 3;
	static int Sort<T>(T v) where T : interface => 4;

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
		Handle h = .();
		Closer<Handle>.Both(mut h);
		Check(h.mClosed == 1, 1); // (The second is of a copy.)
		let file = scope LogFile();
		Closer<LogFile>.Both(file);
		Check(File.sClosed == 2 && Closer<LogFile>.OfClass(file) == 2, 2);
		Closer<Handle> c = .();
		c.mCount = 4;
		Check(c.Counted() == 5 && c.Plain() == 4, 3);
		Closer<int> n = .();
		Check(n.Plain() == 0, 4);

		float[3] three = .(1, 2, 3);
		Check(Sum(three) == 9, 5);
		Level[2] levels = .(.Low, .High);
		Check(Longer(levels) == 3 && Longer(three) == 4, 6);

		IDisposable any = file;
		Check(Sort("") == 1 && Sort(1.5f) == 2 && Sort(Level.High) == 3 && Sort(any) == 4, 7);

		Console.WriteLine("methods with a where: good");
		return 42;
	}
}
