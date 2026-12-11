// expect: 0
// N16: generic local functions, with explicit (`FuncT<int8>()`) or inferred
// (`Pick(true, 3.5f, 1.0f)`) type arguments: one instance per type argument
// list, sharing the declaration's env (captures do not depend on `T`). A local
// function nested in a generic one captures the method's locals. A local
// function may be declared after the `return` that calls it. Overloads of a
// name are chosen by arity, then by exact argument types; a non-generic one
// wins over a generic one of the same arity unless type arguments are written.
class Program {
	static int32 Overloads() {
		int a = 8;
		int b = 90;
		int GetIt(Object val) { return 0; }
		int GetIt(int8 val) { return a + val; }
		int GetIt(int16 val) { return b + val; }
		int Size() { return b; }
		int Size<T>(T val) { return sizeof(T); }
		int32 bad = 0;
		if (GetIt((int8)100) != 108) { bad += 1; }
		if (GetIt((int16)100) != 190) { bad += 1; }
		if (Size() != 90) { bad += 1; }
		if (Size(2.0f) != 4) { bad += 1; }
		if (Size<int16>(3) != 2) { bad += 1; }
		return bad;
	}
	static int AfterReturn() {
		return Seven() + 1;
		int Seven() { return 7; }
	}
	public static int32 Main() {
		int a = 8;
		int b = 90;
		int FuncT<T>() {
			int GetIt() { return b; }
			return sizeof(T) * 1000 + GetIt() + a;
		}
		T Pick<T>(bool first, T x, T y) { return first ? x : y; }
		int32 bad = 0;
		if (FuncT<int8>() != 1098) { bad += 1; }
		if (FuncT<int16>() != 2098) { bad += 2; }
		if (Pick(true, 3.5f, 1.0f) != 3.5f) { bad += 4; }
		if (Pick<int32>(false, 1, 2) != 2) { bad += 8; }
		a = 10;
		if (FuncT<int32>() != 4100) { bad += 16; }
		if (AfterReturn() != 8) { bad += 32; }
		if (Overloads() != 0) { bad += 64; }
		return bad;
	}
}
