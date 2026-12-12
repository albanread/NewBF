// expect: 0
// N35: an integer literal takes the smallest of the overloads it fits; a typed
// constant or a cast takes its own type.
class Program
{
	static int F(int a) { return 3; }
	static int F(int32 a) { return 2; }
	static int F(int16 a) { return 1; }
	public static int32 Main()
	{
		const int i = 1;
		int r = F(-43) * 1000 + F((int32)-43) * 100 + F(i) * 10 + F(43);
		return (.)(r - 1231);
	}
}
