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

	// N38: what sema calls before `a[i]` in a build that checks indices
	// (upstream's `Internal.ThrowIndexOutOfRange`); `at` is `file:line`.
	static void CheckIndex(int i, int n, char8* at)
	{
		if ((uint)i >= (uint)n)
			IndexFail(i, n, at);
	}

	static void CheckIndexOf(Index i, int n, char8* at)
	{
		CheckIndex(i.Get(n), n, at);
	}

	static void CheckRange(IndexRange r, int n, char8* at)
	{
		int start = r.mStart.Get(n);
		int end = r.mEnd.Get(n);
		if (r.mIsClosed)
			end++;
		if ((uint)end > (uint)n)
			IndexFail(end, n, at);
		if ((uint)start > (uint)end)
			IndexFail(start, n, at);
	}

	static void CastFail(char8* at, char8* type)
	{
		String s = scope String();
		s.Append(at);
		s.Append(": error: the object is not of type '");
		s.Append(type);
		s.Append("'");
		FatalError(s);
	}

	static void IndexFail(int i, int n, char8* at)
	{
		String s = scope String();
		s.Append(at);
		s.Append(": error: index ");
		i.ToString(s);
		s.Append(" is out of range: the length is ");
		n.ToString(s);
		FatalError(s);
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

// N33: what `GetMethod(i)`, `GetMethod("Name")` and `GetMethods()` yield in
// a `[Comptime]` method (upstream's `MethodInfo` members of the same names).
// Sema folds the call into a list of these built from the type's
// declaration (method_fold.rs); it is not run-time reflection.
enum MethodError
{
	NoResults,
	MultipleResults
}

struct ComptimeMethodInfo
{
	public String mName;
	public int mParamCount;
	public bool mIsStatic;
	public Type mDeclaringType;

	public this(String name, int paramCount, bool isStatic, Type declaringType)
	{
		mName = name;
		mParamCount = paramCount;
		mIsStatic = isStatic;
		mDeclaringType = declaringType;
	}

	public String Name { get { return mName; } }
	public int ParamCount { get { return mParamCount; } }
	public bool IsStatic { get { return mIsStatic; } }
	public Type DeclaringType { get { return mDeclaringType; } }

	public static Result<ComptimeMethodInfo, MethodError> At(List<ComptimeMethodInfo> list, int idx)
	{
		if (idx < 0 || idx >= list.Count)
			return .Err(.NoResults);
		return .Ok(list[idx]);
	}

	public static Result<ComptimeMethodInfo, MethodError> Named(List<ComptimeMethodInfo> list, String name)
	{
		int found = -1;
		for (int i < list.Count)
		{
			if (list[i].mName == name)
			{
				if (found >= 0)
					return .Err(.MultipleResults);
				found = i;
			}
		}
		if (found < 0)
			return .Err(.NoResults);
		return .Ok(list[found]);
	}
}
