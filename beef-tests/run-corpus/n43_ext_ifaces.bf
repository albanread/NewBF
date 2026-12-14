// expect: 42
// N43: an interface that an extension of a generic type gives it, of a class,
// a struct and the library's List; `T.Parse` of `IParseable<T>`; ICollection;
// HashCode; the console's colours.
using System;
using System.Collections;

interface ICount { int Total(); }
interface IFirst<T> { T First(); void Put(T v); }

class Shelf<T> { public List<T> mAll = new .() ~ delete _; public void Put(T v) { mAll.Add(v); } }
extension Shelf<T> : ICount, IFirst<T> { public int Total() => mAll.Count; public T First() => mAll[0]; }
struct Pair<T> { public T mA; public T mB; public void Put(T v) { } }
extension Pair<T> : IFirst<T> { public T First() => mB; }
extension List<T> : ICount { public int Total() => Count * 10; }

struct Temp : IParseable<Temp>
{
	public int mDeg;
	public static Result<Temp> Parse(StringView s)
	{
		if (!s.EndsWith('C')) return .Err;
		return .Ok(.() { mDeg = int.Parse(s.Substring(0, s.Length - 1)).Value });
	}
}

struct Spot : IHashable, IEquatable<Spot>
{
	public int mX, mY;
	public bool Equals(Spot o) => mX == o.mX && mY == o.mY;
	public int GetHashCode() => HashCode.Mix(HashCode.Generate(mX), mY);
}

class Program
{
	static int Ask(ICount c) => c.Total();
	static int AskT<T>(T c) where T : ICount => c.Total();
	static T Head<T>(IFirst<T> f) { f.Put(default); return f.First(); }
	static T HeadT<T, F>(F f) where F : IFirst<T> => f.First();
	static T Read<T>(StringView s, T other) where T : IParseable<T>
	{
		if (T.Parse(s) case .Ok(let v)) return v;
		return other;
	}
	static int Why<T>(StringView s) where T : IParseable<T, ParseError>
	{
		switch (T.Parse(s))
		{
		case .Ok: return 0;
		case .Err(let e): return e == .NoValue ? 1 : 2;
		}
	}
	static void AddTwice<T>(ICollection<T> c, T v) { c.Add(v); c.Add(v); c.Remove(v); }

	static int Main()
	{
		let shelf = scope Shelf<StringView>();
		shelf.Put("top");
		if (Ask(shelf) != 1 || AskT(shelf) != 1 || Head<StringView>(shelf) != "top" || shelf.Total() != 2) return 1;
		if (HeadT<StringView, Shelf<StringView>>(shelf) != "top" || !(shelf is ICount)) return 2;
		let pair = Pair<int>() { mA = 1, mB = 5 };
		if (HeadT<int, Pair<int>>(pair) != 5 || Head<int>(pair) != 5) return 3;
		let l = scope List<float>() { 1, 2 };
		if (Ask(l) != 20) return 4;

		if (Read("12", 3) != 12 || Read("x", 3) != 3 || Read("1.5", 0f) != 1.5f || !Read("true", false)) return 5;
		if (Read<uint8>("300", 9) != 9 || Read<Temp>("21C", default).mDeg != 21 || Read<Temp>("21", default).mDeg != 0) return 6;
		if (Why<int>("") != 1 || Why<int8>("q") != 2 || Why<int32>("8") != 0) return 7;

		AddTwice<float>(l, 4);
		ICollection<float> c = l;
		if (c.Count != 3 || !c.Contains(4) || c.Contains(9)) return 8;
		c.Clear();
		if (l.Count != 0) return 9;

		let seen = scope HashSet<Spot>();
		seen.Add(.() { mX = 1, mY = 2 });
		if (!seen.Contains(.() { mX = 1, mY = 2 }) || seen.Contains(.() { mX = 2, mY = 1 })) return 10;

		Console.ForegroundColor = .Red;
		Console.BackgroundColor = .DarkBlue;
		if (Console.ForegroundColor != .Red || ConsoleColor.Cyan.AnsiCode != 96) return 11;
		Console.ResetColor();
		return 42;
	}
}
