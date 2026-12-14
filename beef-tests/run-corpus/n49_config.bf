// expect: 11
// N49: a program that says nothing of it is a Debug build: 1 + 10.
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if DEBUG
		r += 1;
#endif
#if RELEASE
		r += 100;
#elif !PARANOID && !TEST && !BF_TEST_BUILD
		r += 10;
#else
		r += 1000;
#endif
		return r;
	}
}
