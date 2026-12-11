// expect: 0
// N8: a bare `.Case` of an int-backed enum resolves against the known target
// enum — the return type, the other `==` / `!=` operand (a local, a call's
// declared return type), a declared local — before the unique-name search.
// `Fe` shares its case names with corlib's `FileError`, so only the target
// can decide. Returns a bit per failed check.
enum Fe {
	case NotFound;
	case AccessDenied;
	case Unknown;
}
enum Color { Red, Green, Blue }
class Program {
	static Fe ErrOf(int32 c) {
		if (c == 1) { return .NotFound; }
		if (c == 2) { return .AccessDenied; }
		return .Unknown;
	}
	static Color Pick(int32 c) {
		if (c == 1) { return .Green; }
		return .Blue;
	}
	static Result<bool, Fe> Op(int32 c) {
		if (c == 0) { return .Ok(true); }
		return .Err(ErrOf(c));
	}
	public static int32 Main() {
		int32 bad = 0;
		if (ErrOf(1) != Fe.NotFound) { bad += 1; }
		if (ErrOf(2) != .AccessDenied) { bad += 2; }
		Fe e = ErrOf(3);
		if (!(e == .Unknown)) { bad += 4; }
		if (Pick(1) != .Green) { bad += 8; }
		Color c = .Blue;
		if (c != Pick(0)) { bad += 16; }
		switch (Op(1)) {
		case .Ok: bad += 32;
		case .Err(let x): if (x != Fe.NotFound) { bad += 64; }
		}
		Fe f = .AccessDenied;
		f = .Unknown;
		if (f != .Unknown) { bad += 128; }
		return bad;
	}
}
