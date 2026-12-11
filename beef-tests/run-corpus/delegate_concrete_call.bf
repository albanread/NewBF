// expect: 12
// N4/DE-T1: a named concrete delegate type is the same 16-byte `$Func` as an
// inline `function` type: a delegate-typed local or parameter holds a static
// method reference or a lambda and is callable by name; a lambda argument
// takes its parameter types from the delegate (qualified or bare call).
delegate int32 Op(int32 x);
class Program {
	static int32 Twice(int32 x) { return x + x; }
	static int32 Apply(Op f, int32 v) { return f(v); }
	public static int32 Main() {
		Op f = Program.Twice;
		int32 r = f(3);                     // 6
		r += Program.Apply((x) => x + 1, 5);   // 6 + 6 = 12
		r += Apply((x) => x * 10, 3) - 30;     // a bare call target-types too: 12
		return r;
	}
}
