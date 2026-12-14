extension Shape
{
	public int32 mExtra;
	public int32 Scale(int32 by) => by * 2;
	public static int32 Pick<T>(T v) => 2;
	public mixin Twice(int32 v) { v * 3 } // refuse: the mixin `Twice` of `Shape` is declared by another project too
	public int32 OnlyRight() => 3;
}

extension Cell
{
	public static Cell operator+(Cell a, Cell b) => b; // refuse: `operator+` of `Cell` is declared by another project too
}

extension Shape
{
	public int32 Size() => 2;
}

class Helper // refuse: by another project
{
}

class RightUse
{
	// Left is not a project that this one depends on.
	public static int32 Run(Cell a, Cell b) => (a + b).mA;
}

extension Cell
{
	public this(int32 a) { mA = a * 2; }
}
