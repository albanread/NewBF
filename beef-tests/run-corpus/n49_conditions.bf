// expect: 127
// N49: `!` before `&&` before `||`, parentheses, comments, a line that goes on.
#define A
#define B
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if A || NO && NO
		r |= 1;
#endif
#if (A || NO) && NO
		r = 1000;
#elif !(A && NO)
		r |= 2;
#endif
#if !!A && !NO
		r |= 4;
#endif
#if A /* not B */ && B // and no more
		r |= 8;
#endif
	#  if true && !false
		r |= 16;
	#  endif
#if A && \
	NO
		r = 2000;
#else
		r |= 32;
#endif
#if NO
		r = 1;
#elif A
		r |= 64;
#elif B
		r = 2;
#else
		r = 3;
#endif
		return r;
	}
}
