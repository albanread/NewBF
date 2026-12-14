class Program
{
	public static int32 Main()
	{
		Shape s = scope .();
		s.mExtra = 1; // refuse: ambiguous
		Cell c = .(3); // refuse: ambiguous
		return s.Scale(2) // refuse: ambiguous
			+ s.OnlyRight() + c.mA;
	}
}
