// expect: 0
// N26: Result<T, E> converts from T (`return value;`) and to T, as upstream's
// does; a user type named like a type parameter (`E`, `T`) does not leak into
// the template's own signatures.
class Program {
	struct E { public int32 mX; }
	class T { public int32 mY = 4; }

	static Result<int32, E> Half(int32 n) {
		if (n % 2 != 0) {
			E e = default;
			e.mX = n;
			return .Err(e);
		}
		return n / 2;
	}

	static String sName = new String("named") ~ delete _;

	static Result<String, int32> Name(bool ok) {
		if (!ok) { return .Err(7); }
		return sName;
	}

	public static int32 Main() {
		int32 bad = 0;
		int32 h = Half(10);
		if (h != 5) { bad |= 1; }
		switch (Half(3)) {
		case .Ok: bad |= 2;
		case .Err(let e): if (e.mX != 3) { bad |= 4; }
		}
		if (Half(8).Value != 4) { bad |= 8; }
		Result<int32, E> r = 21;
		if (r case .Ok(let v)) { if (v != 21) { bad |= 16; } } else { bad |= 32; }
		String s = Name(true);
		if (s != "named") { bad |= 64; }
		if (!(Name(false) case .Err(7))) { bad |= 128; }
		let t = scope T();
		if (t.mY != 4) { bad |= 256; }
		E e2 = default;
		if (e2.mX != 0) { bad |= 512; }
		return bad;
	}
}
