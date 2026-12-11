// expect: 155
// N7: an int literal against a uint64 takes its type (urem/udiv, not srem).
class Program {
	public static int32 Main() {
		uint64 x = 18446744073709551615;
		uint64 a = x % 10;
		uint64 b = x % (uint64)10;
		uint64 c = x / 10;
		return (int32)a * 10 + (int32)b + (c > 1000 ? 100 : 0);
	}
}
