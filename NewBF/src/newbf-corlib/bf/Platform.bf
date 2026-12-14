// NewBF corlib: System.Platform (N47), the part of upstream's Platform.bf (MIT,
// Copyright (c) 2019 BeefyTech LLC) that a POSIX program can have: the types,
// files, the entries of a directory, processes by their number and the ticks.
// Upstream's are C functions of its own runtime; these do the same by NewBF's.
// Left out of a program that does not name it.
//
// (File, Directory and the streams do not go by these: what `Platform.Hook`
// changes is there for those who ask `Platform.Hook` alone.)
static class Platform {
	public const bool IsSingleProcessor = false;

	// What `StaticHook` writes here is in hook_fold.rs of the compiler.
	[StaticHook(typeof(SelfOuter))]
	public struct Hook { }

	public typealias BfpTimeStamp = uint64;

	public enum Result : int32 {
		Ok, UnknownError, InsufficientBuffer, NotSupported, NoResults, InvalidParameter, Locked, AlreadyExists, NotFound,
		ShareError, AccessError, PartialData, TempFileError, Timeout, NotEmpty, PipeListening
	}
	public enum BfpSystemResult : int32 { Ok = 0, UnknownError = 1, TempFileError = 12 }
	public enum BfpProcessResult : int32 { Ok = 0, NotFound = 8, InsufficientBuffer = 2, UnknownError = 1 }
	public enum BfpFileResult : int32 {
		Ok = 0, NoResults = 4, UnknownError = 1, InvalidParameter = 5, Locked = 6, AlreadyExists = 7, NotFound = 8, ShareError = 9,
		AccessError = 10, PartialData = 11, InsufficientBuffer = 2, Timeout = 13, NotEmpty = 14, PipeListening = 15
	}
	public enum BfpFileCreateKind : int32 { CreateAlways, CreateIfNotExists, OpenExisting, OpenAlways }
	public enum BfpFileCreateFlags : int32 {
		None = 0, Read = 1, Write = 2, ShareRead = 4, ShareWrite = 8, ShareDelete = 0x10, Append = 0x20, Truncate = 0x40,
		WriteThrough = 0x80, DeleteOnClose = 0x100, NoBuffering = 0x200, NonBlocking = 0x400, AllowTimeouts = 0x800, Pipe = 0x1000
	}
	public enum BfpFileSeekKind : int32 { Absolute, Relative, FromEnd }
	public enum BfpFileAttributes : int32 {
		None = 0, Normal = 1, Directory = 2, SymLink = 4, Device = 8, ReadOnly = 0x10, Hidden = 0x20, System = 0x40,
		Temporary = 0x80, Offline = 0x100, Encrypted = 0x200, Archive = 0x400
	}
	public enum BfpFindFileFlags : int32 { None = 0, Files = 1, Directories = 2 }

	// (Its address is the file's number.)
	public struct BfpFile { }
	public struct BfpFindFileData { public FileList mList; public int mAt; public int32 mKinds; }
	public struct BfpProcess { public int32 mId; }

	static void Say(BfpFileResult* outResult, BfpFileResult result) { if (outResult != null) { *outResult = result; } }
	static void Say(BfpProcessResult* outResult, BfpProcessResult result) { if (outResult != null) { *outResult = result; } }

	public static bool SetStrHelper(StringView str, char8* outStr, int32* inOutSize, Result* outResult) {
		if (str.Length + 1 > *inOutSize) {
			*inOutSize = (int32)str.Length + 1;
			*outResult = Result.InsufficientBuffer;
			return false;
		}
		*inOutSize = (int32)str.Length + 1;
		Internal.MemCpy(outStr, str.Ptr, str.Length);
		outStr[str.Length] = (char8)0;
		return true;
	}

