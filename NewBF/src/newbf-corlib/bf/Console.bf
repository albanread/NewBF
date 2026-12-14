// NewBF corlib — Console: text output through the runtime's console seam.
//
// `newbf_console_write` (newbf-runtime) is unbuffered and length-based on
// every platform — GetStdHandle + WriteFile on Windows, write(2) on fd 1 on
// POSIX — so output is captured correctly when stdout is a pipe or file. The
// JIT binds it as an absolute symbol; AOT links it from the runtime staticlib.
// N38: `Console.Out` / `Console.Error` (upstream's are StreamWriters).
struct ConsoleStream {
	[LinkName("newbf_console_write_error")]
	static extern void WriteError(void* buffer, int32 bytes);

	bool mIsError;

	public this(bool isError) { mIsError = isError; }
	// (N47: each answers whether it went well, as upstream's.)
	public Result<void> Write(String s) {
		if (mIsError) { ConsoleStream.WriteError(s.Ptr(), (int32)s.Length()); } else { Console.Write(s); }
		return .Ok;
	}
	public Result<void> WriteLine(String s) { Write(s); return Write("\n"); }
	public Result<void> WriteLine() { return Write("\n"); }
	public Result<void> Write(StringView fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		return Write(s);
	}
	public Result<void> WriteLine(StringView fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		return WriteLine(s);
	}
}

class Console {
	public static ConsoleStream Out { get { return ConsoleStream(false); } }
	public static ConsoleStream Error { get { return ConsoleStream(true); } }

	[LinkName("newbf_console_write")]
	public static extern void ConsoleWrite(void* buffer, int32 bytes);

	[LinkName("newbf_console_write_line")]
	static extern void ConsoleWriteLine(void* buffer, int32 bytes);

	static void WriteBytes(void* buffer, int32 bytes) {
		Console.ConsoleWrite(buffer, bytes);
	}

	public static void Write(String s) {
		if (s === null) { return; }
		Console.WriteBytes(s.Ptr(), s.Length());
	}

	public static void WriteLine() {
		Console.Write("\n");
	}

	// N41: in one call, so that no other thread's text comes between.
	public static void WriteLine(String s) {
		if (s === null) { Console.Write("\n"); return; }
		Console.ConsoleWriteLine(s.Ptr(), s.Length());
	}

	// Decimal rendering of an int, printed with a trailing newline. Selected
	// over WriteLine(String) by the argument's type (overload resolution). The
	// decimal formatting itself lives in String.Append(int).
	public static void WriteLine(int n) {
		String s = new String();
		s.Append(n);
		Console.WriteLine(s);
		delete s;
	}

	// N35: a float or double as its shortest round-trip text.
	public static void WriteLine(float f) {
		WriteLine(scope $"{f}");
	}
	public static void WriteLine(double d) {
		WriteLine(scope $"{d}");
	}

	// Print a bool as `True`/`False` with a trailing newline. Selected over the
	// int/String overloads by the argument's type.
	public static void WriteLine(bool b) {
		Console.WriteLine(b ? (String)"True" : (String)"False");
	}

	// N37: `Write(x)` / `WriteLine(x)` of a value whose type has a text of its
	// own (an enum, a char): what `{}` gives.
	static void WriteArg(FormatArg a, bool line) {
		String s = scope String();
		NumberFormat.AppendArg(s, a);
		if (line) { s.Append('\n'); }
		Console.Write(s);
	}

	// N37: as `WriteLine` of them (an int was taken for a String).
	public static void Write(int n) {
		Console.Write(scope $"{n}");
	}
	public static void Write(uint64 n) {
		Console.Write(scope $"{n}");
	}
	public static void WriteLine(uint64 n) {
		Console.WriteLine(scope $"{n}");
	}
	public static void Write(float f) {
		Console.Write(scope $"{f}");
	}
	public static void Write(double d) {
		Console.Write(scope $"{d}");
	}
	public static void Write(bool b) {
		Console.Write(scope $"{b}");
	}

	// N7: composite formatting (Format.bf), upstream's `Write(fmt, args)`.
	public static void Write(StringView fmt, params FormatArg[] args) {
		String s = new String();
		NumberFormat.AppendFormat(s, fmt, args);
		Console.Write(s);
		delete s;
	}
	public static void WriteLine(StringView fmt, params FormatArg[] args) {
		String s = new String();
		NumberFormat.AppendFormat(s, fmt, args);
		Console.WriteLine(s);
		delete s;
	}

	[LinkName("newbf_console_read_byte")]
	static extern int32 ReadByte();

	// N7: upstream `Console.ReadLine(String strBuffer)`: append one line of
	// standard input (without its `\n` / `\r\n`); `.Err` at end of input.
	public static Result<bool> ReadLine(String strBuffer) {
		int32 c = Console.ReadByte();
		if (c < 0) { return .Err; }
		while (c >= 0 && c != 10) {
			if (c != 13) { strBuffer.Append((char8)c); }
			c = Console.ReadByte();
		}
		return .Ok(true);
	}
}
