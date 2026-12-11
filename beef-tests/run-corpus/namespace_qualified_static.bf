// expect: 0
// N20: a static named through its namespace (`Tools.Counter.sCount`,
// `Tools.Deep.Box.Make()`): the namespace segments are dropped, as types are
// known by their own names.
namespace Tools {
	class Counter {
		public static int sCount;
		public static int Bump(int n) { sCount += n; return sCount; }
	}
}
namespace Tools.Deep {
	struct Box {
		public int mV;
		public static Box Make() { Box b = default; b.mV = 7; return b; }
	}
}
namespace App {
	class Program {
		public static int32 Main() {
			int bad = 0;
			Tools.Counter.sCount = 3;
			Tools.Counter.sCount += 1;
			int b = Tools.Counter.Bump(2);
			if (b != 6 || Tools.Counter.sCount != 6) { bad |= 1; }
			if (Tools.Deep.Box.Make().mV != 7) { bad |= 2; }
			int Tools = 5;
			if (Tools != 5) { bad |= 4; }
			return (int32)bad;
		}
	}
}
