// N49: directives that upstream refuses.
#else // refuse: `#else` without an `#if`
#elif A // refuse: `#elif` without an `#if`
#endif // refuse: `#endif` without an `#if`
#if A == 1 // refuse: cannot be read as a condition
#endif
#if // refuse: has to have a condition after it
#endif
#if (A // refuse: cannot be read as a condition
#endif
#ifdef A // refuse: no directive `#ifdef`
#define // refuse: has to have a name after it
#define A 1 // refuse: takes one name
#error This is not ready // refuse: This is not ready
#if NO
#error nor is this
#frobnicate
#endif
class Program
{
	public static int32 Main()
	{
		int a = 0; #region x // refuse: the first on its line
#endregion
#if true
#endif A // refuse: nothing comes after `#endif`
		return 0;
	}
}
