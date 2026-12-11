// expect: 0
// N9: the payload binding of `case .Err(let e)` keeps the enum named in the
// scrutinee's type (`Result<int32, MyErr>`), so `e == .NotFound` resolves even
// though another enum also has a `NotFound`. `.Err(.Other)` stores the case
// (before N9 the nested bare case was stored as `undef`).
using System;
enum MyErr { NotFound, Other, Gone }
enum Side { NotFound, Left }
class Program {
	static Result<int32, MyErr> Get(int32 k) {
		if (k == 0) return .Err(.Other);
		if (k == 1) return .Err(MyErr.NotFound);
		if (k == 2) return .Err(.Gone);
		return .Ok(k);
	}
	public static int32 Main() {
		int32 bad = 0;
		switch (Get(1)) {
		case .Ok: bad += 1;
		case .Err(let e): if (e != .NotFound) bad += 2;
		}
		if (Get(0) case .Err(let e2)) { if (e2 == .NotFound || e2 != .Other) bad += 4; } else bad += 8;
		Result<int32, MyErr> r = Get(2);
		if (r case .Err(let e3)) { if (e3 != .Gone) bad += 16; } else bad += 32;
		var v = Get(1);
		switch (v) {
		case .Err(let e4) when e4 == .NotFound: bad += 0;
		default: bad += 64;
		}
		Side s = .NotFound;
		if (s != .NotFound) bad += 128;
		return bad;
	}
}
