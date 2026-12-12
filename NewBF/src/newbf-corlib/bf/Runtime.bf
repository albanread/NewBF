// NewBF corlib — System.Runtime (assertions and fatal errors) and the field
// records of comptime `type.GetFields()` (N32).
//
// Runtime: upstream's `Runtime.Assert` / `Runtime.FatalError`, reduced. A
// failure writes its message to the console, then stops the program with a
// store through a null pointer (NewBF links no `abort`: see GUIDE.md, "C
// symbols the corlib links").
//
// ComptimeFieldInfo: what `type.GetFields()` yields in an
// `IComptimeTypeApply.ApplyToType` (upstream's `FieldInfo` members of the
// same names). Sema folds the call into a list of these built from the
// type's declaration; it is not run-time reflection.
static class Runtime
{
	static int* sFatalPtr;

	public static void FatalError(String msg)
	{
		Console.WriteLine(msg);
		*sFatalPtr = 0;
	}

	public static void FatalError()
	{
		FatalError("Fatal error");
	}

	public static void Assert(bool cond)
	{
		if (!cond)
			FatalError("Assert failed");
	}

	public static void Assert(bool cond, String msg)
	{
		if (!cond)
			FatalError(msg);
	}
}

struct ComptimeFieldInfo
{
	public String mName;
	public Type mFieldType;
	public int mOffset;
	public bool mIsInstance;
	public Type mDeclaringType;

	public this(String name, Type fieldType, int offset, bool isInstance, Type declaringType)
	{
		mName = name;
		mFieldType = fieldType;
		mOffset = offset;
		mIsInstance = isInstance;
		mDeclaringType = declaringType;
	}

	public String Name { get { return mName; } }
	public Type FieldType { get { return mFieldType; } }
	public int MemberOffset { get { return mOffset; } }
	public bool IsInstanceField { get { return mIsInstance; } }
	public bool IsStatic { get { return !mIsInstance; } }
	public Type DeclaringType { get { return mDeclaringType; } }
}
