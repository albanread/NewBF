// expect: 7
// N49: the corlib's own files have the target's names: where a file system
// takes `A` for `a`.
using System; using System.IO;
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if BF_PLATFORM_LINUX
		if (Environment.IsFileSystemCaseSensitive) r |= 1;
		if (!Path.Equals("a/B", "a/b")) r |= 2;
#elif BF_PLATFORM_MACOS || BF_PLATFORM_WINDOWS
		if (!Environment.IsFileSystemCaseSensitive) r |= 1;
		if (Path.Equals("a/B", "a/b")) r |= 2;
#endif
		if (Path.Equals("a/b", "a/b")) r |= 4;
		return r;
	}
}
