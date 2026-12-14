// NewBF corlib: what is seldom asked of System.IO (N47), after upstream's
// IO/File.bf, IO/Directory.bf and IO/FileStream.bf (MIT, Copyright (c) 2019
// BeefyTech LLC). Left out of a program that names none of it.
enum FileAttributes {
	None = 0, Normal = 1, Directory = 2, SymLink = 4, Device = 8, ReadOnly = 0x10, Hidden = 0x20, System = 0x40,
	Temporary = 0x80, Offline = 0x100, Encrypted = 0x200, Archive = 0x400
}

// (No FileStream of ours has a buffer.)
class UnbufferedFileStream : FileStream { }

extension Directory {
	[LinkName("newbf_dir_enter")] static extern int64 EnterDir(char8* path, int32 len);

	public static Result<void, FileError> SetCurrentDirectory(StringView path) {
		int64 r = Directory.EnterDir(path.Ptr, (int32)path.Length);
		if (r < 0) { return .Err(.OpenError(FileIO.ErrOf(r))); }
		return .Ok;
	}
}

extension File {
	[LinkName("newbf_path_readonly")] static extern int64 ReadOnlyPath(char8* path, int32 len, int32 set);

	// Of the attributes a POSIX file has `ReadOnly` alone (nobody may write it);
	// the others are left as they are.
	public static Result<void, FileError> SetAttributes(StringView path, FileAttributes attr) {
		int64 r = File.ReadOnlyPath(path.Ptr, (int32)path.Length, attr.HasFlag(FileAttributes.ReadOnly) ? 1 : 0);
		if (r < 0) { return .Err(.OpenError(FileIO.ErrOf(r))); }
		return .Ok;
	}
	public static Result<FileAttributes> GetAttributes(StringView path) {
		int64 r = File.ReadOnlyPath(path.Ptr, (int32)path.Length, -1);
		if (r < 0) { return .Err; }
		FileAttributes a = FileIO.Kind(path) == 2 ? FileAttributes.Directory : FileAttributes.Normal;
		if (r == 1) { a |= FileAttributes.ReadOnly; }
		return a;
	}
}
