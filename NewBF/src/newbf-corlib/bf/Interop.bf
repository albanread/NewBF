// NewBF corlib — System.Interop's C type aliases (N27), as upstream's
// BeefLibs corlib Interop.bf (MIT, Copyright (c) 2019 BeefyTech LLC) names
// them for a 64-bit POSIX target (`c_long` is 64 bits, `c_wchar` 32).
namespace System.Interop
{
	typealias c_bool = bool;
	typealias c_short = int16;
	typealias c_ushort = uint16;
	typealias c_int = int32;
	typealias c_uint = uint32;
	typealias c_longlong = int64;
	typealias c_ulonglong = uint64;
	typealias c_intptr = int;
	typealias c_uintptr = uint;
	typealias c_size = uint;
	typealias c_char = char8;
	typealias c_uchar = uint8;
	typealias c_wchar = char32;
	typealias c_long = int64;
	typealias c_ulong = uint64;
}
