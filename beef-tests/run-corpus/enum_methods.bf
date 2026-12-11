// expect: 0
// N12: methods on a plain enum: instance (`this` is the value), `mut`
// (`this = (.)v` stores into the caller's variable), static; case values
// written `(.)'A'`.
using System;
enum Letter {
	case A = (.)'A';
	case B = (.)'B';
	case C;
	public void Set(int v) mut { this = (.)v; }
	public int Code() { return (int)this; }
	public Letter Next() { Letter l = this; l.Set((int)this + 1); return l; }
	public static Letter First() { return .A; }
}
class Holder {
	public Letter mL = .A;
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		Letter l = .A;
		if (l.Code() != 65) { bad += 1; }
		l.Set(66);
		if (l != .B) { bad += 2; }
		if (l.Next() != .C || l != .B) { bad += 4; }
		if (Letter.First() != .A || Letter.C.Code() != 67) { bad += 8; }
		Holder h = scope .();
		h.mL.Set(67);
		if (h.mL != .C) { bad += 16; }
		return bad;
	}
}
