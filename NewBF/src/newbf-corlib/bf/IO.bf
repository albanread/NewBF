// NewBF corlib — System.IO (N7): File, Directory, StreamReader, StreamWriter.
//
// Names and shapes follow upstream Beef's System.IO (BeefLibs corlib, MIT,
// Copyright (c) 2019 BeefyTech LLC) — `File.ReadAllText(path, outText)`,
// `File.WriteAllText(path, text)`, `File.Exists`, `File.Delete`,
// `StreamReader.Open` + `ReadLine(outStr)`, `StreamWriter.Create` +
// `Write` / `WriteLine` — and N43 so do the results: `Result<void, FileError>`
// where upstream's is that or a `Platform.BfpFileResult`. Of its own it has
// `Directory.GetFiles(path, outList)`, which fills a `List<String>` of full
// paths (the caller owns the strings). What fewer programs use is in
// FileMore.bf. Every OS call is a newbf-runtime function (Rust std::fs: Win32
// on Windows, libc on POSIX); none is a libc name here.
enum FileOpenError { Unknown, NotFound, NotFile, SharingViolation }
enum FileReadError { Unknown, Timeout }
enum FileWriteError { Unknown, Timeout }
enum FileError {
	case Unknown;
	case OpenError(FileOpenError);
	case ReadError(FileReadError);
	case WriteError(FileWriteError);
	case SeekError;
	case PipeListening;
}

class FileIO {
	[LinkName("newbf_file_open")] public static extern int64 Open(char8* p, int32 len, int32 mode);
	[LinkName("newbf_file_read")] public static extern int64 Read(int64 h, char8* buf, int32 cap);
	[LinkName("newbf_file_write")] public static extern int64 Write(int64 h, char8* buf, int32 len);
	[LinkName("newbf_file_close")] public static extern void Close(int64 h);
	[LinkName("newbf_file_open_as")] public static extern int64 OpenAs(char8* p, int32 len, int32 mode, int32 access);
	[LinkName("newbf_file_seek")] public static extern int64 Seek(int64 h, int64 to, int32 from);
	[LinkName("newbf_file_size")] public static extern int64 Size(int64 h);
	[LinkName("newbf_file_resize")] public static extern int64 Resize(int64 h, int64 size);
	[LinkName("newbf_path_kind")] public static extern int32 PathKind(char8* p, int32 len);
	[LinkName("newbf_path_delete")] public static extern int64 Delete(char8* p, int32 len, int32 dir);
	[LinkName("newbf_dir_create")] public static extern int64 CreateDir(char8* p, int32 len);
	[LinkName("newbf_dir_open")] public static extern int64 DirOpen(char8* p, int32 len);
	[LinkName("newbf_dir_next")] public static extern int32 DirNext(int64 h, char8* buf, int32 cap, int32* isDir);
	[LinkName("newbf_dir_close")] public static extern void DirClose(int64 h);

	public static FileOpenError ErrOf(int64 code) {
		if (code == -1) { return .NotFound; }
		return .Unknown;
	}
	public static int32 Kind(StringView path) {
		return FileIO.PathKind(path.Ptr, (int32)path.Length);
	}
	// Append every entry of `path` whose kind matches (`wantDir`) to `outPaths`
	// as `path/name`.
	public static Result<void, FileError> List(StringView path, List<String> outPaths, bool wantDir) {
		int64 h = FileIO.DirOpen(path.Ptr, (int32)path.Length);
		if (h <= 0) { return .Err(.OpenError(FileIO.ErrOf(h))); }
		char8* buf = Internal.Malloc(1024);
		int32* isDir = Internal.Malloc(4);
		int32 n = FileIO.DirNext(h, buf, 1024, isDir);
		while (n >= 0) {
			if ((isDir[0] != 0) == wantDir) {
				String full = new String();
				full.Append(path);
				if (path.Length > 0 && path[path.Length - 1] != '/' && path[path.Length - 1] != '\\') {
					full.Append('/');
				}
				full.Append(StringView(buf, n));
				outPaths.Add(full);
			}
			n = FileIO.DirNext(h, buf, 1024, isDir);
		}
		Internal.Free(buf);
		Internal.Free(isDir);
		FileIO.DirClose(h);
		return .Ok;
	}
}

