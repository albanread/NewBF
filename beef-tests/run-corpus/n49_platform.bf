// expect: 11
// N49: it is made for one platform (1) and one machine (10), whichever.
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if BF_PLATFORM_WINDOWS
		r += 1;
#endif
#if BF_PLATFORM_LINUX
		r += 1;
#endif
#if BF_PLATFORM_MACOS
		r += 1;
#endif
#if BF_PLATFORM_IOS || BF_PLATFORM_ANDROID || BF_PLATFORM_WASM || BF_PLATFORM_NONE
		r += 5;
#endif
#if BF_MACHINE_X64
		r += 10;
#endif
#if BF_MACHINE_AARCH64
		r += 10;
#endif
#if BF_MACHINE_X86 || BF_MACHINE_ARM || BF_MACHINE_WASM32 || BF_MACHINE_WASM64
		r += 50;
#endif
		return r;
	}
}
