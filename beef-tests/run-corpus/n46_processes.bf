// expect: 42
// N46: SpawnedProcess, ProcessStartInfo, Process: the three streams, the exit code,
// the folder, the variables, a shell, and many at once. No program but /bin/sh and
// what it has in itself, and tr: a small system has no /bin/pwd and no /bin/cat.
using System;
using System.IO;
using System.Diagnostics;
using System.Threading;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

class Program {
	static int32 sSum;
	static void All(FileStream s, String to) {
		StreamReader r = scope .(s, null, false, 4096);
		r.ReadToEnd(to).IgnoreError();
	}
	static int Run(StringView line, String outText) {
		ProcessStartInfo info = scope .();
		info.UseShellExecute = false;
		info.RedirectStandardOutput = true;
		info.SetFileNameAndArguments(line);
		SpawnedProcess p = scope .();
		if (p.Start(info) case .Err) return -100;
		FileStream f = scope .();
		p.AttachStandardOutput(f).IgnoreError();
		All(f, outText);
		return p.ExitCode;
	}
	static int32 Main() {
		String cwd = Directory.GetCurrentDirectory(.. scope .());
		{
			ProcessStartInfo info = scope .();
			info.UseShellExecute = false;
			info.RedirectStandardOutput = true;
			info.SetFileName("/bin/sh");
			info.SetArguments("-c pwd");
			info.SetWorkingDirectory("/");
			SpawnedProcess p = scope .();
			if (p.Start(info) case .Err) Out.Line("no start");
			FileStream f = scope .();
			if (p.AttachStandardOutput(f) case .Err) Out.Line("no out");
			String t = scope .();
			All(f, t);
			t.Trim();
			Out.LineF("{} {} {}", t, p.ExitCode, Directory.GetCurrentDirectory(.. scope .()) == cwd);
		}
		{
			ProcessStartInfo info = scope .();
			info.UseShellExecute = false;
			info.SetFileName("/bin/sh");
			info.SetArguments("-c pwd");
			info.SetWorkingDirectory("/nonexistent_bf_spawn_test_dir");
			SpawnedProcess p = scope .();
			Out.Line(p.Start(info) case .Err);
			info.SetWorkingDirectory("");
			info.SetFileName("/no/such/program");
			Out.Line(p.Start(info) case .Err);
			Out.Line(p.ProcessId);
		}
		// All three streams.
		{
			ProcessStartInfo info = scope .();
			info.UseShellExecute = false;
			info.RedirectStandardInput = true;
			info.RedirectStandardOutput = true;
			info.RedirectStandardError = true;
			info.SetFileName("/bin/sh");
			info.SetArguments("-c \"tr a-z A-Z; echo err >&2; exit 7\"");
			SpawnedProcess p = scope .();
			Out.Line(p.Start(info) case .Ok);
			FileStream si = scope .();
			FileStream so = scope .();
			FileStream se = scope .();
			Out.Line(p.AttachStandardInput(si) case .Ok);
			Out.Line(p.AttachStandardOutput(so) case .Ok);
			Out.Line(p.AttachStandardError(se) case .Ok);
			Out.Line(p.AttachStandardError(se) case .Ok);
			Out.Line(p.HasExited);
			si.WriteStrUnsized("hello").IgnoreError();
			si.Close().IgnoreError();
			String o = scope .();
			All(so, o);
			String e = scope .();
			All(se, e);
			e.Trim();
			Out.LineF("{} {} {} {}", o, e, p.ExitCode, p.HasExited);
		}
		// One that does not end by itself: what is written to it after it has
		// ended is an error.
		{
			ProcessStartInfo info = scope .();
			info.UseShellExecute = false;
			info.RedirectStandardInput = true;
			info.SetFileName("/bin/sh");
			info.SetArguments("-c \"read x\"");
			SpawnedProcess p = scope .();
			if (p.Start(info) case .Err) { Console.WriteLine("no start of sh, to wait for its input"); return 2; }
			FileStream si = scope .();
			p.AttachStandardInput(si).IgnoreError();
			Out.Line(p.WaitFor(50));
			Process by = scope .();
			Out.Line(by.GetProcessById((int32)p.ProcessId) case .Ok);
			Out.Line(by.Id == p.ProcessId && by.Id != Process.CurrentId);
			p.Kill();
			Out.Line(p.WaitFor());
			Out.Line(p.ExitCode);
			Out.Line(si.TryWrite(.((uint8*)"abc", 3)) case .Err);
			Out.Line(by.WaitFor(1000));
			Out.Line(by.GetProcessById(by.Id) case .Err);
		}
		// Its variables, and a shell.
		{
			ProcessStartInfo info = scope .();
			info.RedirectStandardOutput = true;
			info.AddEnvironmentVariable("BF_WORD", "a b=c");
			info.SetFileName("echo");
			info.SetArguments("\"<$BF_WORD>\" | tr a-c A-C && exit 3");
			SpawnedProcess p = scope .();
			if (p.Start(info) case .Err) { Console.WriteLine("no start of a shell"); return 3; }
			FileStream so = scope .();
			p.AttachStandardOutput(so).IgnoreError();
			String o = scope .();
			All(so, o);
			o.Trim();
			Out.LineF("{} {}", o, p.ExitCode);
			String none = scope .();
			Out.Line(Environment.GetEnvironmentVariable("BF_WORD", none) case .Err);
		}
		// More than a pipe holds.
		String big = scope .();
		int code = Run("/bin/sh -c \"i=0; while [ $i -lt 20000 ]; do echo line $i; i=$((i+1)); done\"", big);
		int lines = 0;
		for (let l in big.Split('\n')) if (l.Length > 0) lines++;
		Out.LineF("{} {} {}", code, lines, big.Length);
		// Many at once, from threads.
		List<Thread> ts = scope .();
		for (int i < 8) {
			Thread t = new Thread(new () => {
				for (int k < 5) {
					String o = scope .();
					int c = Run(scope String()..AppendF("/bin/sh -c \"echo {}; exit {}\"", i * 10 + k, k), o);
					o.Trim();
					if (c == k && o == (i * 10 + k).ToString(.. scope .())) Interlocked.Increment(ref sSum);
				}
			});
			ts.Add(t);
			t.Start(false);
		}
		for (let t in ts) { t.Join(); delete t; }
		Out.Line(sSum);
		return Out.Is(
		"/ 0 True\n" +
		"True\n" +
		"True\n" +
		"-1\n" +
		"True\n" +
		"True\n" +
		"True\n" +
		"True\n" +
		"False\n" +
		"False\n" +
		"HELLO err 7 True\n" +
		"False\n" +
		"True\n" +
		"True\n" +
		"True\n" +
		"137\n" +
		"True\n" +
		"True\n" +
		"True\n" +
		"<A B=C> 3\n" +
		"True\n" +
		"0 20000 208890\n" +
		"40\n") ? 42 : 1;
	}
}
