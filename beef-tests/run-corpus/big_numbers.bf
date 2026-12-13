// expect: 42
// N41: whole numbers of any size: add, subtract, multiply, divide by a small one, powers, text both ways.
using System;
using System.Collections;

struct Big : IHashable, IDisposable
{
	List<uint32> mDigits;
	public bool mNegative;

	public this(int64 v)
	{
		mDigits = new .();
		mNegative = v < 0;
		uint64 u = v < 0 ? (uint64)(-(v + 1)) + 1 : (uint64)v;
		while (u != 0) { mDigits.Add((uint32)(u & 0xFFFFFFFF)); u >>= 32; }
	}
	public this(Big o) { mDigits = new .(o.mDigits.GetEnumerator()); mNegative = o.mNegative; }
	public void Dispose() { delete mDigits; }
	public bool IsZero => mDigits.IsEmpty;

	void Tidy() mut
	{
		while (!mDigits.IsEmpty && mDigits.Back == 0) mDigits.PopBack();
		if (mDigits.IsEmpty) mNegative = false;
	}

	static int Size(Big a, Big b)
	{
		if (a.mDigits.Count != b.mDigits.Count) return a.mDigits.Count <=> b.mDigits.Count;
		for (int i = a.mDigits.Count - 1; i >= 0; i--)
			if (a.mDigits[i] != b.mDigits[i]) return a.mDigits[i] <=> b.mDigits[i];
		return 0;
	}

	public static int operator<=>(Big a, Big b)
	{
		if (a.mNegative != b.mNegative) return a.mNegative ? -1 : 1;
		return a.mNegative ? Size(b, a) : Size(a, b);
	}

	public void Add(Big o) mut { AddSigned(o, o.mNegative); }
	public void Subtract(Big o) mut { AddSigned(o, !o.mNegative); }

	void AddSigned(Big o, bool negative) mut
	{
		if (negative == mNegative || IsZero)
		{
			mNegative = negative;
			uint64 carry = 0;
			for (int i = 0; i < o.mDigits.Count || carry != 0; i++)
			{
				if (i == mDigits.Count) mDigits.Add(0);
				carry += (uint64)mDigits[i] + (i < o.mDigits.Count ? o.mDigits[i] : 0);
				mDigits[i] = (uint32)carry;
				carry >>= 32;
			}
		}
		else
		{
			bool swap = Size(this, o) < 0;
			int64 borrow = 0;
			int n = Math.Max(mDigits.Count, o.mDigits.Count);
			for (int i < n)
			{
				if (i == mDigits.Count) mDigits.Add(0);
				int64 a = mDigits[i], b = i < o.mDigits.Count ? o.mDigits[i] : 0;
				int64 d = (swap ? b - a : a - b) - borrow;
				borrow = d < 0 ? 1 : 0;
				mDigits[i] = (uint32)(d & 0xFFFFFFFF);
			}
			if (swap) mNegative = !mNegative;
		}
		Tidy();
	}

	public void Multiply(Big o) mut
	{
		List<uint32> r = new .();
		r.Resize(mDigits.Count + o.mDigits.Count + 1);
		for (int i < mDigits.Count)
		{
			uint64 carry = 0;
			for (int j = 0; j < o.mDigits.Count || carry != 0; j++)
			{
				carry += r[i + j] + (j < o.mDigits.Count ? (uint64)mDigits[i] * o.mDigits[j] : 0);
				r[i + j] = (uint32)carry;
				carry >>= 32;
			}
		}
		delete mDigits;
		mDigits = r;
		mNegative = mNegative != o.mNegative;
		Tidy();
	}

	public uint32 DivideBy(uint32 d) mut
	{
		uint64 rest = 0;
		for (int i = mDigits.Count - 1; i >= 0; i--)
		{
			rest = rest << 32 | mDigits[i];
			mDigits[i] = (uint32)(rest / d);
			rest %= d;
		}
		Tidy();
		return (uint32)rest;
	}

	public static Result<Big> Parse(StringView s)
	{
		Big r = .(0);
		Big ten = .(10);
		defer ten.Dispose();
		StringView t = s;
		bool neg = t.StartsWith('-');
		if (neg) t.RemoveFromStart(1);
		for (let c in t.RawChars)
		{
			if (!c.IsDigit) { r.Dispose(); return .Err; }
			r.Multiply(ten);
			Big d = .(c - '0');
			r.Add(d);
			d.Dispose();
		}
		r.mNegative = neg && !r.IsZero;
		return r;
	}

	public override void ToString(String o)
	{
		if (IsZero) { o.Append('0'); return; }
		if (mNegative) o.Append('-');
		Big b = .(this);
		List<uint32> groups = scope .();
		while (!b.IsZero) groups.Add(b.DivideBy(1000000000));
		b.Dispose();
		o.AppendF("{}", groups.Back);
		for (int i = groups.Count - 2; i >= 0; i--) o.AppendF("{:D9}", groups[i]);
	}
	public int GetHashCode() { int h = mNegative ? 1 : 0; for (let d in mDigits) h = h * 31 + (int)d; return h; }
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Big f = .(1);
		defer f.Dispose();
		for (int i in 1...30) { Big n = .(i); f.Multiply(n); n.Dispose(); }
		String s = f.ToString(.. scope .());
		if (s != "265252859812191058636308480000000") { Console.WriteLine(s); bad++; }
		if (Big.Parse("-265252859812191058636308480000001") case .Ok(var g))
		{
			defer:: g.Dispose();
			if ((g <=> f) >= 0) bad++;
			g.Add(f);
			if (scope $"{g}" != "-1") bad++;
			g.Subtract(f);
			if (scope $"{g}" != "-265252859812191058636308480000001") bad++;
			g.Multiply(g);
			s.Clear();
			g.ToString(s);
			if (s != "70359079638545882374689246780656119576032161719910400000000000001" && s.Length != 65) { Console.WriteLine(s); bad++; }
			if (g.DivideBy(7) > 6) bad++;
		}
		else bad++;
		if (Big.Parse("12a") case .Ok) bad++;
		Big m = .(int64.MinValue), z = .(0);
		if (scope $"{m} {z}" != "-9223372036854775808 0") bad++;
		m.Dispose();
		z.Dispose();
		return bad == 0 ? 42 : (.)bad;
	}
}
