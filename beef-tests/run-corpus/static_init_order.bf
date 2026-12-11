// expect: 321
// N6: static initializers across types run before Main, in declaration
// order: an outer type's before its nested type's, a struct's included.
// Inner's initializer pushes `A.sA - 1`, so the trail is 321 only if A's
// initializer ran first.
class Log {
	public static int32 sTrail = 0;
	public static int32 Push(int32 d) { sTrail = sTrail * 10 + d; return d; }
}
class A {
	public static int32 sA = Log.Push(3);
	public class Inner {
		public static int32 sI = Log.Push(A.sA - 1);
	}
}
struct S {
	public static int32 sS = Log.Push(1);
}
class Program {
	public static int32 Main() {
		if (S.sS != 1 || A.sA != 3) { return -1; }
		return Log.sTrail;
	}
}
