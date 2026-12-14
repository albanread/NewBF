// NewBF corlib — System.Diagnostics' processes (N46), after upstream's
// Process.bf, ProcessStartInfo.bf and SpawnedProcess.bf (Copyright (c) 2019
// BeefyTech LLC, MIT). Left out of a program that names none.
static class ProcessIO {
	[LinkName("newbf_process_start")] public static extern int64 Start(char8* file, int32 fileLen, char8* args, int32 argsLen, char8* dir, int32 dirLen, char8* env, int32 envLen, int32 flags);
	[LinkName("newbf_process_stream")] public static extern int64 End(int64 h, int32 which);
	[LinkName("newbf_process_wait")] public static extern int32 Wait(int64 h, int32 ms, int64* code);
	[LinkName("newbf_process_kill")] public static extern int32 Kill(int64 h);
	[LinkName("newbf_process_number")] public static extern int64 Number(int64 h);
	[LinkName("newbf_process_free")] public static extern void Free(int64 h);
	[LinkName("newbf_process_there")] public static extern int32 There(int32 id);
}

// A process by its number.
class Process {
	int32 mId;

	public int32 Id { get { return this.mId; } }
	public static int32 CurrentId { get { return Environment.GetProcessId(); } }
	public bool IsAttached { get { return this.mId > 0; } }
	public void Dispose() { this.mId = 0; }
	public Result<void> GetProcessById(int32 processId) {
		this.mId = 0;
		if (ProcessIO.There(processId) != 1) { return .Err; }
		this.mId = processId;
		return .Ok;
	}
	// Whether it ended within so many milliseconds (-1: however long).
	public bool WaitFor(int waitMS = -1) {
		if (this.mId <= 0) { return true; }
		int32 from = (int32)Environment.TickCount;
		while (ProcessIO.There(this.mId) == 1) {
			if (waitMS >= 0 && (int)((int32)Environment.TickCount - from) >= waitMS) { return false; }
			Thread.Sleep(5);
		}
		return true;
	}
}

class ProcessStartInfo {
	bool mUseShellExecute = true;
	bool mRedirectStandardInput = false;
	bool mRedirectStandardOutput = false;
	bool mRedirectStandardError = false;
	bool mCreateNoWindow = false;
	bool mActivateWindow = false;
	public bool ErrorDialog;

	String mFileName = new String() ~ delete _;
	String mArguments = new String() ~ delete _;
	String mDirectory = new String() ~ delete _;
	String mVerb = new String("Open") ~ delete _;

	public Dictionary<String, String> mEnvironmentVariables;

	public this() { }
	public this(Process process) { }
	public ~this() {
		Dictionary<String, String> all = this.mEnvironmentVariables;
		if (all != null) {
			for (let kv in all) {
				delete kv.key;
				delete kv.value;
			}
			delete all;
		}
	}

	// Whether a shell runs `file arguments` (so that `*`, `|` and `&&` are the
	// shell's), as upstream where this is not told otherwise.
	public bool UseShellExecute { get { return this.mUseShellExecute; } set { this.mUseShellExecute = value; } }
	public bool RedirectStandardInput { get { return this.mRedirectStandardInput; } set { this.mRedirectStandardInput = value; } }
	public bool RedirectStandardOutput { get { return this.mRedirectStandardOutput; } set { this.mRedirectStandardOutput = value; } }
	public bool RedirectStandardError { get { return this.mRedirectStandardError; } set { this.mRedirectStandardError = value; } }
	public bool CreateNoWindow { get { return this.mCreateNoWindow; } set { this.mCreateNoWindow = value; } }
	public bool ActivateWindow { get { return this.mActivateWindow; } set { this.mActivateWindow = value; } }

