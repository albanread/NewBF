// expect: 0
// N28: `x case .Ok(ref r)` stores only on a match; a payload the case does not
// set reads zero (`not case .Ok(var v)` on an `.Err`); an enum whose case
// value reads another case's `.Underlying` keeps upstream's int64 width.
using System;

class Program {
	[AllowDuplicates]
	enum Mask { Left = 1, LMask = (1u << ((Left.Underlying) - 1)), }
	[AllowDuplicates]
	enum Mask32 : uint32 { Left = 1, LMask = (1u << ((Left.Underlying) - 1)), }

	static Result<int> Get(bool ok) {
		if (ok) { return .Ok(7); }
		return .Err;
	}

	public static int32 Main() {
		int32 bad = 0;
		int r = 99;
		bool eq = Get(false) case .Ok(ref r);
		if (eq || r != 99) { bad |= 1; }
		eq = Get(true) case .Ok(ref r);
		if (!eq || r != 7) { bad |= 2; }

		if (Get(false) not case .Ok(var v)) {
		} else { bad |= 4; }
		if (v != 0) { bad |= 8; }

		if ((int)Mask.LMask != 1 || sizeof(Mask) != 8) { bad |= 16; }
		if ((int)Mask32.LMask != 1 || sizeof(Mask32) != 4) { bad |= 32; }
		return bad;
	}
}
