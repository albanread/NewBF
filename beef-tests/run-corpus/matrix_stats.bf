// expect: 42
// N41: matrices sized by const parameters, linear equations, statistics, and numbers written to fixed places.
using System;
using System.Collections;

struct Matrix<R, C> where R : const int where C : const int
{
	public double[R * C] mV;

	public double this[int r, int c]
	{
		get => mV[r * C + c];
		set mut => mV[r * C + c] = value;
	}

	public static Matrix<R, C> Identity
	{
		get
		{
			Matrix<R, C> m = default;
			for (int i < Math.Min(R, C)) m[i, i] = 1;
			return m;
		}
	}

	public Matrix<R, K> Mul<K>(Matrix<C, K> o) where K : const int
	{
		Matrix<R, K> m = default;
		for (int r < R)
			for (int k < K)
			{
				double s = 0;
				for (int c < C) s += this[r, c] * o[c, k];
				m[r, k] = s;
			}
		return m;
	}

	public Matrix<C, R> Flip()
	{
		Matrix<C, R> m = default;
		for (int r < R) for (int c < C) m[c, r] = this[r, c];
		return m;
	}
}

static class Solver
{
	public static Result<double[N]> Solve<N>(Matrix<N, N> a, double[N] b) where N : const int
	{
		var a, b;
		for (int i < N)
		{
			int best = i;
			for (int r in (i + 1)..<N) if (Math.Abs(a[r, i]) > Math.Abs(a[best, i])) best = r;
			if (Math.Abs(a[best, i]) < 1e-12) return .Err;
			if (best != i)
			{
				for (int c < N) { double t = a[i, c]; a[i, c] = a[best, c]; a[best, c] = t; }
				Swap!(b[i], b[best]);
			}
			for (int r < N)
			{
				if (r == i) continue;
				double f = a[r, i] / a[i, i];
				for (int c in i..<N) a[r, c] = a[r, c] - f * a[i, c];
				b[r] -= f * b[i];
			}
		}
		for (int i < N) b[i] /= a[i, i];
		return b;
	}
}

struct Stats
{
	public int mCount;
	public double mMean, mSpread;
	public double mLow = double.MaxValue, mHigh = double.MinValue;
	public void Add(double v) mut
	{
		mCount++;
		double d = v - mMean;
		mMean += d / mCount;
		mSpread += d * (v - mMean);
		mLow = Math.Min(mLow, v);
		mHigh = Math.Max(mHigh, v);
	}
	public double Deviation => mCount < 2 ? 0 : Math.Sqrt(mSpread / (mCount - 1));
	public static Stats Of(params double[] vs)
	{
		Stats s = .();
		for (let v in vs) s.Add(v);
		return s;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Matrix<2, 3> a = default;
		for (int i < 6) a.mV[i] = i + 1;
		let sq = a.Mul<2>(a.Flip());
		if (sq[0, 0] != 14 || sq[0, 1] != 32 || sq[1, 1] != 77) bad++;
		let same = a.Mul<3>(Matrix<3, 3>.Identity);
		if (same.mV != a.mV) bad++;
		Matrix<3, 3> m = .() { mV = .(0, 2, 1, 1, -2, -3, -1, 1, 2) };
		if (Solver.Solve<3>(m, .(-8, 0, 3)) case .Ok(let x))
		{
			String s = scope .();
			for (let v in x) s.AppendF("{:0.00} ", v);
			if (s != "-4.00 -5.00 2.00 ") { Console.WriteLine(s); bad++; }
		}
		else bad++;
		if (Solver.Solve<2>(default, .(1, 2)) case .Ok) bad++;
		let st = Stats.Of(2, 4, 4, 4, 5, 5, 7, 9);
		if (st.mMean != 5 || Math.Abs(st.Deviation - 2.13809) > 1e-4 || st.mLow != 2 || st.mHigh != 9) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
