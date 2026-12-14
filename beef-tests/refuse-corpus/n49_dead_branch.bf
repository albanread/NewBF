// N49: the branch that is compiled is checked, at its own lines; the others are not.
class Program
{
	public static int32 Main()
	{
#if DEBUG
		int a = "x"; // refuse: cannot convert
#else
		int a = Nothing();
#endif
#if BF_32_BIT
		String b = 1;
#elif BF_64_BIT
		return Missing(); // refuse: `Missing`
#endif
	}
}
