// expect: 0
// N16: local functions and lambdas in a method of a nested type are collected
// (they were not: a call failed to resolve, a lambda lowered as undef). A local
// function lowers in its method's type: it reads and writes fields through a
// captured `this`, and calls the type's methods.
class Outer {
	public class C {
		public int mA;
		public void Bump() {
			void LocalA() { mA += 20; Helper(); }
			LocalA();
		}
		void Helper() { mA += 1; }
		static int Twice(int x) => x * 2;
		public int UseStatic() {
			int LocalB() { return Twice(mA); }
			return LocalB();
		}
		public int Lambda() {
			function int(int) f = (x) => x + 1;
			return f(mA);
		}
	}
}
class Program {
	public static int32 Main() {
		Outer.C c = scope .();
		c.Bump();
		if (c.mA != 21) { return 1; }
		if (c.UseStatic() != 42) { return 2; }
		if (c.Lambda() != 22) { return 3; }
		return 0;
	}
}
