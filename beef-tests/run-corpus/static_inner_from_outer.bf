// expect: 58
// N7: a nested type's static named from inside the enclosing type
// (`Inner.sI`, `Inner.Get()`), and from a sibling nested type.
class A {
	public class Inner {
		public static int32 sI = 5;
		public static int32 Get() { return sI * 2; }
	}
	public class Other {
		public static int32 Peek() { return Inner.sI; }
	}
	public static int32 Run() {
		Inner.sI += 1;                 // 6
		return Inner.sI * 3 + Inner.Get() + Other.Peek();  // 18 + 12 + 6 = 36
	}
}
class Program {
	public static int32 Main() {
		int32 r = A.Run();             // 36
		r += A.Inner.sI * 3 + 4;       // 18 + 4 → 58
		return r;
	}
}
