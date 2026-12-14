// N43: a C function that takes `...`.
using System;

class Program
{
	[CLink] static extern int32 sprintf(char8* to, char8* format, ...);

	static int Main()
	{
		char8[50] b = .();
		sprintf(&b, "%d", 5); // refuse: `sprintf` takes `...`, which NewBF cannot call yet
		return 0;
	}
}
