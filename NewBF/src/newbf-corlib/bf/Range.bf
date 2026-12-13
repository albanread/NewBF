// NewBF corlib — System.Range / System.ClosedRange: `a..<b` and `a...b` as
// values (N31). Ported from upstream's corlib Range.bf.
//
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
//
// Differences from upstream: no `RangeExpression`, no generic `Range<T>`,
// no `ref int Index` on the enumerators, no `Debug.Assert` in the
// constructors. The enumerators also have `MoveNext`/`Current`, which
// NewBF's `for` drives.
//
// N32: `Index` and `IndexRange` are in Index.bf.
namespace System
{
	struct Range : IEnumerable<int>
	{
		public int mStart;
		public int mEnd;

		public this()
		{
			mStart = 0;
			mEnd = 0;
		}

		public this(int start, int end)
		{
			mStart = start;
			mEnd = end;
		}

		public int Length
		{
			get { return mEnd - mStart; }
			set mut { mEnd = mStart + value; }
		}

		public int Start
		{
			get { return mStart; }
			set mut { mStart = value; }
		}

		public int End
		{
			get { return mEnd; }
			set mut { mEnd = value; }
		}

		public bool IsEmpty
		{
			get { return mEnd == mStart; }
		}

		public ReverseEnumerator Reversed
		{
			get { return ReverseEnumerator(mEnd - 1, mStart); }
		}

		public bool Contains(int idx)
		{
			return (idx >= mStart) && (idx < mEnd);
		}

		public bool Contains(Range val)
		{
			return (val.mStart >= mStart) && (val.mEnd <= mEnd);
		}

		public bool Contains(ClosedRange val)
		{
			return (val.mStart >= mStart) && (val.mEnd <= mEnd - 1);
		}

		public void Clear() mut
		{
			mStart = 0;
			mEnd = 0;
		}

		public static operator IndexRange(Range list)
		{
			return IndexRange(Index.MakeFromFront(list.mStart), Index.MakeFromFront(list.mEnd), false);
		}

		public Enumerator GetEnumerator()
		{
			return Enumerator(this);
		}

		public void ToString(String strBuffer)
		{
			strBuffer.AppendF($"{mStart}..<{mEnd}");
		}

		public struct Enumerator
		{
			private int mEnd;
			private int mIndex;

			public this(Range range)
			{
				mIndex = range.mStart - 1;
				mEnd = range.mEnd;
			}

			public void Dispose()
			{
			}

			public int End => mEnd;

			public int Current => mIndex;

			public bool MoveNext() mut
			{
				if (mIndex + 1 >= mEnd)
					return false;
				mIndex = mIndex + 1;
				return true;
			}

			public Result<int> GetNext() mut
			{
				if (mIndex + 1 >= mEnd)
					return .Err;
				mIndex = mIndex + 1;
				return .Ok(mIndex);
			}
		}

		public struct ReverseEnumerator
		{
			private int mEnd;
			private int mIndex;

			public this(int start, int end)
			{
				mIndex = start + 1;
				mEnd = end;
			}

			public void Dispose()
			{
			}

			public int End => mEnd;

			public int Current => mIndex;

			public bool MoveNext() mut
			{
				if (mIndex <= mEnd)
					return false;
				mIndex = mIndex - 1;
				return true;
			}

			public Result<int> GetNext() mut
			{
				if (mIndex <= mEnd)
					return .Err;
				mIndex = mIndex - 1;
				return .Ok(mIndex);
			}
		}
	}

	struct ClosedRange : IEnumerable<int>
	{
		public int mStart;
		public int mEnd;

		public this()
		{
			mStart = 0;
			mEnd = 0;
		}

		public this(int start, int end)
		{
			mStart = start;
			mEnd = end;
		}

		public int Length
		{
			get { return mEnd - mStart; }
			set mut { mEnd = mStart + value; }
		}

		public int Start
		{
			get { return mStart; }
			set mut { mStart = value; }
		}

		public int End
		{
			get { return mEnd; }
			set mut { mEnd = value; }
		}

		public bool IsEmpty
		{
			get { return mEnd == mStart; }
		}

		public Range.ReverseEnumerator Reversed
		{
			get { return Range.ReverseEnumerator(mEnd, mStart); }
		}

		public bool Contains(int idx)
		{
			return (idx >= mStart) && (idx <= mEnd);
		}

		public bool Contains(Range val)
		{
			return (val.mStart >= mStart) && (val.mEnd - 1 <= mEnd);
		}

		public bool Contains(ClosedRange val)
		{
			return (val.mStart >= mStart) && (val.mEnd <= mEnd);
		}

		public void Clear() mut
		{
			mStart = 0;
			mEnd = 0;
		}

		public static operator IndexRange(ClosedRange list)
		{
			return IndexRange(Index.MakeFromFront(list.mStart), Index.MakeFromFront(list.mEnd), true);
		}

		public Enumerator GetEnumerator()
		{
			return Enumerator(this);
		}

		public void ToString(String strBuffer)
		{
			strBuffer.AppendF($"{mStart}...{mEnd}");
		}

		public struct Enumerator
		{
			private int mEnd;
			private int mIndex;

			public this(ClosedRange range)
			{
				mIndex = range.mStart - 1;
				mEnd = range.mEnd;
			}

			public void Dispose()
			{
			}

			public int End => mEnd;

			public int Current => mIndex;

			public bool MoveNext() mut
			{
				if (mIndex >= mEnd)
					return false;
				mIndex = mIndex + 1;
				return true;
			}

			public Result<int> GetNext() mut
			{
				if (mIndex >= mEnd)
					return .Err;
				mIndex = mIndex + 1;
				return .Ok(mIndex);
			}
		}
	}
}