class File {
	public static bool Exists(StringView path) {
		return FileIO.Kind(path) == 1;
	}
	// (N43: a file that is not there is as good as deleted, as upstream.)
	public static Result<void, FileError> Delete(StringView path) {
		int64 r = FileIO.Delete(path.Ptr, (int32)path.Length, 0);
		if (r < -1) { return .Err(.OpenError(FileIO.ErrOf(r))); }
		return .Ok;
	}
	// Append the whole file's text to `outText`.
	// N38: `\r\n` reads as `\n` unless `preserveLineEnding` (upstream's rule).
	public static Result<void, FileError> ReadAllText(StringView path, String outText, bool preserveLineEnding) {
		int start = outText.Length;
		if (ReadAllText(path, outText) case .Err(let e)) { return .Err(e); }
		if (!preserveLineEnding) {
			String text = scope String(outText, start, outText.Length - start);
			outText.RemoveToEnd(start);
			for (let c in text.RawChars) { if (c != '\r') { outText.Append(c); } }
		}
		return .Ok;
	}
	public static Result<void, FileError> ReadAllText(StringView path, String outText) {
		int64 h = FileIO.Open(path.Ptr, (int32)path.Length, 0);
		if (h <= 0) { return .Err(.OpenError(FileIO.ErrOf(h))); }
		char8* buf = Internal.Malloc(4096);
		int64 n = FileIO.Read(h, buf, 4096);
		// (N47: without the mark of UTF-8, as upstream's reader.)
		int from = n >= 3 && (uint8)buf[0] == 0xEF && (uint8)buf[1] == 0xBB && (uint8)buf[2] == 0xBF ? 3 : 0;
		while (n > 0) {
			outText.Append(StringView(buf + from, n - from));
			from = 0;
			n = FileIO.Read(h, buf, 4096);
		}
		Internal.Free(buf);
		FileIO.Close(h);
		if (n < 0) { return .Err(.ReadError(.Unknown)); }
		return .Ok;
	}
	public static Result<void, FileError> WriteAllText(StringView path, StringView text) {
		return File.WriteAllText(path, text, false);
	}
	public static Result<void, FileError> WriteAllText(StringView path, StringView text, bool doAppend) {
		int32 mode = 1;
		if (doAppend) { mode = 2; }
		int64 h = FileIO.Open(path.Ptr, (int32)path.Length, mode);
		if (h <= 0) { return .Err(.OpenError(FileIO.ErrOf(h))); }
		int64 w = FileIO.Write(h, text.Ptr, (int32)text.Length);
		FileIO.Close(h);
		if (w < 0) { return .Err(.WriteError(.Unknown)); }
		return .Ok;
	}
}

class Directory {
	public static bool Exists(StringView path) {
		return FileIO.Kind(path) == 2;
	}
	public static Result<void, FileError> CreateDirectory(StringView path) {
		int64 r = FileIO.CreateDir(path.Ptr, (int32)path.Length);
		if (r < 0) { return .Err(.OpenError(FileIO.ErrOf(r))); }
		return .Ok;
	}
	// Remove an empty directory.
	public static Result<void, FileError> Delete(StringView path) {
		int64 r = FileIO.Delete(path.Ptr, (int32)path.Length, 1);
		if (r < 0) { return .Err(.OpenError(FileIO.ErrOf(r))); }
		return .Ok;
	}
	// The files (not directories) directly in `path`, as `path/name`, in the
	// order the OS lists them. The caller owns the added strings.
	public static Result<void, FileError> GetFiles(StringView path, List<String> outFiles) {
		return FileIO.List(path, outFiles, false);
	}
	public static Result<void, FileError> GetDirectories(StringView path, List<String> outDirs) {
		return FileIO.List(path, outDirs, true);
	}

