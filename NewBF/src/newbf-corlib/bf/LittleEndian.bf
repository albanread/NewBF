// NewBF corlib: System.LittleEndian (N46), ported from upstream Beef
// (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC).
namespace System
{
	class LittleEndian
	{
		public static void Write(void* ptr, uint32 val)
		{
			*((uint32*)ptr) = val;
		}
	}
}
