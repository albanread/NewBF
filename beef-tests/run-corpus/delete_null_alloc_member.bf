// expect: 0
// N36: `delete` of a null object (with a destructor), array or delegate does
// nothing; `scope Foo(1).mN` and `new Foo(1).Keep()` are members of the new
// object; `list[^1]`; a member named like its type.
using System;
using System.Collections;

class Node {
	public static int sGone;
	public int mN;
	public Node mNext;
	public this(int n, Node next = null) { mN = n; mNext = next; }
	public ~this() { sGone += mN; delete mNext; }
	public Node Keep() { return this; }
	public int Get(int by) { return mN * by; }
}

class Tank {
	public int mLitres = 3;
	public static int sCount = 4;
	public int Fill(int n) { mLitres += n; return mLitres; }
	public static int Nine() => 9;
}

class House {
	public Tank Tank { get; set; }
	public Tank Console;
	public int Go() {
		Tank = new Tank();
		defer delete Tank;
		Console = Tank;
		Tank.mLitres++;
		return Tank.Fill(1) + Tank.mLitres + Console.Fill(1) + Tank.sCount + Tank.Nine();
	}
}

class Program {
	static Node sNone;
	static int[] sArr;
	static delegate int() sDlg;

	public static int32 Main() {
		int32 bad = 0;
		delete sNone;
		delete sArr;
		delete sDlg;
		delete:null sNone;
		if (Node.sGone != 0) { bad |= 1; }
		{ Node n = scope Node(1, new Node(2)); if (n.mNext.mN != 2) { bad |= 2; } }
		if (Node.sGone != 3) { bad |= 4; }

		int a = scope Node(5).mN;
		int b = scope Node(5).Get(3) + scope Node(1, new Node(6)).mNext.mN;
		Node kept = new Node(7).Keep();
		if (a != 5 || b != 21 || kept.mN != 7) { bad |= 8; }
		delete kept;

		List<int> l = scope List<int>();
		l.Add(5); l.Add(6);
		l[^2] = 8;
		Span<int> sp = .(l.Ptr, 2);
		if (l[^1] != 6 || l[0] != 8 || sp[^2] != 8) { bad |= 16; }
		if (scope House().Go() != 5 + 5 + 6 + 4 + 9) { bad |= 32; }
		return bad;
	}
}
