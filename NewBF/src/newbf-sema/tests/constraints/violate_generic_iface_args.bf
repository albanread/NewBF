// N3 task 2 negative: ARGUMENT-level generic-interface constraint checking.
// `Use<T> where T : IFaceD<int16>` instantiated with `Only32`, which implements
// only `IFaceD<int32>` → EXACTLY ONE constraint diagnostic (GI-T5 accepted it at
// arity level). Every other call must NOT diagnose:
//   - `Both` implements IFaceD<int32> and IFaceD<int16>;
//   - `Via16 : Box<int16>` reaches IFaceD<int16> through the generic base
//     `Box<U> : IFaceD<U>` (the base walk substitutes U = int16);
//   - `Open<T, U> where T : IFaceD<U>` names a generic param → arity level only.
//
// Kept OUT of the auto-collected beef-tests corpus (it is expected to diagnose).
namespace ConstraintTests
{
	interface IFaceD<T>
	{
		T GetVal();
	}

	class Only32 : IFaceD<int32>
	{
		public int32 GetVal() { return 1; }
	}

	class Both : IFaceD<int32>, IFaceD<int16>
	{
		public int32 GetVal() { return 2; }
	}

	class Box<U> : IFaceD<U>
	{
		public U mV;
		public U GetVal() { return this.mV; }
	}

	class Via16 : Box<int16>
	{
	}

	class Holder
	{
		public static int32 Use<T>(T val) where T : IFaceD<int16>
		{
			return 0;
		}

		public static int32 Open<T, U>(T val) where T : IFaceD<U>
		{
			return 0;
		}

		public static void Caller()
		{
			Use<Both>(null);
			Use<Via16>(null);
			Open<Only32, int16>(null);
			// `Only32` implements IFaceD<int32> only → violates `T : IFaceD<int16>`.
			Use<Only32>(null);
		}
	}
}