	// N38: upstream's enumerators: `for (let e in Directory.EnumerateFiles(dir))`
	// with `e.GetFileName(outStr)` and `e.GetFilePath(outStr)`.
	public static FileEnumerator Enumerate(StringView path) { return FileEnumerator(path, 3); }
	public static FileEnumerator EnumerateFiles(StringView path) { return FileEnumerator(path, 1); }
	public static FileEnumerator EnumerateDirectories(StringView path) { return FileEnumerator(path, 2); }

	public static void GetCurrentDirectory(String outPath) { Path.Known(1, outPath); }

	// Delete `path` and all it holds.
	public static Result<void, FileError> DelTree(StringView path) {
		if (path.Length <= 2) { return .Err(.Unknown); }
		if (path[0] != '/' && path[0] != '\\' && path[1] != ':') { return .Err(.Unknown); }
		for (let e in Directory.EnumerateDirectories(path)) {
			String p = scope String();
			e.GetFilePath(p);
			if (DelTree(p) case .Err(let err)) { return .Err(err); }
		}
		for (let e in Directory.EnumerateFiles(path)) {
			String p = scope String();
			e.GetFilePath(p);
			if (File.Delete(p) case .Err(let err)) { return .Err(err); }
		}
		Directory.Delete(path);
		return .Ok;
	}
}

// N38: one entry of a directory; good until the loop goes on.
struct FileFindEntry {
	FileList mList;
	int mIndex;

	public this(FileList list, int index) { this.mList = list; this.mIndex = index; }
	public bool IsDirectory { get { return this.mList.mIsDir[this.mIndex]; } }
	public void GetFileName(String outName) { outName.Append(this.mList.mNames[this.mIndex]); }
	public void GetFilePath(String outPath) {
		outPath.Append(this.mList.mDir);
		if (this.mList.mDir.Length > 0 && this.mList.mDir[this.mList.mDir.Length - 1] != '/') { outPath.Append('/'); }
		outPath.Append(this.mList.mNames[this.mIndex]);
	}
}

// The names of a directory, read at once: deleting what the loop is at is safe.
class FileList {
	public String mDir = new String() ~ delete _;
	public List<String> mNames = new List<String>();
	public List<bool> mIsDir = new List<bool>() ~ delete _;

	public ~this() {
		for (let n in this.mNames) { delete n; }
		delete this.mNames;
	}
}

struct FileEnumerator : IEnumerator<FileFindEntry> {
	FileList mList;
	int mIndex;

	// `want`: 1 files, 2 directories, 3 both.
	public this(StringView path, int want) {
		this.mList = new FileList();
		this.mIndex = -1;
		this.mList.mDir.Append(path);
		int64 h = FileIO.DirOpen(path.Ptr, (int32)path.Length);
		if (h > 0) {
			char8* buf = Internal.Malloc(1024);
			int32 isDir = 0;
			int32 n = FileIO.DirNext(h, buf, 1024, &isDir);
			while (n >= 0) {
				if ((want & (isDir != 0 ? 2 : 1)) != 0) {
					this.mList.mNames.Add(new String(StringView(buf, n)));
					this.mList.mIsDir.Add(isDir != 0);
				}
				n = FileIO.DirNext(h, buf, 1024, &isDir);
			}
			Internal.Free(buf);
			FileIO.DirClose(h);
		}
	}
	public bool MoveNext() mut {
		this.mIndex = this.mIndex + 1;
		return this.mIndex < this.mList.mNames.Count;
	}
	public FileFindEntry Current { get { return FileFindEntry(this.mList, this.mIndex); } }
	public Result<FileFindEntry> GetNext() mut {
		if (!MoveNext()) { return .Err; }
		return .Ok(Current);
	}
	public void Dispose() { delete this.mList; }
}

// Line-by-line text input over a file, or (N43) over a Stream.
class StreamReader {
	int64 mHandle;
	Stream mStream;
	public bool mOwnsStream;
	// N47: whether the mark of UTF-8 (EF BB BF) at the start is passed over.
	protected bool mDetect;
	protected TextCoding mCoding;
	char8* mBuf;
	int mPos;
	int mLen;

