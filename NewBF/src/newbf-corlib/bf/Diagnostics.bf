// NewBF corlib — System.Diagnostics and System.Threading (N38): Debug,
// Stopwatch and Thread.Sleep. Stopwatch is ported from Beef's corlib
// (Diagnostics/Stopwatch.bf), which contains portions of code released by
// Microsoft under the MIT licence.
// Left out of a program that names none of them.
static class Debug {
	public static void Assert(bool cond) { if (!cond) { Runtime.FatalError("Assert failed"); } }
	public static void Assert(bool cond, String msg) { if (!cond) { Runtime.FatalError(msg); } }
	public static void FatalError(String msg) { Runtime.FatalError(msg); }
	public static void Write(String s) { Console.Error.Write(s); }
	public static void WriteLine(String s) { Console.Error.WriteLine(s); }
	public static void WriteLine() { Console.Error.WriteLine(); }
	public static void Write(StringView fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		Console.Error.Write(s);
	}
	public static void WriteLine(StringView fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		Console.Error.WriteLine(s);
	}
}

class Stopwatch {
	[LinkName("newbf_tick_micros")] static extern int64 Ticks();

	int64 elapsed;
	int64 startTimeStamp;
	bool isRunning;

	public this() { }
	public this(bool startNow) { if (startNow) { Start(); } }

	public static Stopwatch StartNew() { return new Stopwatch(true); }
	public static int64 GetTimestamp() { return Ticks(); }

	public void Start() {
		if (!isRunning) {
			startTimeStamp = Ticks();
			isRunning = true;
		}
	}
	public void Stop() {
		if (isRunning) {
			elapsed += Ticks() - startTimeStamp;
			isRunning = false;
		}
	}
	public void Reset() {
		elapsed = 0;
		isRunning = false;
		startTimeStamp = 0;
	}
	public void Restart() {
		elapsed = 0;
		startTimeStamp = Ticks();
		isRunning = true;
	}
	public bool IsRunning { get { return isRunning; } }
	public int64 ElapsedMicroseconds { get { return isRunning ? elapsed + (Ticks() - startTimeStamp) : elapsed; } }
	public int64 ElapsedMilliseconds { get { return ElapsedMicroseconds / 1000; } }
}

class Thread {
	[LinkName("newbf_sleep_ms")] static extern void SleepMs(int32 ms);

	public static void Sleep(int32 ms) { SleepMs(ms); }
}
