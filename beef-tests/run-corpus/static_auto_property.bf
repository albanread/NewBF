// expect: 0
// N19: a static auto-property (`static int P { get; set; }`) is storage of
// its own, read, written, incremented and compound-assigned by bare name
// inside its type and through the type outside it (upstream's Properties.bf).
class Program {
	struct Tally {
		public static int sCount { get; set; }
		public static int Inc() { return ++sCount; }
	}
	class Config {
		public static float sScale { get; set; }
	}
	public static int32 Main() {
		int bad = 0;
		if (Tally.sCount != 0) { bad |= 1; }
		if (Tally.Inc() != 1) { bad |= 2; }
		int v = Tally.sCount++;
		if (v != 1 || Tally.sCount != 2) { bad |= 4; }
		Tally.sCount += 10;
		if (Tally.sCount != 12) { bad |= 8; }
		Config.sScale = 1.5f;
		if (Config.sScale * 2 != 3.0f) { bad |= 16; }
		return (int32)bad;
	}
}
