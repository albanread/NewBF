// NewBF corlib — more of System.IO (N43), after upstream's IO/File.bf,
// IO/Path.bf and IO/StreamReader.bf (Copyright (c) 2019 BeefyTech LLC, MIT).
// Left out of a program that names none of it.
extension File {
	[LinkName("newbf_path_move")] static extern int64 MovePath(char8* from, int32 fromLen, char8* to, int32 toLen);

	// Appends the file's bytes.
	public static Result<void, FileError> ReadAll(StringView path, List<uint8> outData) {
		int64 h = FileIO.Open(path.Ptr, (int32)path.Length, 0);
		if (h <= 0) { return .Err(.OpenError(FileIO.ErrOf(h))); }
		uint8* buf = Internal.Malloc(8192);
		int64 n = FileIO.Read(h, (char8*)buf, 8192);
		while (n > 0) {
			outData.AddRange(Span<uint8>(buf, n));
			n = FileIO.Read(h, (char8*)buf, 8192);
		}
		Internal.Free(buf);
		FileIO.Close(h);
		if (n < 0) { return .Err(.ReadError(.Unknown)); }
		return .Ok;
	}
	public static Result<void> WriteAll(StringView path, Span<uint8> data, bool doAppend = false) {
		if (File.WriteAllText(path, StringView((char8*)data.Ptr, data.Length), doAppend) case .Err) { return .Err; }
		return .Ok;
	}
	public static Result<void> WriteAllLines(StringView path, List<String> lines, bool doAppend = false) {
		String text = scope String();
		for (let l in lines) { text.Append(l); text.Append('\n'); }
		if (File.WriteAllText(path, text, doAppend) case .Err) { return .Err; }
		return .Ok;
	}
	public static Result<void> WriteAllLines(StringView path, List<StringView> lines, bool doAppend = false) {
		String text = scope String();
		for (let l in lines) { text.Append(l); text.Append('\n'); }
		if (File.WriteAllText(path, text, doAppend) case .Err) { return .Err; }
		return .Ok;
	}
	// Over a file of that name.
	public static Result<void, FileError> Move(StringView fromPath, StringView toPath) {
		int64 r = File.MovePath(fromPath.Ptr, (int32)fromPath.Length, toPath.Ptr, (int32)toPath.Length);
		if (r < 0) { return .Err(.OpenError(FileIO.ErrOf(r))); }
		return .Ok;
	}
	public static Result<void, FileError> Copy(StringView fromPath, StringView toPath, bool overwrite = true) {
		if (!overwrite && FileIO.Kind(toPath) != 0) { return .Err(.Unknown); }
		List<uint8> data = scope List<uint8>();
		if (File.ReadAll(fromPath, data) case .Err(let e)) { return .Err(e); }
		if (File.WriteAll(toPath, Span<uint8>(data.Ptr, data.Count)) case .Err) { return .Err(.WriteError(.Unknown)); }
		return .Ok;
	}
}

extension StreamReader {
	// `for (let line in reader.Lines)`: each a `Result<StringView>`, good until
	// the next.
	public LineReader Lines { get { return LineReader(this); } }
}

struct LineReader : IEnumerator<Result<StringView>> {
	StreamReader mStreamReader;
	String mCurrentLine;

	public this(StreamReader streamReader) {
		mStreamReader = streamReader;
		mCurrentLine = new String();
	}
	public Result<StringView> Current { get { return .Ok(StringView(mCurrentLine)); } }
	public bool MoveNext() mut {
		mCurrentLine.Clear();
		return !(mStreamReader.ReadLine(mCurrentLine) case .Err);
	}
	public void Dispose() mut {
		delete mCurrentLine;
		mCurrentLine = null;
	}
	public Result<Result<StringView>> GetNext() mut {
		if (!MoveNext()) { return .Err; }
		return .Ok(this.Current);
	}
}

extension Path {
	// The way from the directory `curDir` to `fullPath`.
	public static void GetRelativePath(StringView fullPath, StringView curDir, String outRelPath) {
		StringView from = curDir;
		StringView to = fullPath;
		if (IsPathRooted(from) != IsPathRooted(to)) { outRelPath.Set(fullPath); return; }
		while (true) {
			int a = 0;
			while (a < from.Length && !IsSep(from[a])) { a++; }
			int b = 0;
			while (b < to.Length && !IsSep(to[b])) { b++; }
			if (from.IsEmpty || b == to.Length || from.Substring(0, a) != to.Substring(0, b)) { break; }
			from = from.Substring(Math.Min(a + 1, from.Length));
			to = to.Substring(b + 1);
		}
		String up = scope String();
		for (int i = 0; i < from.Length; i++) {
			if (!IsSep(from[i]) && (i + 1 == from.Length || IsSep(from[i + 1]))) { up.Append("../"); }
		}
		up.Append(to);
		outRelPath.Set(up);
	}
	// The name of a new empty file in the temp directory.
	public static Result<void> GetTempFileName(String outPath) {
		int start = outPath.Length;
		for (int i = 0; i < 10000; i++) {
			outPath.RemoveToEnd(start);
			Path.GetTempPath(outPath);
			outPath.AppendF("bf{}_{}.tmp", Environment.GetProcessId(), i);
			StringView name = outPath.Substring(start);
			int64 h = FileIO.OpenAs(name.Ptr, (int32)name.Length, 1, 2);
			if (h > 0) {
				FileIO.Close(h);
				return .Ok;
			}
		}
		return .Err;
	}
	public static bool HasExtension(StringView path) { return GetExtension(path, scope String()); }
	public static bool IsDirectorySeparatorChar(char8 c) { return IsSep(c); }
}

extension Directory {
	public static Result<void, FileError> Move(StringView fromPath, StringView toPath) { return File.Move(fromPath, toPath); }
}
