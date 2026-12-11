// expect: 0
// N16: a block's local functions are in scope from its start. One may call a
// sibling declared after it (mutual recursion too); a nested local function
// captures locals of the method around its parent; shadowing is respected.
class Program {
	static int32 Forward() {
		int a = 1; int b = 2; int c = 3;
		void FuncA() { a += 100; FuncB(); b += 200; }
		void FuncB() { c += 300; }
		FuncA();
		int32 bad = 0;
		if (a != 101) { bad += 1; }
		if (b != 202) { bad += 1; }
		if (c != 303) { bad += 1; }
		return bad;
	}
	static int32 Nested() {
		int a = 1;
		void FuncA() { void FuncB() { a += 100; } FuncB(); }
		FuncA();
		return a == 101 ? 0 : 1;
	}
	static int32 SiblingShadow() {
		int a = 1;
		void FuncA() { a += 100; }
		void FuncB() { int a = 2; FuncA(); }
		FuncB();
		return a == 101 ? 0 : 1;
	}
	static int32 InnerShadow() {
		int a = 1;
		void FuncA() { a += 100; int a = 2; void FuncB() { a += 1000; } FuncB(); }
		FuncA();
		return a == 101 ? 0 : 1;
	}
	static int32 Mutual() {
		int calls = 0;
		bool IsEven(int n) { calls++; if (n == 0) { return true; } return IsOdd(n - 1); }
		bool IsOdd(int n) { calls++; if (n == 0) { return false; } return IsEven(n - 1); }
		int32 bad = 0;
		if (!IsEven(10)) { bad += 1; }
		if (IsOdd(4)) { bad += 1; }
		if (calls != 16) { bad += 1; }
		return bad;
	}
	static int32 InLoop() {
		int total = 0;
		for (int i = 0; i < 4; i++) {
			int Twice() { return Once() * 2; }
			int Once() { return i; }
			total += Twice();
		}
		return total == 12 ? 0 : 1;
	}
	public static int32 Main() {
		return Forward() + Nested() * 2 + SiblingShadow() * 4 + InnerShadow() * 8 + Mutual() * 16 + InLoop() * 32;
	}
}
