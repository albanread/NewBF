// expect: 25
// N4/DE-T3a: a lambda subscribes to an event; its untyped parameters take the
// event delegate's types. A subscriber added inside the class by bare name
// (`Done += …`) fires alongside one added from outside.
delegate void OnSum(int32 a, int32 b);
class Adder {
	public static int32 sTotal;
	public event OnSum Done;
	public this() { Done += (a, b) => { Adder.sTotal += a * b; }; }
	public void Run(int32 a, int32 b) { Done(a, b); }
}
class Program {
	public static int32 Main() {
		Adder x = new Adder();
		x.Done += (a, b) => { Adder.sTotal += a + b; };
		x.Run(3, 4);                       // 12 + 7 = 19
		x.Run(1, 2);                       // 2 + 3 -> 24
		delete x;
		return Adder.sTotal + 1;           // 25
	}
}
