// NewBF corlib — what `GetCustomAttributes<A>()` of a type, a field or a method
// gives: each `A` written there, in order. (The compiler writes the code that
// makes them; an attribute that is a class is its user's to delete.)
using System.Collections;

namespace System
{
	struct CustomAttributes<T> : IEnumerator<T>
	{
		T[16] mItems;
		int mCount;
		int mAt;

		public int Count { get { return mCount; } }
		public T this[int i] { get { return mItems[i]; } }

		public void Add(T item) mut
		{
			Runtime.Assert(mCount < 16, "more than 16 attributes of one kind in one place");
			mItems[mCount++] = item;
		}

		public Result<T> GetNext() mut
		{
			if (mAt >= mCount) return .Err;
			return .Ok(mItems[mAt++]);
		}
	}
}
