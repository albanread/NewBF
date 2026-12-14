// expect: 77
using System;

extension Shape
{
	// Nearer than the one of Base, for this project alone.
	public new int32 Area() => 9;
	public int32 AppOnly() => Area() + mId;
}

class Program
{
	static int32 sWrong;

	static void Is(int32 got, int32 want, int32 line = Compiler.CallerLineNum)
	{
		if (got != want)
		{
			sWrong++;
			Console.WriteLine("line {}: {} is not {}", line, got, want);
		}
	}

	public static int32 Main()
	{
		Is(LeftUse.Run(), 23 + 46 + 1011 + 23 + 26 + 11 + 41 + 8 + 10000);
		Is(RightUse.Run(), 86 + 84 + 90 + 103 + 40 + 18 + 30000);
		Shape s = scope .();
		Is(s.Area(), 9);
		Is(s.AreaTwice(), 2);
		Is(s.AppOnly(), 14);
		// One object has the fields of both.
		Is((int32)typeof(Pair).InstanceSize, 12);
		Is(LeftUse.Plains(), 1111);
		Is(RightUse.Plains(), 2122);
		Is(RightUse.Asked(), 151);
		// What a generic method calls is what its project sees, and what the
		// projects of its type arguments see.
		Is(Calls.Ask(5), 100);
		Is(LeftUse.Ask((int32)5), 1);
		Is(LeftUse.Ask(1.5f), 100);
		Is(RightUse.Ask((int32)5), 2);
		Is(RightUse.Ask(1.5f), 2);
		RightOnly r = .();
		Is(Calls.Ask(r), 3);
		Is(LeftUse.Ask(r), 3);
		return sWrong == 0 ? 77 : sWrong;
	}
}
