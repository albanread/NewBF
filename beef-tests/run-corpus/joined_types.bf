// expect: 42
// N41: the type two arms meet in (a text and a StringView, `a ?? new .(…)`), and a typealias as a generic method's type argument.
using System;
using System.Collections;

struct Held<T> { public T mV; public T mW; }
typealias Pair = Held<int32>;
typealias Small = int16;

class Counter { public int mN; public this(int n) { mN = n; } }

class Program
{
	static int SizeOf<T>() => sizeof(T);
	static int SizeOf2<T>(T v) => sizeof(T);
	static Counter sKept ~ delete _;

	static Result<int> Half(int n)
	{
		if (n % 2 != 0) return .Err;
		return n / 2;
	}
	static int? Find(int n)
	{
		if (n < 0) return null;
		return n;
	}

	public static int32 Main()
	{
		int bad = 0;
		StringView s = "ab";
		StringView t = s.IsEmpty ? "" : s;
		StringView u = !s.IsEmpty ? s : "q";
		if (t != "ab" || u != "ab" || (s.Length > 5 ? s : "long") != "long") bad++;
		String own = scope .("own");
		if ((s.IsEmpty ? s : own) != "own") bad++;

		String a = null;
		a = a ?? scope .("x");
		if (a != "x") bad++;
		sKept = sKept ?? new .(3);
		sKept = sKept ?? new .(4);
		if (sKept.mN != 3) bad++;

		if (SizeOf<Pair>() != 8 || SizeOf<Small>() != 2 || SizeOf2<Small>(1) != 2 || SizeOf2<Pair>(default) != 8) bad++;

		List<String> names = scope .() { "ant", "cat", "eel" };
		delegate int(String, StringView) compare = scope (x, y) => StringView(x).CompareTo(y);
		if (names.BinarySearchAlt(StringView("cat"), compare) != 1 || names.BinarySearchAlt(StringView("dog"), compare) != ~2) bad++;
		// A Result or a nullable that a call gives is printed as itself.
		Console.WriteLine(Half(4));
		Console.WriteLine(Half(3));
		Console.WriteLine(Find(-1));
		String o = scope .();
		o.Append(Half(6));
		if (o != "Ok(3)") { Console.WriteLine(o); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
