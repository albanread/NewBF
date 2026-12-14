// NewBF corlib — System.Runtime (assertions and fatal errors).
//
// Runtime: upstream's `Runtime.Assert` / `Runtime.FatalError`, reduced. A
// failure writes its message to the console, then stops the program with a
// store through a null pointer (NewBF links no `abort`: see GUIDE.md, "C
// symbols the corlib links").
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

	// N44.
	public static void NotImplemented(String filePath = Compiler.CallerFilePath, int line = Compiler.CallerLineNum)
	{
		FatalError(scope $"Not implemented at line {line} in {filePath}");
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

	// N41: the same before `a / r` and `a % r`.
	static void CheckDivisor(int r, char8* at)
	{
		if (r == 0)
			DivisionFail(at);
	}

	static void DivisionFail(char8* at)
	{
		String s = scope String();
		s.Append(at);
		s.Append(": error: division by zero");
		FatalError(s);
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
