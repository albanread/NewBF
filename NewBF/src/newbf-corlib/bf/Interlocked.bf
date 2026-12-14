// NewBF corlib — System.Threading.Interlocked (N41).
//
// The methods and orderings are those of Beef's corlib (Threading/Interlocked.bf).
// Copyright (c) 2019 BeefyTech LLC — MIT License (see beef-tests/UPSTREAM-LICENSE.txt).
//
// A variable of 1, 2, 4 or 8 bytes, of any type. Each step is one call of the
// runtime and is sequentially consistent, whatever order is asked for: that
// is never weaker than the program needs. As upstream's, `Add` and its like
// give the new value, and `ExchangeAdd` and its like the old one.
namespace System.Threading
{
	static class Interlocked
	{
		public enum AtomicOrdering : uint8
		{
			Unordered,
			Relaxed,
			Acquire,
			Release,
			AcqRel,
			SeqCst,
			ORDERMASK = 7,

			Flag_Volatile = 8,
			Flag_ReturnModified = 0x10
		}

		public enum RMWAtomicOrdering : uint8
		{
			Relaxed = 1,
			Acquire = 2,
			Release = 3,
			AcqRel = 4,
			SeqCst = 5,
			Flag_Volatile = 8,
		}

		public enum LoadAtomicOrdering : uint8
		{
			Relaxed = 1,
			Acquire = 2,
			SeqCst = 5,
			Flag_Volatile = 8,
		}

		public enum StoreAtomicOrdering : uint8
		{
			Relaxed = 1,
			Release = 3,
			SeqCst = 5,
			Flag_Volatile = 8,
		}

		public enum FenceAtomicOrdering : uint8
		{
			Acquire = 2,
			Release = 3,
			AcqRel = 4,
			SeqCst = 5
		}

		[LinkName("newbf_atomic_load")] static extern int64 LoadNative(void* p, int32 size);
		[LinkName("newbf_atomic_store")] static extern void StoreNative(void* p, int32 size, int64 v);
		[LinkName("newbf_atomic_cas")] static extern int64 CasNative(void* p, int32 size, int64 want, int64 v);
		[LinkName("newbf_atomic_rmw")] static extern int64 RmwNative(void* p, int32 size, int32 op, int64 v);
		[LinkName("newbf_atomic_fence")] static extern void FenceNative();

		// The value's bytes, low in an int64.
		static int64 Bits<T>(T value)
		{
			if (sizeof(T) > 8)
				Runtime.FatalError("Interlocked: the type must be of 1, 2, 4 or 8 bytes");
			int64 bits = 0;
			*(T*)&bits = value;
			return bits;
		}

		static T Of<T>(int64 bits)
		{
			int64 b = bits;
			return *(T*)&b;
		}

		public static void Fence(FenceAtomicOrdering ordering = .SeqCst)
		{
			FenceNative();
		}

		/// Nothing is moved past a call of the runtime.
		public static void CompilerBarrier()
		{
			FenceNative();
		}

		public static T Load<T>(ref T location, LoadAtomicOrdering ordering = .SeqCst)
		{
			return Of<T>(LoadNative(&location, (int32)sizeof(T)));
		}

		public static void Store<T>(ref T location, T value, StoreAtomicOrdering ordering = .SeqCst)
		{
			StoreNative(&location, (int32)sizeof(T), Bits<T>(value));
		}

		/// Stores `value` if the variable holds `comparand`. Gives what it held.
		public static T CompareExchange<T>(ref T location, T comparand, T value, RMWAtomicOrdering ordering = .SeqCst)
		{
			return Of<T>(CasNative(&location, (int32)sizeof(T), Bits<T>(comparand), Bits<T>(value)));
		}

		/// The same, giving whether it was stored.
		public static bool CompareStore<T>(ref T location, T comparand, T value, RMWAtomicOrdering ordering = .SeqCst)
		{
			int64 want = Bits<T>(comparand);
			return CasNative(&location, (int32)sizeof(T), want, Bits<T>(value)) == want;
		}

		public static bool CompareStoreWeak<T>(ref T location, T comparand, T value, RMWAtomicOrdering ordering = .SeqCst)
		{
			return CompareStore<T>(ref location, comparand, value);
		}

		public static T Exchange<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst)
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 0, Bits<T>(value)));
		}

		public static T Add<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeAdd<T>(ref location, value);
			return (T)(old + value);
		}

		public static T ExchangeAdd<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 1, Bits<T>(value)));
		}

		public static T Add<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IFloating
		{
			T old = ExchangeAdd<T>(ref location, value);
			return (T)(old + value);
		}

		public static T ExchangeAdd<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IFloating
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 11, Bits<T>(value)));
		}

		public static T Sub<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeSub<T>(ref location, value);
			return (T)(old - value);
		}

		public static T ExchangeSub<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 2, Bits<T>(value)));
		}

		public static T Sub<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IFloating
		{
			T old = ExchangeSub<T>(ref location, value);
			return (T)(old - value);
		}

		public static T ExchangeSub<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IFloating
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 12, Bits<T>(value)));
		}

		public static T And<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeAnd<T>(ref location, value);
			return (T)(old & value);
		}

		public static T ExchangeAnd<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 3, Bits<T>(value)));
		}

		public static T Nand<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeNand<T>(ref location, value);
			return (T)(~(old & value));
		}

		public static T ExchangeNand<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 4, Bits<T>(value)));
		}

		public static T Or<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeOr<T>(ref location, value);
			return (T)(old | value);
		}

		public static T ExchangeOr<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 5, Bits<T>(value)));
		}

		public static T Xor<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeXor<T>(ref location, value);
			return (T)(old ^ value);
		}

		public static T ExchangeXor<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), 6, Bits<T>(value)));
		}

		public static T Max<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeMax<T>(ref location, value);
			return (T)(value > old ? value : old);
		}

		public static T ExchangeMax<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), IsSigned<T>() ? 7 : 9, Bits<T>(value)));
		}

		public static T Min<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			T old = ExchangeMin<T>(ref location, value);
			return (T)(value < old ? value : old);
		}

		public static T ExchangeMin<T>(ref T location, T value, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Of<T>(RmwNative(&location, (int32)sizeof(T), IsSigned<T>() ? 8 : 10, Bits<T>(value)));
		}

		static bool IsSigned<T>() where T : IInteger
		{
			return (T)(-1) < (T)0;
		}

		public static T Increment<T>(ref T location, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Add<T>(ref location, (T)1);
		}

		public static T Decrement<T>(ref T location, RMWAtomicOrdering ordering = .SeqCst) where T : IInteger
		{
			return Sub<T>(ref location, (T)1);
		}
	}

	// N43: a variable another thread writes, as upstream's Threading/Volatile.bf.
	static class Volatile
	{
		public static T Read<T>(ref T location)
		{
			T value = location;
			Interlocked.Fence();
			return value;
		}

		public static void Write<T>(ref T location, T value)
		{
			Interlocked.Fence();
			location = value;
		}
	}
}
