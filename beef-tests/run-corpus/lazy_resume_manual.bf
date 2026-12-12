// expect: 6
// IL-T1: a HAND-WRITTEN enumerator in exactly the resume shape the lazy
// `[Coroutine]` transform synthesizes (no synthesis here): a `while (true)`
// dispatcher over `mState` whose arms run one segment of the generator body
// and either `return true` after a yield (recording the resume state), jump to
// another state with `continue`, or `return false` when done. This is
// `for (var i in 1...n) yield return i;` with n = 3: 1 + 2 + 3 = 6. A spilled
// counter that failed to persist across MoveNext calls would loop forever.
struct UptoGen {
	public int32 mState;
	public int32 mCurrent;
	public int32 mA_n;
	public int32 mL_i;
	public int32 mR_hi0;
	public bool MoveNext() mut {
		while (true) {
			if (this.mState == 0) {
				this.mL_i = 1;
				this.mR_hi0 = this.mA_n;
				this.mState = 1;
				continue;
			}
			if (this.mState == 1) {
				if (!(this.mL_i <= this.mR_hi0)) { this.mState = 3; continue; }
				this.mCurrent = this.mL_i;
				this.mState = 2;
				return true;
			}
			if (this.mState == 2) {
				this.mL_i = this.mL_i + 1;
				this.mState = 1;
				continue;
			}
			this.mState = -1;
			return false;
		}
	}
	public int32 Current { get { return this.mCurrent; } }
	public void Dispose() { }
	public UptoGen GetEnumerator() { return this; }
}
class Program {
	static UptoGen Upto(int32 n) {
		UptoGen g = .();
		g.mState = 0;
		g.mA_n = n;
		return g;
	}
	public static int32 Main() {
		int32 sum = 0;
		int32 steps = 0;
		for (var x in Upto(3)) { sum += x; steps += 1; }
		if (steps != 3) { return -1; }
		return sum;
	}
}