	public this() { this.mBuf = Internal.Malloc(4096); }
	public this(Stream stream) : this() { this.mStream = stream; }
	// (The buffer's size is ours. No encoding is UTF-8.)
	public this(Stream stream, TextCoding encoding, bool detectEncodingFromByteOrderMarks, int32 bufferSize, bool ownsStream = false) : this() {
		this.mStream = stream;
		this.mOwnsStream = ownsStream;
		this.mCoding = encoding;
		this.mDetect = detectEncodingFromByteOrderMarks;
	}
	public ~this() {
		this.Close();
		Internal.Free(this.mBuf);
	}

	public Result<void, FileOpenError> Open(StringView path) {
		this.Close();
		int64 h = FileIO.Open(path.Ptr, (int32)path.Length, 0);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		this.mHandle = h;
		this.mDetect = true;
		this.mPos = 0;
		this.mLen = 0;
		return .Ok;
	}
	public void Close() {
		if (this.mHandle > 0) {
			FileIO.Close(this.mHandle);
			this.mHandle = 0;
		}
		if (this.mOwnsStream) { delete this.mStream; }
		this.mStream = null;
	}
	/// N43: frees the stream, whoever owns it, as upstream's does.
	public void Dispose() {
		delete this.mStream;
		this.mStream = null;
		this.Close();
	}

	// Refill the buffer when it is used up; false at end of file.
	bool Fill() {
		if (this.mPos < this.mLen) { return true; }
		int64 n = 0;
		if (this.mCoding != null) {
			n = this.mCoding.Get(this.mStream, this.mBuf);
		} else if (this.mStream != null) {
			if (this.mStream.TryRead(Span<uint8>((uint8*)this.mBuf, 4096)) case .Ok(let got)) { n = got; }
		} else if (this.mHandle > 0) {
			n = FileIO.Read(this.mHandle, this.mBuf, 4096);
		}
		if (n <= 0) { return false; }
		this.mPos = 0;
		this.mLen = n;
		if (this.mDetect) {
			this.mDetect = false;
			if (n >= 3 && (uint8)this.mBuf[0] == 0xEF && (uint8)this.mBuf[1] == 0xBB && (uint8)this.mBuf[2] == 0xBF) {
				this.mPos = 3;
				return this.Fill();
			}
		}
		return true;
	}

	public bool EndOfStream {
		get { return !this.Fill(); }
	}

	// Append the next line (without `\n` / `\r\n`) to `outStr`; `.Err` at end.
	public Result<void> ReadLine(String outStr) {
		if (!this.Fill()) { return .Err; }
		while (this.Fill()) {
			int at = this.mPos;
			while (at < this.mLen && this.mBuf[at] != '\n' && this.mBuf[at] != '\r') { at++; }
			outStr.Append(StringView(this.mBuf + this.mPos, at - this.mPos));
			this.mPos = at;
			if (at < this.mLen) {
				this.mPos++;
				if (this.mBuf[at] == '\r' && this.Fill() && this.mBuf[this.mPos] == '\n') { this.mPos++; }
				return .Ok;
			}
		}
		return .Ok;
	}

	// Append the rest of the file to `outStr`.
	public Result<void> ReadToEnd(String outStr) {
		while (this.Fill()) {
			outStr.Append(StringView(this.mBuf + this.mPos, this.mLen - this.mPos));
			this.mPos = this.mLen;
		}
		return .Ok;
	}

	public Result<char8> Peek() {
		if (!this.Fill()) { return .Err; }
		return .Ok(this.mBuf[this.mPos]);
	}
	public Result<char8> Read() {
		if (!this.Fill()) { return .Err; }
		this.mPos++;
		return .Ok(this.mBuf[this.mPos - 1]);
	}
}

// N47: what a StreamReader and a StreamWriter ask of an encoding that is not
// UTF-8 (Encoding.bf, which only a program that names one has).
abstract class TextCoding {
	public abstract Result<void> Put(StreamWriter to, StringView str);
	// Text from `from`, of at most 4096 bytes; 0 at the end.
	public abstract int Get(Stream from, char8* buf);
}

// N38: bytes in and out; N41: ported from upstream's IO/Stream.bf (Copyright
// (c) 2019 BeefyTech LLC, MIT), without its asynchronous half.
abstract class Stream {
	public enum SeekKind { Absolute, Relative, FromEnd }

