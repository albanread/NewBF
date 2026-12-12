// NewBF corlib — System.Index / System.IndexRange: `^n` and slices (N32).
// Ported from upstream's corlib Range.bf.
//
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
//
// `^n` is `Index.FromEnd(n)`; a range with an `^n` operand or an open end
// (`1...`, `...^2`, `...`) is an `IndexRange`. Sema builds them through the
// `Make…` statics (not in upstream). IndexRange's fields are public
// (upstream's are protected and read with `[Friend]`). A program that
// declares its own `Index` or `IndexRange` gets no Index.bf, and the
// `IndexRange` indexers of Span and List (between `NEWBF-INDEXRANGE`
// markers) are cut out with it.
namespace System
{
	enum Index
	{
		case FromFront(int offset);
		case FromEnd(int offset);

		public static Index MakeFromFront(int offset)
		{
			return .FromFront(offset);
		}

		public static Index MakeFromEnd(int offset)
		{
			return .FromEnd(offset);
		}

		public void ToString(String strBuffer)
		{
			switch (this)
			{
			case .FromFront(let offset):
				offset.ToString(strBuffer);
			case .FromEnd(let offset):
				strBuffer.Append('^');
				offset.ToString(strBuffer);
			}
		}

		public int Get(int size)
		{
			switch (this)
			{
			case .FromFront(let offset): return offset;
			case .FromEnd(let offset): return size - offset;
			}
		}
	}

	struct IndexRange
	{
		public Index mStart;
		public Index mEnd;
		public bool mIsClosed;

		public this()
		{
			mStart = .FromFront(0);
			mEnd = .FromFront(0);
			mIsClosed = false;
		}

		public this(Index start, Index end, bool isClosed)
		{
			mStart = start;
			mEnd = end;
			mIsClosed = isClosed;
		}

		public static IndexRange Make(Index start, Index end, bool isClosed)
		{
			return IndexRange(start, end, isClosed);
		}

		public Index Start
		{
			get { return mStart; }
			set mut { mStart = value; }
		}

		public Index End
		{
			get { return mEnd; }
			set mut { mEnd = value; }
		}

		public bool IsClosed
		{
			get { return mIsClosed; }
			set mut { mIsClosed = value; }
		}

		public void ToString(String strBuffer)
		{
			mStart.ToString(strBuffer);
			if (mIsClosed)
				strBuffer.Append("...");
			else
				strBuffer.Append("..<");
			mEnd.ToString(strBuffer);
		}

		public int GetLength(int size)
		{
			int length = mEnd.Get(size) - mStart.Get(size);
			if (mIsClosed)
				length++;
			return length;
		}
	}
}
