class Shape
{
	public int32 mId;
	public static bool operator==(Shape a, Shape b) => a.mId == b.mId;
}

struct Cell
{
	public int32 mA;
}

interface ISized
{
	int32 Size();
}
