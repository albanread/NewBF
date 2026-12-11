// expect: 0
// N20: `[Union]` structs share one offset for their own fields; a union over
// a union base starts after the base (upstream's Unions.bf: sizeof 6,
// alignof 4). `sizeof` leaves out tail padding, `strideof` keeps it.
class Program {
	[Union] struct UB { public int32 mInt32; public float mFloat; }
	[Union] struct UC { public int32 mInt32 = 0; public float mFloat; public this() { } }
	[Union] struct UD : UC { public int16 mInt16; }
	struct Pad { public int32 mA; public int8 mB; }
	struct OverUnion : UC { public int8 mC; }
	public static int32 Main() {
		int bad = 0;
		UB ub = .();
		ub.mInt32 = 123;
		*((float*)&ub.mInt32) = 1.25f;
		if (ub.mFloat != 1.25f || sizeof(UB) != 4) { bad |= 1; }
		UD ud = .();
		ud.mInt32 = 123;
		ud.mInt16 = 234;
		if (sizeof(UD) != 6 || alignof(UD) != 4 || strideof(UD) != 8) { bad |= 2; }
		if (((int16*)&ud)[2] != 234 || ud.mInt32 != 123) { bad |= 4; }
		if (sizeof(Pad) != 5 || strideof(Pad) != 8 || alignof(Pad) != 4) { bad |= 8; }
		OverUnion ou = .();
		ou.mC = 9;
		if (sizeof(OverUnion) != 5 || ((int8*)&ou)[4] != 9) { bad |= 16; }
		UD[2] arr = default;
		arr[1].mInt16 = 7;
		if (((int16*)&arr)[6] != 7) { bad |= 32; }
		return (int32)bad;
	}
}
