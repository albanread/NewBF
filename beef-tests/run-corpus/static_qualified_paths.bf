// expect: 77
// N6: statics named through a path the qualified-static lookup missed:
// a generic monomorph's static through its instantiation (`Box<int32>.sCount`,
// and `Box<T>.sCount` inside the template), each monomorph its own global,
// and a nested type's static through the dotted path (`A.Inner.sI`).
class Box<T> {
	public static int32 sCount = 2;
	public static int32 Get() { return sCount; }
	public static int32 Get2() { return Box<T>.sCount; }
}
class A {
	public class Inner {
		public static int32 sI = 5;
	}
}
class Program {
	public static int32 Main() {
		Box<int32>.sCount = 3;                       // Box$i32 only
		int32 r = Box<int32>.Get() * 10 + Box<int32>.Get2();   // 33
		r += Box<int64>.sCount * 10;                 // 20 → 53 (its own global)
		A.Inner.sI += 1;
		r += A.Inner.sI * 4;                         // 24 → 77
		return r;
	}
}
