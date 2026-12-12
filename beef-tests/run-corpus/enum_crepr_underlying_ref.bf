// expect: 42
// N27 (upstream Enums.bf:327): `ref c_int r = ref e.UnderlyingRef` is the
// enum's own storage; `e.ToString(str)` appends the case name (the number
// when no case has the value); System.Interop's C aliases and a [CRepr]
// enum's size; a namespace-level typealias.
using System;
using System.Interop;

typealias Count = int16;

class Program
{
	[CRepr]
	public enum EnumN { A, B, C, D = 4 }

	public static int32 Main()
	{
		EnumN value = .B;
		if (sizeof(EnumN) != sizeof(System.Interop.c_int)) return 1;
		if (sizeof(c_long) != 8 || sizeof(c_short) != 2) return 2;
		if (value.Underlying != 1) return 3;
		value = .B | .C;
		if (value.Underlying != 3) return 4;
		ref System.Interop.c_int valueRef = ref value.UnderlyingRef;
		valueRef = 2;
		if (value != .C) return 5;
		String str = scope String();
		value.ToString(str);
		if (str != "C") return 6;
		value = .B | .D;
		str.Clear();
		value.ToString(str);
		if (str != "5") return 7;
		Count n = 300;
		if (sizeof(Count) != 2 || n != 300) return 8;
		return 42;
	}
}
