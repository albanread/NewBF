// expect: 63
// N49: what a file defines and takes away, also of the names that it is given.
#define MINE
#define RELEASE
#undef DEBUG
#undef BF_64_BIT
#if NOBODY
#define NOT_THIS
#endif
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if MINE
		r |= 1;
#endif
#if RELEASE
		r |= 2;
#endif
#if !DEBUG
		r |= 4;
#endif
#if !BF_64_BIT
		r |= 8;
#endif
#if !NOT_THIS && !mine
		r |= 16;
#endif
#undef MINE
#if MINE
		r = 100;
#endif
#define MINE // again
#if MINE
		r |= 32;
#endif
		return r;
	}
}
