// expect: 0
// N16: a mixin may declare a local function (declared where it is spliced,
// emitted once). A bare `MixA!()` in a method of the mixin's type names that
// type's fields (`mA` is `this.mA`), as in the mixin's own scope.
class Outer {
	public class ClassA {
		public int mA;
		public mixin MixA() {
			mA += 10;
			void LocalA() { mA += 20; }
		}
		public mixin MixB() {
			int LocalB() { mA += 100; return mA; }
			LocalB()
		}
		public void FuncA() { MixA!(); }
		public int FuncB() { return MixB!() + MixB!(); }
	}
}
class Program {
	public static int32 Main() {
		Outer.ClassA a = scope .();
		a.FuncA();
		if (a.mA != 10) { return 1; }
		if (a.FuncB() != 110 + 210) { return 2; }
		if (a.mA != 210) { return 3; }
		int32 n = 0;
		mixin Twice() { void Add() { n += 2; } Add(); Add(); }
		Twice!();
		return n == 4 ? 0 : 4;
	}
}
