// NewBF corlib — System.IO (N7): File, Directory, StreamReader, StreamWriter.
//
// Names and shapes follow upstream Beef's System.IO (BeefLibs corlib, MIT,
// Copyright (c) 2019 BeefyTech LLC) — `File.ReadAllText(path, outText)`,
// `File.WriteAllText(path, text)`, `File.Exists`, `File.Delete`,
// `StreamReader.Open` + `ReadLine(outStr)`, `StreamWriter.Create` +
// `Write` / `WriteLine` — with two NewBF differences: results are
// `Result<bool, FileError>` (upstream `Result<void, …>`; a `void` payload
// does not monomorphize yet, and `case .Ok` / `case .Err(let e)` read the
// same), and `Directory.GetFiles(path, outList)` fills a `List<String>` of
// full paths (the caller owns the strings) where upstream enumerates
// `FileFindEntry`s. Every OS call is a newbf-runtime function (Rust std::fs:
// Win32 on Windows, libc on POSIX); none is a libc name here.
enum FileError {
	case NotFound;
	case AccessDenied;
	case Unknown;
}

class FileIO {
	[LinkName("newbf_file_open")] public static extern int64 Open(char8* p, int32 len, int32 mode);
	[LinkName("newbf_file_read")] public static extern int64 Read(int64 h, char8* buf, int32 cap);
	[LinkName("newbf_file_write")] public static extern int64 Write(int64 h, char8* buf, int32 len);
	[LinkName("newbf_file_close")] public static extern void Close(int64 h);
	[LinkName("newbf_path_kind")] public static extern int32 PathKind(char8* p, int32 len);
	[LinkName("newbf_path_delete")] public static extern int64 Delete(char8* p, int32 len, int32 dir);
	[LinkName("newbf_dir_create")] public static extern int64 CreateDir(char8* p, int32 len);
	[LinkName("newbf_dir_open")] public static extern int64 DirOpen(char8* p, int32 len);
	[LinkName("newbf_dir_next")] public static extern int32 DirNext(int64 h, char8* buf, int32 cap, int32* isDir);
	[LinkName("newbf_dir_close")] public static extern void DirClose(int64 h);

	public static FileError ErrOf(int64 code) {
		if (code == -1) { return FileError.NotFound; }
		if (code == -2) { return FileError.AccessDenied; }
		// Qualified: a bare `.Case` return of a simple enum mis-lowers (N7 journal).
		return FileError.Unknown;
	}
	public static int32 Kind(String path) {
		return FileIO.PathKind(path.Ptr(), (int32)path.Length());
	}
	// Append every entry of `path` whose kind matches (`wantDir`) to `outPaths`
	// as `path/name`.
	public static Result<bool, FileError> List(String path, List<String> outPaths, bool wantDir) {
		int64 h = FileIO.DirOpen(path.Ptr(), (int32)path.Length());
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		char8* buf = Internal.Malloc(1024);
		int32* isDir = Internal.Malloc(4);
		int32 n = FileIO.DirNext(h, buf, 1024, isDir);
		while (n >= 0) {
			if ((isDir[0] != 0) == wantDir) {
				String full = new String();
				full.Append(path);
				if (path.Length() > 0 && path[path.Length() - 1] != '/' && path[path.Length() - 1] != '\\') {
					full.Append('/');
				}
				for (int32 i = 0; i < n; i++) { full.Append(buf[i]); }
				outPaths.Add(full);
			}
			n = FileIO.DirNext(h, buf, 1024, isDir);
		}
		Internal.Free(buf);
		Internal.Free(isDir);
		FileIO.DirClose(h);
		return .Ok(true);
	}
}

class File {
	public static bool Exists(String path) {
		return FileIO.Kind(path) == 1;
	}
	public static Result<bool, FileError> Delete(String path) {
		int64 r = FileIO.Delete(path.Ptr(), (int32)path.Length(), 0);
		if (r < 0) { return .Err(FileIO.ErrOf(r)); }
		return .Ok(true);
	}
	// Append the whole file's text to `outText`.
	public static Result<bool, FileError> ReadAllText(String path, String outText) {
		int64 h = FileIO.Open(path.Ptr(), (int32)path.Length(), 0);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		char8* buf = Internal.Malloc(4096);
		int64 n = FileIO.Read(h, buf, 4096);
		while (n > 0) {
			for (int i = 0; i < n; i++) { outText.Append(buf[i]); }
			n = FileIO.Read(h, buf, 4096);
		}
		Internal.Free(buf);
		FileIO.Close(h);
		if (n < 0) { return .Err(FileIO.ErrOf(n)); }
		return .Ok(true);
	}
	public static Result<bool, FileError> WriteAllText(String path, String text) {
		return File.WriteAllText(path, text, false);
	}
	public static Result<bool, FileError> WriteAllText(String path, String text, bool doAppend) {
		int32 mode = 1;
		if (doAppend) { mode = 2; }
		int64 h = FileIO.Open(path.Ptr(), (int32)path.Length(), mode);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		int64 w = FileIO.Write(h, text.Ptr(), (int32)text.Length());
		FileIO.Close(h);
		if (w < 0) { return .Err(FileIO.ErrOf(w)); }
		return .Ok(true);
	}
}