	public abstract int64 Position { get; set; }
	public abstract int64 Length { get; }
	public abstract bool CanRead { get; }
	public abstract bool CanWrite { get; }
	public bool IsEmpty { get { return Length == 0; } }

	// (Upstream has the absolute kind only, and stops at another.)
	public virtual Result<void> Seek(int64 pos, SeekKind seekKind = .Absolute) {
		if (seekKind != .Absolute) { Runtime.FatalError("Stream.Seek takes an absolute position"); }
		Position = pos;
		return .Ok;
	}
	public abstract Result<int> TryRead(Span<uint8> data);
	// (N47: upstream's FileStream alone waits no longer than that, at a pipe.)
	public virtual Result<int, FileError> TryRead(Span<uint8> data, int timeoutMS) {
		if (TryRead(data) case .Ok(let n)) { return .Ok(n); }
		return .Err(.ReadError(.Unknown));
	}
	public abstract Result<int> TryWrite(Span<uint8> data);
	public abstract Result<void> Close();
	public virtual Result<void> Flush() { return .Ok; }
	public virtual Result<void> SetLength(int64 length) { return .Err; }

	// What comes next, without moving on.
	public Result<T> Peek<T>() where T : struct {
		T val = ?;
		int size = 0;
		if (TryRead(Span<uint8>((uint8*)&val, sizeof(T))) case .Ok(let n)) { size = n; } else { return .Err; }
		Position = Position - size;
		if (size != sizeof(T)) { return .Err; }
		return .Ok(val);
	}
	public Result<T> Read<T>() where T : struct {
		T val = ?;
		if (TryRead(Span<uint8>((uint8*)&val, sizeof(T))) case .Ok(let n)) {
			if (n == sizeof(T)) { return .Ok(val); }
		}
		return .Err;
	}
	public Result<void> Write<T>(T value) where T : struct {
		T val = value;
		return All(Span<uint8>((uint8*)&val, sizeof(T)));
	}
	public Result<void> Write(StringView s) { return All(Span<uint8>((uint8*)s.Ptr, s.Length)); }
	public Result<void> Write(Span<uint8> data) { return All(data); }
	Result<void> All(Span<uint8> data) {
		if (TryWrite(data) case .Ok(let n)) {
			if (n == data.Length) { return .Ok; }
		}
		return .Err;
	}
	public void Skip(int64 count) { Seek(Position + count, .Absolute); }
	// `count` bytes of one value.
	public void Write(uint8 byte, int64 count) {
		for (int64 i = 0; i < count; i++) {
			uint8 b = byte;
			if (TryWrite(Span<uint8>(&b, 1)) case .Err) { return; }
		}
	}

	// A text: its length as an `int32`, then its bytes.
	public Result<void> WriteStrSized32(StringView val) {
		if (Write<int32>((int32)val.Length) case .Err) { return .Err; }
		return WriteStrUnsized(val);
	}
	public Result<void> WriteBytesSized32(Span<uint8> val) {
		if (Write<int32>((int32)val.Length) case .Err) { return .Err; }
		return All(val);
	}
	public Result<void> WriteStrUnsized(StringView val) { return All(Span<uint8>((uint8*)val.Ptr, val.Length)); }
	public Result<void> ReadStrSized32(int size, String output) {
		if (size < 0) { return .Err; }
		for (int i = 0; i < size; i++) {
			uint8 b = 0;
			switch (TryRead(Span<uint8>(&b, 1))) {
			case .Ok(let n): if (n == 0) { return .Ok; }
			case .Err: return .Err;
			}
			output.Append((char8)b);
		}
		return .Ok;
	}
	public Result<void> ReadStrSized32(String output) {
		if (Read<int32>() case .Ok(let size)) { return ReadStrSized32(size, output); }
		return .Err;
	}
	// Up to a 0, which is read and left out.
	public Result<void> ReadStrC(String output) {
		while (true) {
			if (Read<char8>() case .Ok(let c)) {
				if (c == '\0') { return .Ok; }
				output.Append(c);
			} else { return .Err; }
		}
	}

