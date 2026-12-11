// expect: 42
// N4: Beef's bare-name order — locals and parameters first, then fields of
// `this` and its bases, then statics. A local or parameter named like a field
// shadows it; `this.name` still reaches the field. A base-class field written
// by bare name from a derived method is the same storage the base reads.
class Shape {
	protected int32 mSize = 0;
	public int32 Size() { return mSize; }
	protected static int32 sMade;
}
class Square : Shape {
	int32 mSide;
	public this(int32 mSide) {       // the parameter shadows the field
		this.mSide = mSide;
		mSize = mSide * mSide;       // the base field, by bare name
		sMade++;                     // the base static, by bare name
	}
	public int32 Grow(int32 by) {
		int32 mSide = by;            // a local shadows the field ...
		this.mSide += mSide;         // ... `this.` reaches it
		return mSide;                // the local
	}
	public int32 Side() { return mSide; }
	public static int32 Made() { return sMade; }
}
struct Pt {
	public int32 mX;
	public int32 mY;
	public int32 Sum() { return mX + mY; }
	public void Bump() mut { mX += 10; }
}
class Program {
	public static int32 Main() {
		Square s = new Square(3);    // mSize 9, sMade 1
		int32 r = s.Grow(2);         // 2, mSide 5
		r += s.Side();               // 7
		r += s.Size();               // 16
		Square t = new Square(1);    // sMade 2
		r += Square.Made();          // 18
		Pt p = .();
		p.mX = 1;
		p.mY = 3;
		p.Bump();                    // mX 11
		r += p.Sum();                // 18 + 14 = 32
		r += t.Size() * 10;          // 42
		delete s;
		delete t;
		return r;
	}
}
