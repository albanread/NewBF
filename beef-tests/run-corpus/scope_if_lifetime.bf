// expect: 0
// N25: a `scope` object allocated in an `if` condition is destroyed at the
// end of the `if` statement, as upstream (Scopes.bf TestIf). It lived to the
// end of the enclosing block, so its destructor ran late.
class ClassA {
	public static int sAllocCount;
	public this() { sAllocCount++; }
	public ~this() { sAllocCount--; }
}

class ClassB {
	public static int sAllocCount;
	public this() { sAllocCount++; }
	public ~this() { sAllocCount--; }
}

class Program {
	static bool CheckTrue(Object o) { return true; }
	static bool CheckFalse(Object o) { return false; }

	public static int32 Main() {
		int32 bad = 0;
		{
			if (CheckTrue(scope ClassA()) || CheckTrue(scope ClassB())) {
				if (ClassA.sAllocCount != 1 || ClassB.sAllocCount != 0) bad |= 1;
			}
			if (ClassA.sAllocCount != 0 || ClassB.sAllocCount != 0) bad |= 2;
		}
		{
			if (CheckFalse(scope ClassA()) || CheckTrue(scope ClassB())) {
				if (ClassA.sAllocCount != 1 || ClassB.sAllocCount != 1) bad |= 4;
			}
			if (ClassA.sAllocCount != 0 || ClassB.sAllocCount != 0) bad |= 8;
		}
		{
			if (CheckFalse(scope ClassA())) {
				bad |= 16;
			} else if (CheckTrue(scope ClassB())) {
				if (ClassA.sAllocCount != 1 || ClassB.sAllocCount != 1) bad |= 32;
			}
			if (ClassA.sAllocCount != 0 || ClassB.sAllocCount != 0) bad |= 64;
		}
		return bad;
	}
}
