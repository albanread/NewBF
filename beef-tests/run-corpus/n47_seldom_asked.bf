// expect: 42
// N47: what upstream's own tools ask of the corlib and few other programs do:
// strings that refer to a text, UTF-8 by hand, the handlers of errors, and
// `fallthrough` from the last case.
using System;
using System.IO;
using System.Text;
using System.Diagnostics;
using System.Collections;

class Program
{
	static int sAsked;
	static int sFailed;

	static Runtime.ErrorHandlerResult Handle(Runtime.ErrorStage stage, Runtime.Error error)
	{
		if (let e = error as Runtime.AssertError)
		{
			if (stage == .PreFail && e.mError == "not now")
			{
				sAsked++;
				return .Ignore;
			}
		}
		sFailed++;
		return .ContinueFailure;
	}

	static int Steps(int n)
	{
		int r = 0;
		switch (n)
		{
		case 1:
			r += 1;
			fallthrough;
		case 2:
			r += 10;
			fallthrough;
		}
		switch (n)
		{
		case 2:
			r += 100;
			fallthrough;
		default:
			r += 1000;
		}
		return r;
	}

	public static int32 Main()
	{
		int32 wrong = 0;

		// A string over a text of another's, moved along and cut short.
		String parts = scope String();
		String view = scope String();
		view.Reference("one two three");
		while (!view.IsEmpty)
		{
			int end = view.IndexOf(' ');
			if (end < 0)
				end = view.Length;
			parts.Append(view.Substring(0, end));
			parts.Append('|');
			view.AdjustPtr(Math.Min(end + 1, view.Length));
		}
		if (parts != "one|two|three|")
			wrong |= 1;

		// The buffer goes from one to the other.
		String from = scope String("a text that is moved");
		char8* at = from.Ptr;
		String to = scope String("x");
		from.MoveTo(to);
		if (to.Ptr != at || to != "a text that is moved" || !from.IsEmpty)
			wrong |= 2;
		from.Append("again");
		to.MoveTo(from, true);
		if (from != "a text that is moved" || to != from || to.Ptr != from.Ptr)
			wrong |= 2;

		char8* room = to.PrepareBuffer(0);
		char8* three = from.PrepareBuffer(3);
		Internal.MemCpy(three, "!?.".Ptr, 3);
		if (room != null || !from.EndsWith("moved!?."))
			wrong |= 4;

		String made = null;
		String.NewOrSet!(made, "first");
		String first = made;
		String.NewOrSet!(made, "second");
		if ((Object)first != (Object)made || made != "second" || String.Empty.Length != 0)
			wrong |= 8;
		delete made;

		String ended = scope String("four", .NullTerminate);
		if (Internal.CStrLen(ended.Ptr) != 4)
			wrong |= 16;

		// Two bytes, three, four; and the first of two alone.
		char8[8] buf = ?;
		int total = 0;
		char32[3] marks = .('\u{E9}', '\u{20AC}', '\u{1F600}');
		for (let c in marks)
		{
			int n = UTF8.Encode(c, .(&buf, 8));
			let (back, len) = UTF8.Decode(&buf, n);
			if (back != c || len != n)
				wrong |= 32;
			total = total * 10 + n;
		}
		if (total != 234)
			wrong |= 32;
		if (!(UTF8.TryDecode("\u{E9}".Ptr, 1) case .Err(.BufferTooSmall(2))))
			wrong |= 32;
		let (c, at2, len) = "a\u{E9}b".GetChar32WithBacktrack(2);
		if (c != '\u{E9}' || at2 != 1 || len != 2)
			wrong |= 64;

		Runtime.AddErrorHandler(new => Handle);
		Runtime.Assert(1 > 2, "not now");
		if (sAsked != 1 || sFailed != 0)
			wrong |= 128;

		if (Steps(1) != 1011 || Steps(2) != 1110 || Steps(3) != 1000)
			wrong |= 256;
		return wrong == 0 ? 42 : (wrong > 255 ? 1 : wrong);
	}
}
