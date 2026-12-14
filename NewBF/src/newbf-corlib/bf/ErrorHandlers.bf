// NewBF corlib: the errors that stop a program, and who is asked before they do
// (N47), after upstream's Runtime.bf (MIT, Copyright (c) 2019 BeefyTech LLC).
// Left out of a program that names none of it: there an error only stops it.
extension Runtime
{
	public enum ErrorHandlerResult
	{
		ContinueFailure,
		Ignore
	}

	public enum ErrorStage
	{
		PreFail,
		Fail
	}

	public class Error
	{
	}

	public class FatalError : Error
	{
		public String mError ~ delete _;
	}

	public class AssertError : Error
	{
		public enum Kind
		{
			Debug,
			Runtime,
			Test
		}

		public Kind mKind;
		public String mError ~ delete _;
		public String mFilePath ~ delete _;
		public int mLineNum;

		public this(Kind kind, String error, String filePath, int lineNum)
		{
			mKind = kind;
			mError = new String(error);
			mFilePath = new String(filePath);
			mLineNum = lineNum;
		}
	}

	// (Upstream's has a monitor too: errors of two threads at once are asked
	// about one in the other here, and the second is no longer asked about.)
	static struct ErrorHandlerData
	{
		public delegate ErrorHandlerResult ErrorHandler(ErrorStage stage, Error error);

		public static List<ErrorHandler> sErrorHandlers ~ FreeAll();
		public static bool sInsideErrorHandler;

		static void FreeAll()
		{
			if (sErrorHandlers == null)
				return;
			sAsk = null;
			for (let h in sErrorHandlers)
				delete h;
			delete sErrorHandlers;
		}
	}

	/// `handler` is asked before an error stops the program, with `.PreFail`,
	/// where it may have it ignored, and then with `.Fail`. It is owned here.
	public static void AddErrorHandler(ErrorHandlerData.ErrorHandler handler)
	{
		if (ErrorHandlerData.sErrorHandlers == null)
			ErrorHandlerData.sErrorHandlers = new List<ErrorHandlerData.ErrorHandler>();
		ErrorHandlerData.sErrorHandlers.Add(handler);
		sAsk = => Ask;
	}

	public static Result<void> RemoveErrorHandler(ErrorHandlerData.ErrorHandler handler)
	{
		if (ErrorHandlerData.sErrorHandlers == null)
			return .Err;
		for (int i = 0; i < ErrorHandlerData.sErrorHandlers.Count; i++)
		{
			ErrorHandlerData.ErrorHandler one = ErrorHandlerData.sErrorHandlers[i];
			if (one == handler)
			{
				ErrorHandlerData.sErrorHandlers.RemoveAt(i);
				return .Ok;
			}
		}
		return .Err;
	}

	static bool Ask(int32 kind, String msg)
	{
		Error error;
		if (kind == 1)
			error = scope:: AssertError(AssertError.Kind.Runtime, msg, "", 0);
		else
			error = scope:: Runtime.FatalError() { mError = new String(msg) };
		if (ErrorHandlerData.sInsideErrorHandler || ErrorHandlerData.sErrorHandlers == null)
			return false;
		ErrorHandlerData.sInsideErrorHandler = true;
		defer { ErrorHandlerData.sInsideErrorHandler = false; }
		for (int pass = 0; pass < 2; pass++)
		{
			for (int i = ErrorHandlerData.sErrorHandlers.Count - 1; i >= 0; i--)
			{
				let handler = ErrorHandlerData.sErrorHandlers[i];
				if (handler(pass == 0 ? ErrorStage.PreFail : ErrorStage.Fail, error) == ErrorHandlerResult.Ignore && pass == 0)
					return true;
			}
		}
		return false;
	}
}
