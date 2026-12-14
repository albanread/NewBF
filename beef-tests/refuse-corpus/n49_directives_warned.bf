// N49: directives that upstream warns of.
#warning Look at this again // warn: Look at this again
#if NO
#warning nor at this
#endif
class Program
{
	public static int32 Main()
	{
#if DEBUG
#warning a debug build // warn: a debug build
#endif
		return 0;
	}
}
#if true
#if DEBUG // warn: this `#if` has no `#endif`