	// ── files ─────────────────────────────────────────────────────────────
	[StaticHook] public static BfpFile* BfpFile_Create(char8* name, BfpFileCreateKind createKind, BfpFileCreateFlags createFlags, BfpFileAttributes createdFileAttrs, BfpFileResult* outResult) {
		int32 access = (int32)createFlags & 3;
		int32 mode;
		switch (createKind) {
		case .CreateAlways: mode = createFlags.HasFlag(.Append) ? 6 : createFlags.HasFlag(.Truncate) ? 2 : 4;
		case .CreateIfNotExists: mode = 1;
		case .OpenExisting: mode = createFlags.HasFlag(.Truncate) ? 5 : 3;
		case .OpenAlways: mode = 4;
		}
		int64 h = FileIO.OpenAs(name, (int32)Internal.CStrLen(name), mode, access == 0 ? 1 : access);
		Say(outResult, h > 0 ? BfpFileResult.Ok : h == -1 ? BfpFileResult.NotFound : BfpFileResult.UnknownError);
		return h > 0 ? (BfpFile*)(void*)(int)h : null;
	}
	static int64 Num(BfpFile* file) { return (int64)(int)(void*)file; }
	[StaticHook] public static int BfpFile_GetSystemHandle(BfpFile* file) { return (int)Num(file); }
	[StaticHook] public static void BfpFile_Release(BfpFile* file) { if (file != null) { FileIO.Close(Num(file)); } }
	[StaticHook] public static int BfpFile_Write(BfpFile* file, void* buffer, int size, int timeoutMS, BfpFileResult* outResult) {
		int64 n = FileIO.Write(Num(file), (char8*)buffer, (int32)size);
		Say(outResult, n < 0 ? BfpFileResult.UnknownError : n < size ? BfpFileResult.PartialData : BfpFileResult.Ok);
		return n < 0 ? 0 : (int)n;
	}
	[StaticHook] public static int BfpFile_Read(BfpFile* file, void* buffer, int size, int timeoutMS, BfpFileResult* outResult) {
		int64 n = FileIO.Read(Num(file), (char8*)buffer, (int32)size);
		Say(outResult, n < 0 ? BfpFileResult.UnknownError : n < size ? BfpFileResult.PartialData : BfpFileResult.Ok);
		return n < 0 ? 0 : (int)n;
	}
	[StaticHook] public static void BfpFile_Flush(BfpFile* file) { }
	[StaticHook] public static int64 BfpFile_GetFileSize(BfpFile* file) { return FileIO.Size(Num(file)); }
	[StaticHook] public static int64 BfpFile_Seek(BfpFile* file, int64 offset, BfpFileSeekKind seekKind) { return FileIO.Seek(Num(file), offset, (int32)seekKind); }
	[StaticHook] public static void BfpFile_Truncate(BfpFile* file, BfpFileResult* outResult) {
		int64 r = FileIO.Resize(Num(file), FileIO.Seek(Num(file), 0, 1));
		Say(outResult, r < 0 ? BfpFileResult.UnknownError : BfpFileResult.Ok);
	}