	// On to a multiple of `alignSize`, writing zeros past the end.
	public void Align(int alignSize) {
		int64 pos = Position;
		int64 length = Length;
		int64 wantPos = (pos + alignSize - 1) / alignSize * alignSize;
		if (pos == wantPos) { return; }
		if (wantPos < length) { Position = wantPos; return; }
		if (length > pos) { Position = length; pos = length; }
		Write(0, wantPos - pos);
	}
	public virtual Result<int> CopyTo(Stream destStream) {
		uint8[4096] buffer = ?;
		int totalBytes = 0;
		while (true) {
			int readBytes = 0;
			if (TryRead(Span<uint8>(&buffer[0], 4096)) case .Ok(let n)) { readBytes = n; } else { return .Err; }
			if (readBytes <= 0) { return .Ok(totalBytes); }
			if (destStream.TryWrite(Span<uint8>(&buffer[0], readBytes)) case .Err) { return .Err; }
			totalBytes += readBytes;
		}
	}
}

// N42: as upstream's (Copyright (c) 2019 BeefyTech LLC, MIT), without the
// buffer: how a file is opened, and a place in it that can be changed.
enum FileMode : int32 {
	CreateNew = 1,
	Create = 2,
	Open = 3,
	OpenOrCreate = 4,
	Truncate = 5,
	Append = 6
}
enum FileAccess {
	Read = 1,
	Write = 2,
	ReadWrite = 3
}
enum FileShare : int32 {
	None = 0,
	Read = 1,
	Write = 2,
	ReadWrite = 3,
	Delete = 4,
	Inheritable = 0x10
}

class FileStream : Stream {
	int64 mHandle;
	bool mReads;
	bool mWrites;

	public ~this() { this.Close(); }
	Result<void, FileOpenError> OpenAs(StringView path, int32 mode, int32 access) {
		this.Close();
		int64 h = FileIO.OpenAs(path.Ptr, (int32)path.Length, mode, access);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		this.mHandle = h;
		this.mReads = (access & 1) != 0;
		this.mWrites = (access & 2) != 0;
		return .Ok;
	}
	// An empty file of that name, to write and to read.
	public Result<void, FileOpenError> Create(StringView path) { return OpenAs(path, 2, 3); }
	public Result<void, FileOpenError> Create(StringView path, FileAccess access) { return OpenAs(path, 2, (int32)access); }
	// A file that is there: to read and to write, or where that is not allowed
	// to read.
	public Result<void, FileOpenError> Open(StringView path) {
		if (OpenAs(path, 3, 3) case .Err(let e)) {
			if (e == .NotFound) { return .Err(e); }
			return OpenAs(path, 3, 1);
		}
		return .Ok;
	}
	public Result<void, FileOpenError> Open(StringView path, FileAccess access) { return OpenAs(path, 3, (int32)access); }
	public Result<void, FileOpenError> Open(StringView path, FileMode mode, FileAccess access) {
		return OpenAs(path, (int32)mode, (int32)access);
	}
	// N47: (a POSIX file is shared whatever is said.)
	public Result<void, FileOpenError> Open(StringView path, FileAccess access, FileShare share, int bufferSize = 4096) { return OpenAs(path, 3, (int32)access); }
	public Result<void, FileOpenError> Open(StringView path, FileMode mode, FileAccess access, FileShare share, int bufferSize = 4096) {
		return OpenAs(path, (int32)mode, (int32)access);
	}
	public override Result<void> Close() {
		if (this.mHandle > 0) { FileIO.Close(this.mHandle); }
		this.mHandle = 0;
		return .Ok;
	}
	public override int64 Position {
		get {
			if (this.mHandle <= 0) { return 0; }
			return FileIO.Seek(this.mHandle, 0, 1);
		}
		set { FileIO.Seek(this.mHandle, value, 0); }
	}
	public override int64 Length {
		get {
			if (this.mHandle <= 0) { return 0; }
			return FileIO.Size(this.mHandle);
		}
	}
	public override Result<void> Seek(int64 pos, SeekKind seekKind = .Absolute) {
		int32 from = 0;
		if (seekKind == .Relative) { from = 1; }
		if (seekKind == .FromEnd) { from = 2; }
		if (FileIO.Seek(this.mHandle, pos, from) < 0) { return .Err; }
		return .Ok;
	}
	public override Result<void> SetLength(int64 length) {
		if (FileIO.Resize(this.mHandle, length) < 0) { return .Err; }
		return .Ok;
	}
	public override bool CanRead { get { return this.mHandle > 0 && this.mReads; } }
	public override bool CanWrite { get { return this.mHandle > 0 && this.mWrites; } }
	public override Result<int> TryRead(Span<uint8> data) {
		int64 n = FileIO.Read(this.mHandle, (char8*)data.Ptr, (int32)data.Length);
		if (n < 0) { return .Err; }
		return .Ok(n);
	}
	public override Result<int> TryWrite(Span<uint8> data) {
		int64 n = FileIO.Write(this.mHandle, (char8*)data.Ptr, (int32)data.Length);
		if (n < 0) { return .Err; }
		return .Ok(n);
	}
}

