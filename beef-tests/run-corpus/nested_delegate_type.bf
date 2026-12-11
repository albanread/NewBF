// expect: 0
// N14: a delegate type declared in a class, also a generic one
// (`ClassB<int8>.DelegateB`), as upstream Delegates.bf names it.
class Program {
	class ClassB<T> { public delegate int DelegateB(T val); }
	class ClassC { public delegate int DelegateC(int val); }
	public static int32 Main() {
		ClassC.DelegateC d1 = scope (val) => val + 1;
		if (d1(3) != 4) { return 1; }
		ClassB<int8>.DelegateB dlg2 = scope (val) => val + 123;
		if (dlg2(3) != 126) { return 2; }
		return 0;
	}
}
