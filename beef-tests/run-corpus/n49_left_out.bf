// expect: 7
// N49: what is left out need not be Beef.
using System;
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if NO
		It's "not a string, and ) } } is nothing that closes: §
	#if DEBUG
		r = 100;
	#else
		r = 200;
	#endif
	#error never
	#something else
#elif DEBUG
		r += 1;
	#if NO
		r = 300;
	#elif NO
		#if DEBUG
		r = 400;
		#endif
	#else
		#if DEBUG
		r += 2;
		#endif
	#endif
#else
		r = 500; }}}
#endif
#region A region (is nothing)
		r += 4;
#endregion
		return r;
	}
}