	// ── the entries of a directory: `path` ends with the name wanted, which
	// may have `*` in it. ────────────────────────────────────────────────────
	[StaticHook] public static BfpFindFileData* BfpFindFileData_FindFirstFile(char8* path, BfpFindFileFlags flags, BfpFileResult* outResult) {
		StringView all = StringView(path);
		int cut = all.Length;
		while (cut > 0 && all[cut - 1] != '/') { cut--; }
		StringView dir = cut == 0 ? "." : cut == 1 ? "/" : all.Substring(0, cut - 1);
		if (FileIO.Kind(dir) != 2) { Say(outResult, BfpFileResult.NotFound); return null; }
		FileList list = FileEnumerator(dir, (int)flags).mList;
		StringView like = all.Substring(cut);
		for (int i = list.mNames.Count - 1; i >= 0; i--) {
			if (!Fits(list.mNames[i], like)) {
				delete list.mNames[i];
				list.mNames.RemoveAt(i);
				list.mIsDir.RemoveAt(i);
			}
		}
		if (list.mNames.Count == 0) { delete list; Say(outResult, BfpFileResult.NoResults); return null; }
		BfpFindFileData* data = new BfpFindFileData();
		data.mList = list;
		data.mAt = 0;
		Say(outResult, BfpFileResult.Ok);
		return data;
	}
	static bool Fits(StringView name, StringView like) {
		if (like == "*" || like == "*.*" || like.IsEmpty) { return true; }
		int n = 0, l = 0, star = -1, from = 0;
		while (n < name.Length) {
			if (l < like.Length && (like[l] == '?' || like[l] == name[n]) && like[l] != '*') { n++; l++; }
			else if (l < like.Length && like[l] == '*') { star = l++; from = n; }
			else if (star >= 0) { l = star + 1; n = ++from; }
			else { return false; }
		}
		while (l < like.Length && like[l] == '*') { l++; }
		return l == like.Length;
	}
	[StaticHook] public static bool BfpFindFileData_FindNextFile(BfpFindFileData* findData) {
		findData.mAt++;
		return findData.mAt < findData.mList.mNames.Count;
	}
	[StaticHook] public static void BfpFindFileData_GetFileName(BfpFindFileData* findData, char8* outName, int32* inOutNameSize, BfpFileResult* outResult) {
		String name = findData.mList.mNames[findData.mAt];
		int32 room = *inOutNameSize;
		*inOutNameSize = (int32)name.Length + 1;
		if (room < name.Length + 1) { Say(outResult, BfpFileResult.InsufficientBuffer); return; }
		Internal.MemCpy(outName, name.CStr(), name.Length + 1);
		Say(outResult, BfpFileResult.Ok);
	}
	static void PathOf(BfpFindFileData* findData, String outPath) {
		outPath.Append(findData.mList.mDir);
		outPath.Append('/');
		outPath.Append(findData.mList.mNames[findData.mAt]);
	}
	static uint64 WrittenAt(BfpFindFileData* findData) {
		String path = scope String();
		PathOf(findData, path);
		return BfpFile_GetTime_LastWrite(path.CStr());
	}
	[LinkName("newbf_path_time")] static extern int64 PathTime(char8* path, int32 len);
	/// As 100 ns since 1601; 0 where there is none.
	[StaticHook] public static uint64 BfpFile_GetTime_LastWrite(char8* path) {
		int64 ticks = PathTime(path, (int32)Internal.CStrLen(path));
		return ticks < 0 ? 0 : (uint64)(ticks - 504911232000000000L);
	}
	// (A POSIX file has no more than the time it was last written.)
	[StaticHook] public static BfpTimeStamp BfpFindFileData_GetTime_LastWrite(BfpFindFileData* findData) { return WrittenAt(findData); }
	[StaticHook] public static BfpTimeStamp BfpFindFileData_GetTime_Created(BfpFindFileData* findData) { return WrittenAt(findData); }
	[StaticHook] public static BfpTimeStamp BfpFindFileData_GetTime_Access(BfpFindFileData* findData) { return WrittenAt(findData); }
	[StaticHook] public static BfpFileAttributes BfpFindFileData_GetFileAttributes(BfpFindFileData* findData) {
		return findData.mList.mIsDir[findData.mAt] ? BfpFileAttributes.Directory : BfpFileAttributes.Normal;
	}
	[StaticHook] public static int64 BfpFindFileData_GetFileSize(BfpFindFileData* findData) {
		String path = scope String();
		PathOf(findData, path);
		int64 h = FileIO.OpenAs(path.Ptr, (int32)path.Length, 3, 1);
		if (h <= 0) { return 0; }
		int64 n = FileIO.Size(h);
		FileIO.Close(h);
		return n;
	}
	[StaticHook] public static void BfpFindFileData_Release(BfpFindFileData* findData) {
		delete findData.mList;
		delete findData;
	}

	// ── the system, and processes ─────────────────────────────────────────
	public static uint32 BfpSystem_TickCount() { return (uint32)Environment.TickCount; }
	public static int32 BfpProcess_GetCurrentId() { return Environment.GetProcessId(); }
	public static BfpProcess* BfpProcess_GetById(char8* machineName, int32 processId, BfpProcessResult* outResult) {
		if (ProcessIO.There(processId) != 1) { Say(outResult, BfpProcessResult.NotFound); return null; }
		BfpProcess* p = new BfpProcess();
		p.mId = processId;
		Say(outResult, BfpProcessResult.Ok);
		return p;
	}
	public static void BfpProcess_Release(BfpProcess* process) { delete process; }
	public static int32 BfpProcess_GetProcessId(BfpProcess* process) { return process.mId; }
	public static bool BfpProcess_WaitFor(BfpProcess* process, int waitMS, int* outExitCode, BfpProcessResult* outResult) {
		Process p = scope Process();
		Say(outResult, BfpProcessResult.Ok);
		if (p.GetProcessById(process.mId) case .Err) { return true; }
		return p.WaitFor(waitMS);
	}
}

// Of a type or a method: see hook_fold.rs.
struct StaticHookAttribute : Attribute {
	public this() { }
	public this(Type srcType) { }
	public this(Type srcType, Type destType) { }
}