class Directory {
	public static bool Exists(String path) {
		return FileIO.Kind(path) == 2;
	}
	public static Result<bool, FileError> CreateDirectory(String path) {
		int64 r = FileIO.CreateDir(path.Ptr(), (int32)path.Length());
		if (r < 0) { return .Err(FileIO.ErrOf(r)); }
		return .Ok(true);
	}
	// Remove an empty directory.
	public static Result<bool, FileError> Delete(String path) {
		int64 r = FileIO.Delete(path.Ptr(), (int32)path.Length(), 1);
		if (r < 0) { return .Err(FileIO.ErrOf(r)); }
		return .Ok(true);
	}
	// The files (not directories) directly in `path`, as `path/name`, in the
	// order the OS lists them. The caller owns the added strings.
	public static Result<bool, FileError> GetFiles(String path, List<String> outFiles) {
		return FileIO.List(path, outFiles, false);
	}
	public static Result<bool, FileError> GetDirectories(String path, List<String> outDirs) {
		return FileIO.List(path, outDirs, true);
	}
}

// Line-by-line text input over a file.
class StreamReader {
	int64 mHandle;
	char8* mBuf;
	int mPos;
	int mLen;

	public this() {
		this.mHandle = 0;
		this.mBuf = Internal.Malloc(4096);
		this.mPos = 0;
		this.mLen = 0;
	}
	public ~this() {
		this.Close();
		Internal.Free(this.mBuf);
	}

	public Result<bool, FileError> Open(String path) {
		this.Close();
		int64 h = FileIO.Open(path.Ptr(), (int32)path.Length(), 0);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		this.mHandle = h;
		this.mPos = 0;
		this.mLen = 0;
		return .Ok(true);
	}
	public void Close() {
		if (this.mHandle > 0) {
			FileIO.Close(this.mHandle);
			this.mHandle = 0;
		}
	}

	// Refill the buffer when it is used up; false at end of file.
	bool Fill() {
		if (this.mPos < this.mLen) { return true; }
		if (this.mHandle <= 0) { return false; }
		int64 n = FileIO.Read(this.mHandle, this.mBuf, 4096);
		if (n <= 0) { return false; }
		this.mPos = 0;
		this.mLen = n;
		return true;
	}

	public bool EndOfStream {
		get { return !this.Fill(); }
	}

	// Append the next line (without `\n` / `\r\n`) to `outStr`; `.Err` at end.
	public Result<bool> ReadLine(String outStr) {
		if (!this.Fill()) { return .Err; }
		while (this.Fill()) {
			char8 c = this.mBuf[this.mPos];
			this.mPos = this.mPos + 1;
			if (c == '\n') { return .Ok(true); }
			if (c != '\r') { outStr.Append(c); }
		}
		return .Ok(true);
	}

	// Append the rest of the file to `outStr`.
	public Result<bool> ReadToEnd(String outStr) {
		while (this.Fill()) {
			outStr.Append(this.mBuf[this.mPos]);
			this.mPos = this.mPos + 1;
		}
		return .Ok(true);
	}
}

// Text output to a file.
class StreamWriter {
	int64 mHandle;

	public this() { this.mHandle = 0; }
	public ~this() { this.Close(); }

	// Create (or truncate) `path` for writing.
	public Result<bool, FileError> Create(String path) {
		return this.Open(path, false);
	}
	public Result<bool, FileError> Open(String path, bool doAppend) {
		this.Close();
		int32 mode = 1;
		if (doAppend) { mode = 2; }
		int64 h = FileIO.Open(path.Ptr(), (int32)path.Length(), mode);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		this.mHandle = h;
		return .Ok(true);
	}
	public void Close() {
		if (this.mHandle > 0) {
			FileIO.Close(this.mHandle);
			this.mHandle = 0;
		}
	}

	public Result<bool, FileError> Write(String s) {
		if (this.mHandle <= 0) { return .Err(.Unknown); }
		int64 w = FileIO.Write(this.mHandle, s.Ptr(), (int32)s.Length());
		if (w < 0) { return .Err(FileIO.ErrOf(w)); }
		return .Ok(true);
	}
	public Result<bool, FileError> WriteLine(String s) {
		if (this.Write(s) case .Err(let e)) { return .Err(e); }
		String nl = scope String("\n");
		return this.Write(nl);
	}
	public Result<bool, FileError> Write(String fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		return this.Write(s);
	}
	public Result<bool, FileError> WriteLine(String fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		s.Append('\n');
		return this.Write(s);
	}
}

class Path {
	[LinkName("newbf_temp_dir")] static extern int32 TempDir(char8* buf, int32 cap);

	// Upstream `Path.GetTempPath`: append the OS temp directory, with a
	// trailing separator, to `outPath`.
	public static void GetTempPath(String outPath) {
		char8* buf = Internal.Malloc(1024);
		int32 n = Path.TempDir(buf, 1024);
		for (int32 i = 0; i < n; i++) { outPath.Append(buf[i]); }
		Internal.Free(buf);
	}
}

class Environment {
	[LinkName("newbf_process_id")] static extern int32 Pid();

	public static int32 GetProcessId() { return Environment.Pid(); }
}
