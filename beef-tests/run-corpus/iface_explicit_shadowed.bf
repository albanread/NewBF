// expect: 21
// N3: an explicit interface implementation that shares its name AND formals
// with a regular method of the same class. A direct call resolves to the
// regular method; a call through the interface dispatches the explicit one.
// Declared in both orders (explicit first / regular first). Before N3 the
// explicit body was never emitted and the itable slot was null.
interface IVal {
	int32 Get();
}
class A : IVal {
	int32 IVal.Get() { return 10; }
	public int32 Get() { return 1; }
}
class B : IVal {
	public int32 Get() { return 2; }
	int32 IVal.Get() { return 8; }
}
class Program {
	public static int32 Main() {
		A a = new A();
		B b = new B();
		IVal ia = a;
		IVal ib = b;
		int32 r = a.Get() + b.Get() + ia.Get() + ib.Get();   // 1 + 2 + 10 + 8
		delete a;
		delete b;
		return r;
	}
}
