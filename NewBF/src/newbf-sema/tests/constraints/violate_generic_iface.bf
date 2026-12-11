// GI-T5 negative: `Use<T> where T : IFaceD<int16>` (a GENERIC interface bound,
// arity 1) instantiated with `Plain`, which implements nothing — a provable
// violation → EXACTLY ONE constraint diagnostic. `Use<ClassD>` (an implementer)
// must NOT diagnose. A non-generic `IFaceD` (arity 0) coexists to pin that the
// bound is looked up at its arity.
//
// Kept OUT of the auto-collected beef-tests corpus (it is expected to diagnose).
namespace ConstraintTests
{
	interface IFaceD<T>
	{
		T GetVal();
	}

	interface IFaceD
	{
		int32 Other();
	}

	class ClassD : IFaceD<int16>
	{
		public int16 GetVal() { return 11; }
	}

	class Plain
	{
	}

	class Holder
	{
		public static int32 Use<T>(T val) where T : IFaceD<int16>
		{
			return 0;
		}

		public static void Caller()
		{
			Use<ClassD>(null);
			// `Plain` implements no interface → violates `T : IFaceD<int16>`.
			Use<Plain>(null);
		}
	}
}
