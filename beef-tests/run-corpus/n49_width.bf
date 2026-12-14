// expect: 31
// N49: what the names say of the machine and of the corlib is so.
using System;
class Program
{
	public static int32 Main()
	{
		int32 r = 0;
#if BF_64_BIT && !BF_32_BIT
		if (sizeof(int) == 8 && sizeof(void*) == 8) r |= 1;
#endif
#if BF_LITTLE_ENDIAN
		uint32 n = 0x01020304;
		if (*(uint8*)&n == 4) r |= 2;
#endif
#if BF_LARGE_STRINGS
		String s = scope String("abc");
		if (sizeof(decltype(s.Length)) == 8) r |= 4;
#endif
		// Not ours, and not said to be: see docs/GUIDE.md.
#if !BF_LARGE_COLLECTIONS && !BF_ALLOW_HOT_SWAPPING && !BF_ENABLE_REALTIME_LEAK_CHECK && !BF_DEBUG_ALLOC
		r |= 8;
#endif
#if !BF_ENABLE_OBJECT_DEBUG_FLAGS && !BF_RUNTIME_DISABLE && !BF_RUNTIME_REDUCED && !BF_REFLECT_MINIMAL && !BF_HAS_VDATA_EXTENDER
		r |= 16;
#endif
		return r;
	}
}
