// expect: 27
// N47: the fields of a struct that a field points at.
using System;
class Program
{
	struct Cap { public float* samples; public int n; }
	struct CapC { public float* samples; public int n; public int* more; }
	[CRepr] struct PF { public uint32 format; public int32 q; }
	struct Surf { public uint32 flags; public PF* format; public int32 w; }
	Cap* mState;
	Surf* mSurf;
	static int Take(int a, uint32 b, int c) => a + (int)b + c;
	int Go(int at)
	{
		mState = new Cap();
		mState.samples = new float[8]*;
		for (int i < 8) mState.samples[i] = i;
		double sq = 0;
		for (int i = 0; i < 2; i++)
		{
			var sample = mState.samples[at + i];
			if (!sample.IsFinite) sample = 0;
			sq += (double)sample * sample;
		}
		PF pf = .(); pf.format = 5; pf.q = 1;
		Surf s = .(); s.format = &pf; s.w = 3;
		mSurf = &s;
		int r = Take(mSurf.w, mSurf.format.format, mSurf.w * 2);
		delete mState.samples;
		delete mState;
		return (int)sq + r;
	}
	public static int32 Main() => (int32)(scope Program()).Go(2); // 4+9+3+5+6
}
