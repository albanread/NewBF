// expect: 47
// N7: a bare static assigned inside a block-bodied lambda (and an
// expression-bodied one) is the type's static, not dropped.
using System;
class Program {
	static int32 sSeen = 0;
	static int32 sLast;
	public static int32 Main() {
		Action<int32> add = (v) => { sSeen += v; sLast = v; };
		add(5);
		add(30);
		Action<int32> set = (v) => { sSeen = sSeen + v; };
		set(2);
		Func<int32, int32> f = (v) => sSeen + v;
		return f(0) + sLast - 20;  // 37 + 30 - 20 = 47
	}
}