// Text output to a file, or (N38) to a Stream someone else owns.
class StreamWriter {
	int64 mHandle;
	Stream mStream;

	public bool AutoFlush;
	public bool mOwnsStream;
	protected TextCoding mCoding;
	public Stream BaseStream { get { return this.mStream; } }

	public this() { this.mHandle = 0; }
	public this(Stream stream, TextCoding encoding, int bufferSize, bool ownsStream = false) {
		this.mStream = stream;
		this.mOwnsStream = ownsStream;
		this.mCoding = encoding;
	}
	public ~this() { this.Close(); if (this.mOwnsStream) { delete this.mStream; } }

	// (A file is written at once; a stream may keep some.)
	public void Flush() { if (this.mStream != null) { this.mStream.Flush(); } }

	// Create (or truncate) `path` for writing.
	public Result<void, FileOpenError> Create(StringView path) {
		return this.Open(path, false);
	}
	public Result<void, FileOpenError> Open(StringView path, bool doAppend) {
		this.Close();
		int32 mode = 1;
		if (doAppend) { mode = 2; }
		int64 h = FileIO.Open(path.Ptr, (int32)path.Length, mode);
		if (h <= 0) { return .Err(FileIO.ErrOf(h)); }
		this.mHandle = h;
		return .Ok;
	}
	public void Close() {
		if (this.mHandle > 0) {
			FileIO.Close(this.mHandle);
			this.mHandle = 0;
		}
	}

	public Result<void> PutBytes(uint8* data, int n) {
		if (this.mStream != null) { return this.mStream.TryWrite(Span<uint8>(data, n)) case .Ok ? .Ok : .Err; }
		if (this.mHandle <= 0 || FileIO.Write(this.mHandle, (char8*)data, (int32)n) < 0) { return .Err; }
		return .Ok;
	}
	public Result<void> Write(StringView s) {
		if (this.mCoding != null) { return this.mCoding.Put(this, s); }
		if (this.mStream != null) { return this.mStream.WriteStrUnsized(s); }
		if (this.mHandle <= 0) { return .Err; }
		if (FileIO.Write(this.mHandle, s.Ptr, (int32)s.Length) < 0) { return .Err; }
		return .Ok;
	}
	public Result<void> WriteLine() { return this.Write("\n"); }
	public Result<void> WriteLine(StringView s) {
		if (this.Write(s) case .Err) { return .Err; }
		return this.Write("\n");
	}
	public Result<void> Write(StringView fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		return this.Write(s);
	}
	public Result<void> WriteLine(StringView fmt, params FormatArg[] args) {
		String s = scope String();
		NumberFormat.AppendFormat(s, fmt, args);
		s.Append('\n');
		return this.Write(s);
	}
}

// N38: after upstream's IO/Path.bf (Copyright (c) 2019 BeefyTech LLC, MIT).
class Path {
	[LinkName("newbf_known_path")] static extern int32 KnownPath(int32 which, char8* buf, int32 cap);

