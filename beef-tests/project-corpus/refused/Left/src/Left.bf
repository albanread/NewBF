extension Shape
{
	public int32 mExtra;
	public int32 Scale(int32 by) => by;
	public static int32 Pick<T>(T v) => 1;
	public mixin Twice(int32 v) { v * 2 }
}

extension Cell
{
	public static Cell operator+(Cell a, Cell b) => a;
}

extension Shape : ISized
{
	public int32 Size() => 1;
}

extension Cell
{
	public this(int32 a) { mA = a; }
}

class Helper
{
}
