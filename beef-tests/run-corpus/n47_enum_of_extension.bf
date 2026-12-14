// expect: 42
// N47: an enum declared in an extension of a type.
using System;
enum DestructorHandlingKind { Forbid, Ignore, Allow }
class Program
{
	static bool sIg;
	static Runtime.ErrorHandlerResult H(Runtime.ErrorStage stage, Runtime.Error e)
	{
		if (stage != .PreFail) return .ContinueFailure;
		bool ig = sIg;
		return ig ? .Ignore : .ContinueFailure;
	}
	public static int32 Main()
	{
		sIg = true;
		let r = H(.PreFail, null);
		return (int32)(r == .Ignore ? 42 : 3);
	}
}