	// 0 the temp directory, 1 the current directory, 2 this program's file.
	public static void Known(int32 which, String outPath) {
		char8* buf = Internal.Malloc(4096);
		int32 n = Path.KnownPath(which, buf, 4096);
		outPath.Append(StringView(buf, n));
		Internal.Free(buf);
	}

	public const char8 DirectorySeparatorChar = '/';
	public const char8 AltDirectorySeparatorChar = '\\';

	static bool IsSep(char8 c) { return c == '/' || c == '\\'; }
	static int NameStart(StringView path) {
		int i = path.Length;
		while (i > 0 && !IsSep(path[i - 1]) && path[i - 1] != ':') { i--; }
		return i;
	}

	// Upstream `Path.GetTempPath`: append the OS temp directory, with a
	// trailing separator, to `outPath`.
	public static void GetTempPath(String outPath) { Path.Known(0, outPath); }

	public static void GetFileName(StringView path, String outName) {
		outName.Append(path.Substring(NameStart(path)));
	}
	// The directory of `path`, without its last separator (the root keeps it).
	public static Result<void> GetDirectoryPath(StringView path, String outDir) {
		int i = NameStart(path);
		if (i == 0) { return .Err; }
		while (i > 1 && IsSep(path[i - 1]) && path[i - 2] != ':') { i--; }
		outDir.Append(path.Substring(0, i));
		return .Ok;
	}
	public static void GetFileNameWithoutExtension(StringView path, String outName) {
		StringView name = path.Substring(NameStart(path));
		int dot = name.LastIndexOf('.');
		outName.Append(dot > 0 ? name.Substring(0, dot) : name);
	}
	// With its dot; false when there is none.
	public static bool GetExtension(StringView path, String outExt) {
		StringView name = path.Substring(NameStart(path));
		int dot = name.LastIndexOf('.');
		if (dot < 0 || dot == name.Length - 1) { return false; }
		outExt.Append(name.Substring(dot));
		return true;
	}
	public static void ChangeExtension(StringView path, StringView ext, String outPath) {
		int at = NameStart(path);
		int dot = path.Substring(at).LastIndexOf('.');
		outPath.Append(dot < 0 ? path : path.Substring(0, at + dot));
		outPath.Append(ext);
	}
	public static bool IsPathRooted(StringView path) {
		return path.Length >= 1 && IsSep(path[0]) || path.Length >= 2 && path[1] == ':';
	}
	public static void Combine(String target, params StringView[] components) { InternalCombine(target, params components); }
	public static void InternalCombine(String target, params StringView[] components) {
		for (let a in components) {
			if (target.Length > 0 && !IsSep(target[target.Length - 1])) { target.Append('/'); }
			target.Append(a);
		}
	}
	// `relPath` as seen from the directory `relTo`, its `.` and `..` worked out.
	public static void GetAbsolutePath(StringView relPath, StringView relTo, String outPath) {
		String rel = scope String(relPath);
		String from = scope String(relTo);
		if (IsPathRooted(rel)) { outPath.Append(rel); return; }
		String r = scope String(from);
		for (let part in StringSplitEnumerator(rel, '/')) {
			if (part == "." || part.IsEmpty) { continue; }
			if (part == "..") {
				while (r.Length > 0 && IsSep(r[r.Length - 1])) { r.RemoveToEnd(r.Length - 1); }
				r.RemoveToEnd(NameStart(r));
				continue;
			}
			Combine(r, part);
		}
		outPath.Append(r);
	}
	public static void GetFullPath(StringView path, String outPath) {
		Path.GetAbsolutePath(path, Directory.GetCurrentDirectory(.. scope String()), outPath);
	}
}

class Environment {
	[LinkName("newbf_process_id")] static extern int32 Pid();
	[LinkName("newbf_tick_micros")] static extern int64 Micros();

	public const String NewLine = "\n";

	public static int32 GetProcessId() { return Environment.Pid(); }
	public static uint32 TickCount { get { return (uint32)(Environment.Micros() / 1000); } }
	// N38: this program's own file (in `run`, the compiler's).
	public static void GetExecutableFilePath(String outPath) { Path.Known(2, outPath); }
}
