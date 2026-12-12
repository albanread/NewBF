// expect: 0
// N28: a declaration as a condition, `if (let v = maybe)` / `if (T x = e)`:
// true when a nullable has a value (bound unwrapped) or a reference is not
// null; a lambda in the branch captures the name, also a `@`-named one.
using System;

class Program {
	class Node { public int mVal; public Node mNext; }

	static int CallWith(delegate int() f) => f();

	public static int32 Main() {
		int32 bad = 0;
		int? maybe = 5;
		if (let v = maybe) {
			if (v != 5) { bad |= 1; }
		} else { bad |= 1; }
		maybe = null;
		if (var v = maybe) { bad |= 2; }

		int? some = 7;
		if (let @int = some) {
			if (CallWith(() => @int) != 7) { bad |= 4; }
		} else { bad |= 4; }

		Node n = scope Node() { mVal = 3 };
		if (Node m = n) {
			if (m.mVal != 3) { bad |= 8; }
		} else { bad |= 8; }
		if (let next = n.mNext) { bad |= 16; }

		int sum = 0;
		Node cur = n;
		while (let c = cur) {
			sum += c.mVal;
			cur = c.mNext;
		}
		if (sum != 3) { bad |= 32; }
		return bad;
	}
}