	public void GetFileName(String outFileName) { outFileName.Append(this.mFileName); }
	public void SetFileNameAndArguments(StringView string) {
		if (string.StartsWith('"')) {
			int endPos = string.IndexOf('"', 1);
			if (endPos != -1) {
				this.SetFileName(StringView(string.Ptr + 1, endPos - 1));
				int from = Math.Min(endPos + 2, string.Length);
				this.SetArguments(StringView(string.Ptr + from, string.Length - from));
				return;
			}
		}
		int spacePos = string.IndexOf(' ');
		if (spacePos != -1) {
			this.SetFileName(StringView(string.Ptr, spacePos));
			this.SetArguments(StringView(string.Ptr + spacePos + 1, string.Length - spacePos - 1));
			return;
		}
		this.SetFileName(string);
	}
	public void SetFileName(StringView fileName) { this.mFileName.Set(fileName); }
	public void SetWorkingDirectory(StringView fileName) { this.mDirectory.Set(fileName); }
	public void SetArguments(StringView arguments) { this.mArguments.Set(arguments); }
	public void SetVerb(StringView verb) { this.mVerb.Set(verb); }
	// One more variable than this program has.
	public void AddEnvironmentVariable(StringView key, StringView value) {
		if (this.mEnvironmentVariables == null) {
			Dictionary<String, String> all = new Dictionary<String, String>();
			Environment.GetEnvironmentVariables(all);
			this.mEnvironmentVariables = all;
		}
		Environment.SetEnvironmentVariable(this.mEnvironmentVariables, key, value);
	}
}

// A process that this program starts.
class SpawnedProcess {
	// (Upstream's `KillChildren` is not here.)
	public enum KillFlags { None = 0 }

	int64 mSpawn;
	int64 mExitCode;
	bool mIsDone;

	public this() { }
	public ~this() { this.Close(); }

	// Waits until it ends.
	public int ExitCode {
		get {
			if (!this.mIsDone) { this.WaitFor(-1); }
			return this.mExitCode;
		}
	}
	public bool HasExited {
		get {
			if (!this.mIsDone) { this.WaitFor(0); }
			return this.mIsDone;
		}
	}
	public int ProcessId {
		get {
			if (this.mSpawn == 0) { return -1; }
			return ProcessIO.Number(this.mSpawn);
		}
	}

	// `.Err` too where there is no such program (upstream's POSIX says `.Ok`
	// and the new process ends with 255).
	public Result<void> Start(ProcessStartInfo startInfo) {
		this.Close();
		this.mIsDone = false;
		this.mExitCode = 0;
		int32 flags = 0;
		if (startInfo.RedirectStandardInput) { flags |= 1; }
		if (startInfo.RedirectStandardOutput) { flags |= 2; }
		if (startInfo.RedirectStandardError) { flags |= 4; }
		if (startInfo.UseShellExecute) { flags |= 8; }
		String env = scope String();
		Dictionary<String, String> all = startInfo.mEnvironmentVariables;
		if (all != null) {
			flags |= 16;
			for (let kv in all) {
				env.Append(kv.key);
				env.Append('=');
				env.Append(kv.value);
				env.Append('\0', 1);
			}
		}
		String file = startInfo.mFileName;
		String args = startInfo.mArguments;
		String dir = startInfo.mDirectory;
		int64 h = ProcessIO.Start(file.Ptr, (int32)file.Length, args.Ptr, (int32)args.Length, dir.Ptr, (int32)dir.Length, env.Ptr, (int32)env.Length, flags);
		if (h <= 0) { return .Err; }
		this.mSpawn = h;
		return .Ok;
	}

	Result<void> Attach(FileStream stream, int32 which, bool reads) {
		int64 h = ProcessIO.End(this.mSpawn, which);
		if (h <= 0) { return .Err; }
		stream.Close();
		stream.mHandle = h;
		stream.mReads = reads;
		stream.mWrites = !reads;
		return .Ok;
	}
	// The stream is this program's end of the pipe from now on. Each is given
	// once, and only where the start info redirects it.
	public Result<void> AttachStandardInput(FileStream stream) { return this.Attach(stream, 0, false); }
	public Result<void> AttachStandardOutput(FileStream stream) { return this.Attach(stream, 1, true); }
	public Result<void> AttachStandardError(FileStream stream) { return this.Attach(stream, 2, true); }

	// Whether it has ended, within so many milliseconds (-1: however long).
	public bool WaitFor(int waitMS = -1) {
		if (this.mSpawn == 0 || this.mIsDone) { return true; }
		if (ProcessIO.Wait(this.mSpawn, (int32)waitMS, &this.mExitCode) == 0) { return false; }
		this.mIsDone = true;
		return true;
	}
	// Forgets it; it goes on.
	public void Close() {
		if (this.mSpawn != 0) { ProcessIO.Free(this.mSpawn); }
		this.mSpawn = 0;
	}
	public void Kill(int32 exitCode = 0, KillFlags killFlags = .None) {
		if (this.mSpawn != 0) { ProcessIO.Kill(this.mSpawn); }
	}
}
