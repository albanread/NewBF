// NewBF corlib — Nullable<T>, the type behind `T?` for a value type T: the
// value and a has-value flag. Sema maps `int?` to `Nullable<int>`, wraps a T
// assigned to it, makes `null` the empty value, and lifts `??`, `==`/`!=`,
// the comparisons and `+ - * & | ^` (NewBF N13). The methods are upstream's
// surface (corlib/src/Nullable.bf).
namespace System
{
	struct Nullable<T>
	{
		public T mValue;
		public bool mHasValue;

		public bool HasValue
		{
			get { return mHasValue; }
		}

		public T Value
		{
			get
			{
				if (!mHasValue) { Runtime.FatalError("Value requested for null nullable."); }
				return mValue;
			}
		}

		public ref T ValueRef
		{
			get mut
			{
				if (!mHasValue) { Runtime.FatalError("Value requested for null nullable."); }
				return ref mValue;
			}
		}

		public T ValueOrDefault
		{
			get { return mValue; }
		}

		public bool TryGetValue(ref T outValue)
		{
			if (!mHasValue)
				return false;
			outValue = mValue;
			return true;
		}

		public bool TryGetValue(out T outValue)
		{
			outValue = mValue;
			return mHasValue;
		}

		public override void ToString(String str)
		{
			if (mHasValue) { str.AppendF("{}", mValue); } else { str.Clear(); }
		}

		public int GetHashCode()
		{
			if (!mHasValue) { return 0; }
			return mValue.GetHashCode();
		}

		public T GetValueOrDefault()
		{
			return mValue;
		}

		public T GetValueOrDefault(T defaultValue)
		{
			if (mHasValue)
				return mValue;
			return defaultValue;
		}
	}
}
