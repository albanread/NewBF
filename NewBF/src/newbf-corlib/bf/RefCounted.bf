// NewBF corlib — System.IRefCounted / RefCounted / RefCounted<T> (N35).
// Ported from upstream's corlib IRefCounted.bf.
//
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
//
// Read only by a program that names `RefCounted`. Upstream generates one
// `Create` per constructor of `T` at compile time and appends the value to the
// counter's block; here `Create` is generic over up to three constructor
// arguments and the value is allocated by itself. The counts are not atomic:
// an object is counted from one thread at a time.
namespace System
{
	interface IRefCounted
	{
		void AddRef();
		void Release();
	}

	class RefCounted : IRefCounted
	{
		protected int32 mRefCount = 1;

		public ~this()
		{
			Runtime.Assert(mRefCount == 0);
		}

		public int RefCount
		{
			get { return mRefCount; }
		}

		public void DeleteUnchecked()
		{
			mRefCount = 0;
			delete this;
		}

		public void AddRef()
		{
			mRefCount++;
		}

		public void ReleaseRef()
		{
			mRefCount--;
			Runtime.Assert(mRefCount >= 0);
			if (mRefCount == 0)
				delete this;
		}

		public void ReleaseLastRef()
		{
			mRefCount--;
			Runtime.Assert(mRefCount == 0);
			delete this;
		}

		public int ReleaseRefNoDelete()
		{
			mRefCount--;
			Runtime.Assert(mRefCount >= 0);
			return mRefCount;
		}

		public void Release()
		{
			ReleaseRef();
		}
	}

	class RefCounted<T> where T : delete
	{
		public T mVal;
		public int mRefCount = 1;

		public int RefCount => mRefCount;
		public T Value => mVal;

		public this()
		{
		}

		public ~this()
		{
			Runtime.Assert(mRefCount == 0);
			delete mVal;
		}

		public static RefCounted<T> Create() where T : new
		{
			let r = new RefCounted<T>();
			r.mVal = new T();
			return r;
		}

		public static RefCounted<T> Create<A>(A a)
		{
			let r = new RefCounted<T>();
			r.mVal = new T(a);
			return r;
		}

		public static RefCounted<T> Create<A, B>(A a, B b)
		{
			let r = new RefCounted<T>();
			r.mVal = new T(a, b);
			return r;
		}

		public static RefCounted<T> Create<A, B, C>(A a, B b, C c)
		{
			let r = new RefCounted<T>();
			r.mVal = new T(a, b, c);
			return r;
		}

		public static RefCounted<T> Attach(T val)
		{
			let r = new RefCounted<T>();
			r.mVal = val;
			return r;
		}

		public void DeleteUnchecked()
		{
			mRefCount = 0;
			delete this;
		}

		public void AddRef()
		{
			mRefCount++;
		}

		public void Release()
		{
			mRefCount--;
			Runtime.Assert(mRefCount >= 0);
			if (mRefCount == 0)
				delete this;
		}

		public void ReleaseLastRef()
		{
			mRefCount--;
			Runtime.Assert(mRefCount == 0);
			delete this;
		}

		public int ReleaseRefNoDelete()
		{
			mRefCount--;
			Runtime.Assert(mRefCount >= 0);
			return mRefCount;
		}

		public T Detach()
		{
			var val = mVal;
			mVal = default;
			return val;
		}

		public static T operator->(Self self)
		{
			return self.mVal;
		}

		public static T operator implicit(Self self)
		{
			return self.mVal;
		}
	}
}
