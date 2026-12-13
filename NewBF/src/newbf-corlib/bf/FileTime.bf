// NewBF corlib — when a file was last written (N43), as upstream's
// `File.GetLastWriteTime`. Left out of a program that does not name it.
extension File {
	[LinkName("newbf_path_time")] static extern int64 PathTime(char8* path, int32 len);

	public static Result<DateTime> GetLastWriteTimeUtc(StringView path) {
		int64 ticks = File.PathTime(path.Ptr, (int32)path.Length);
		if (ticks < 0) { return .Err; }
		return .Ok(DateTime(ticks, DateTimeKind.Utc));
	}
	public static Result<DateTime> GetLastWriteTime(StringView path) {
		if (File.GetLastWriteTimeUtc(path) case .Ok(let t)) { return .Ok(t.ToLocalTime()); }
		return .Err;
	}
}
