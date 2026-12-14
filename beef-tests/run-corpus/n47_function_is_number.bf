// expect: 22
// N47: a `function` compared with 0.
using System;
using System.IO;
function bool PutFn(void* p, int n);
struct PixelFormat { public uint32 format; }
struct Surface { public int w; public PixelFormat* format; public PutFn put; }
class State { public float* samples; public Surface* s; }
enum KeyCode { A, B }
class W { public enum Flags { A = 1, B = 2, C = A | B } public Flags mF = .B; public virtual void KeyDown(KeyCode k, bool r) { mN++; } public int mN; }
class W2 : W { public override void KeyDown(KeyCode k, bool r) { base.KeyDown(k, r); mN++; } }
class Program {
	State mState = new State() ~ delete _;
	int[] mI = new int[2] ~ delete _;
	int Go(int at)
	{
		var sample = mState.samples[at + 1];
		if (!sample.IsFinite) sample = 0;
		return (int)sample;
	}
	public static int32 Main() {
		Program p = scope Program();
		float[4] f = .(1, 2, 3, 4);
		p.mState.samples = &f;
		PixelFormat pf; pf.format = 7;
		Surface s = default; s.format = &pf;
		p.mState.s = &s;
		int r = p.Go(1);
		let su = p.mState.s;
		r += su.format.format;
		if (su.put != 0) r += 100;
		W2 w = scope W2();
		if (w.mF.HasFlag(.B)) r += 10;
		w.KeyDown(.A, false);
		return (int32)(r + w.mN);
	}
}
