// expect: 42
// A value taken out of a case in a method of a generic enum keeps what its
// type is called: an enum is shown by its name and a character as one. Where
// one program uses the enum with several types, each is shown as its own.
using System;

enum Odd { A, B, C }
enum Shape { case Dot; case Box(int w); }

enum Res<T, E>
{
	case Ok(T v);
	case Err(E e);
	case Both(T v, char8 sep, E e);

	public void Put(String s)
	{
		if (this case .Err(var e)) { s.AppendF("{}", e); e.ToString(s); }
		switch (this)
		{
		case .Ok(let v): s.AppendF("{}", v);
		case .Err(let e): s.AppendF("={}", e);
		case .Both(let v, let sep, let e): s.AppendF("{}{}{}", v, sep, e);
		}
		s.Append(' ');
	}
}

class Program
{
	public static int32 Main()
	{
		String s = scope .();
		Res<int, Odd>.Err(.C).Put(s);
		Res<int, Odd>.Both(5, ':', .B).Put(s);
		Res<int, char8>.Err('x').Put(s);
		Res<char8, Odd>.Ok('y').Put(s);
		Res<int, Shape>.Err(.Box(3)).Put(s);
		Res<int, int>.Err(7).Put(s);
		Res<int, int32>.Err(8).Put(s);
		Res<int, uint8>.Err(200).Put(s);
		Res<int, bool>.Err(true).Put(s);
		if (s != "CC=C 5:B xx=x y Box(3)Box(3)=Box(3) 77=7 88=8 200200=200 TrueTrue=True ")
		{
			Console.WriteLine(s);
			return 1;
		}
		return 42;
	}
}
