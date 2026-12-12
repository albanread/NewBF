// NewBF corlib — System.Random (N38), ported from Beef's corlib Random.bf:
//   Copyright (c) Microsoft Corporation.  All rights reserved.
// (the .NET Framework reference source, MIT). The same seed gives the same
// numbers as upstream's. Left out of a program that does not name it.
class Random {
	const int32 MBIG = Int32.MaxValue;
	const int32 MSEED = 161803398;

	[LinkName("newbf_tick_micros")] static extern int64 Ticks();

	static int32 sSeed;
	int32 inext;
	int32 inextp;
	int32[] SeedArray = new int32[56] ~ delete _;

	static int NextSeed() {
		if (sSeed == 0) { sSeed = (int32)Ticks(); }
		sSeed = sSeed &+ 1;
		return sSeed;
	}

	public this() : this(NextSeed()) { }

	public this(int seed) {
		int32 useSeed = (int32)seed;
		// This algorithm comes from Numerical Recipes in C (2nd Ed.)
		int32 subtraction = (useSeed == Int32.MinValue) ? Int32.MaxValue : (useSeed < 0 ? -useSeed : useSeed);
		int32 mj = MSEED - subtraction;
		SeedArray[55] = mj;
		int32 mk = 1;
		for (int32 i = 1; i < 55; i++) {
			int32 ii = (21 * i) % 55;
			SeedArray[ii] = mk;
			mk = mj - mk;
			if (mk < 0) { mk += MBIG; }
			mj = SeedArray[ii];
		}
		for (int32 k = 1; k < 5; k++) {
			for (int32 i = 1; i < 56; i++) {
				SeedArray[i] = SeedArray[i] &- SeedArray[1 + (i + 30) % 55];
				if (SeedArray[i] < 0) { SeedArray[i] += MBIG; }
			}
		}
		inext = 0;
		inextp = 21;
	}

	int32 InternalSample() {
		inext++;
		if (inext >= 56) { inext = 1; }
		inextp++;
		if (inextp >= 56) { inextp = 1; }
		int32 v = SeedArray[inext] &- SeedArray[inextp];
		SeedArray[inext] = v;
		return v;
	}

	protected virtual double Sample() {
		return (InternalSample() & Int32.MaxValue) * (1.0 / Int32.MaxValue);
	}

	public virtual int32 NextI32() { return InternalSample() & Int32.MaxValue; }
	public virtual int32 NextS32() { return InternalSample(); }
	public virtual uint32 NextU32() { return (uint32)InternalSample(); }
	public virtual uint64 NextU64() {
		uint64 hi = (uint64)InternalSample() << 32;
		return hi | (uint64)InternalSample();
	}
	public virtual int64 NextI64() { return (int64)NextU64() & 0x7FFFFFFFFFFFFFFF; }
	public virtual int64 NextS64() { return (int64)NextU64(); }

	double GetSampleForLargeRange() {
		int32 result = InternalSample();
		if (InternalSample() % 2 == 0) { result = -result; }
		double d = result;
		d += (Int32.MaxValue - 1);
		d /= 2 * (uint32)Int32.MaxValue - 1;
		return d;
	}

	// [minValue, maxValue)
	public virtual int32 Next(int32 minValue, int32 maxValue) {
		Runtime.Assert(minValue <= maxValue);
		int64 range = (int64)maxValue - minValue;
		if (range <= Int32.MaxValue) { return (int32)(Sample() * range) + minValue; }
		return (int32)((int64)(GetSampleForLargeRange() * range) + minValue);
	}
	public virtual int64 Next(int64 minValue, int64 maxValue) {
		Runtime.Assert(minValue <= maxValue);
		uint64 range = (uint64)(maxValue - minValue);
		if (range <= (uint64)Int32.MaxValue) { return (int64)(Sample() * range) + minValue; }
		// Reroll the numbers that would make the distribution unequal.
		uint64 exclude = (range & (range - 1)) == 0 ? 0 : ~(uint64)0 % range + 1;
		uint64 res = NextU64();
		while (res < exclude) { res = NextU64(); }
		return minValue + (int64)(res % range);
	}
	// [0, maxValue)
	public virtual int32 Next(int32 maxValue) {
		Runtime.Assert(maxValue >= 0);
		return (int32)(Sample() * maxValue);
	}
	public virtual int64 Next(int64 maxValue) {
		Runtime.Assert(maxValue >= 0);
		return (int64)(Sample() * maxValue);
	}
	// [0, 1)
	public virtual double NextDouble() { return Sample(); }
	public virtual float NextFloat() { return (InternalSample() & Int32.MaxValue) * (1.0f / Int32.MaxValue); }
	public virtual double NextDoubleSigned() { return InternalSample() * (1.0 / MBIG); }

	public virtual void NextBytes(uint8[] buffer) {
		for (int i = 0; i < buffer.Count; i++) { buffer[i] = (uint8)(InternalSample() % 256); }
	}
}

static {
	public static Random gRand = new Random() ~ delete _;
}
