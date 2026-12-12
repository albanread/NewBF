// NewBF corlib: the arguments of a format that a caller already has as objects
// (N38). In a file of its own since few programs need it and taking the values
// out of their boxes costs every one of them.
class FormatObjects {
	/// N35: `AppendF(fmt, params args)` with the caller's own `Span<Object>` or
	/// `Object[]`: each as the argument it was before it was boxed.
	public static void Fill(Object* objs, int n, FormatArg* args) {
		for (int i = 0; i < n; i++) { args[i] = Arg(objs[i]); }
	}

	static FormatArg Number(int32 kind, int32 bits, int64 v) {
		FormatArg a = default;
		a.mKind = kind;
		a.mBits = bits;
		a.mInt = v;
		return a;
	}

	static FormatArg Arg(Object o) {
		FormatArg a = default;
		a.mKind = 5;
		if (o == null) { return a; }
		if (o is String) { a.mStr = (String)o; return a; }
		if (o is int32) { return Number(0, 32, (int32)o); }
		if (o is int) { return Number(0, 64, (int)o); }
		if (o is int64) { return Number(0, 64, (int64)o); }
		if (o is uint32) { return Number(1, 32, (uint32)o); }
		if (o is uint) { return Number(1, 64, (int64)(uint)o); }
		if (o is uint64) { return Number(1, 64, (int64)(uint64)o); }
		if (o is int16) { return Number(0, 16, (int16)o); }
		if (o is float) { a.mKind = 2; a.mBits = 32; a.mFloat = (float)o; return a; }
		if (o is double) { a.mKind = 2; a.mBits = 64; a.mFloat = (double)o; return a; }
		a.mStr = new String();
		a.mOwned = true;
		o.ToString(a.mStr);
		return a;
	}
}
