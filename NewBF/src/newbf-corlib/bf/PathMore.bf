// NewBF corlib: what is seldom asked of System.IO.Path and Directory
// (N47). `Path` is upstream's IO/Path.bf, the rest is after its
// IO/Directory.bf (MIT, Copyright (c) 2019 BeefyTech LLC). Left
// out of a program that names none of it.
extension Environment {
#if BF_PLATFORM_WINDOWS || BF_PLATFORM_MACOS
	public const bool IsFileSystemCaseSensitive = false;
#else
	public const bool IsFileSystemCaseSensitive = true;
#endif
}

extension Path {
	protected const int32 MaxPath = 260;

	public enum CompareKind
	{
		/// Character for character; the paths must already use DirectorySeparatorChar.
		Strict,
		/// Either separator, repeated or trailing separators, and "." / ".." components.
		Lenient
	}

	enum RootKind
	{
		Relative,
		Rooted,
		UNC
	}

	// The whole path, with no `.` or `..` in it. (Upstream's has besides the
	// letters as the directories have them.)
	public static void GetActualPathName(StringView inPath, String outPath) {
		Path.GetFullPath(inPath, outPath);
	}

	public static bool Equals(StringView filePathA, StringView filePathB)
	{
	    Runtime.Assert(!filePathA.Contains(Path.AltDirectorySeparatorChar));
	    Runtime.Assert(!filePathB.Contains(Path.AltDirectorySeparatorChar));
	    return filePathA.Equals(filePathB, !Environment.IsFileSystemCaseSensitive);
	}

	/// Lexical only: the file system is not consulted, so links are not resolved.
	public static bool Equals(StringView filePathA, StringView filePathB, CompareKind compareKind)
	{
		if (compareKind == .Strict)
			return Equals(filePathA, filePathB);

		var pathA = filePathA;
		var pathB = filePathB;
		bool ignoreCase = !Environment.IsFileSystemCaseSensitive;
		let rootA = TakeRoot(ref pathA, var driveA);
		let rootB = TakeRoot(ref pathB, var driveB);
		if ((rootA != rootB) || (!driveA.Equals(driveB, ignoreCase)))
			return false;

		int parentsA = 0;
		int parentsB = 0;
		while (true)
		{
			bool hasA = TakeLastComponent(ref pathA, ref parentsA, var componentA);
			bool hasB = TakeLastComponent(ref pathB, ref parentsB, var componentB);
			if (hasA != hasB)
				return false;
			if (!hasA)
				break;
			if (!componentA.Equals(componentB, ignoreCase))
				return false;
		}
		// ".." cannot climb above a root.
		return (rootA != .Relative) || (parentsA == parentsB);
	}

	static RootKind TakeRoot(ref StringView path, out StringView drive)
	{
		drive = default;
#if BF_PLATFORM_WINDOWS
		if ((path.Length >= 2) && (path[1] == ':'))
		{
			drive = path.Substring(0, 2);
			path = path.Substring(2);
		}
#endif
		int separators = 0;
		while ((separators < path.Length) && (IsSep(path[separators])))
			separators++;
		path = path.Substring(separators);
		if (separators == 0)
			return .Relative;
		return ((separators == 2) && (drive.IsEmpty)) ? .UNC : .Rooted;
	}

	// Walks backward so a ".." can cancel the component before it without building a list.
	// `parents` ends as the ".." components nothing cancelled.
	static bool TakeLastComponent(ref StringView path, ref int parents, out StringView component)
	{
		while (!path.IsEmpty)
		{
			int start = path.Length;
			while ((start > 0) && (!IsSep(path[start - 1])))
				start--;
			component = path.Substring(start);
			path = path.Substring(0, Math.Max(start - 1, 0));

			if ((component.IsEmpty) || (component == "."))
				continue;
			if (component == "..")
			{
				parents++;
				continue;
			}
			if (parents > 0)
			{
				parents--;
				continue;
			}
			return true;
		}
		component = default;
		return false;
	}

	public static bool WildcareCompare(StringView path, StringView wildcard)
	{
		bool matches = true;
		char8* afterLastWild = null; // The location after the last '*', if we've encountered one
		char8* afterLastPath = null; // The location in the path string, from which we started after last wildcard
		char8 t, w;

		char8* pathPtr = path.Ptr;
		char8* pathEnd = path.Ptr + path.Length;
		char8* wildPtr = wildcard.Ptr;
		char8* wildEnd = wildcard.Ptr + wildcard.Length;

		// Walk the text strings one character at a time.
		while (true)
		{
			// How do you match a unique text string?
			if (pathPtr == pathEnd)
			{
				// Easy: unique up on it!
				if (wildPtr == wildEnd)
				{
					break; // "x" matches "x"
				}
				w = *wildPtr;
				if (w == '*')
				{
					wildPtr++;
					continue;// "x*" matches "x" or "xy"
				}
				else if (afterLastPath != null)
				{
					if (afterLastPath == pathEnd)
					{
						matches = false;
						break;
					}
					pathPtr = afterLastPath++;
					wildPtr = afterLastWild;
					continue;
				}

				matches = false;
				break; // "x" doesn't match "xy"
			}
			else
			{
				t = *pathPtr;
				w = *wildPtr;

				if (!Environment.IsFileSystemCaseSensitive)
				{
					t = t.ToUpper;
					w = w.ToUpper;
				}
	 
				// How do you match a tame text string?
				if (t != w)
				{
					// The tame way: unique up on it!
					if (w == '*')
					{
						afterLastWild = ++wildPtr;
						afterLastPath = pathPtr;
						if (wildPtr == wildEnd)
						{
							break; // "*" matches "x"
						}
						w = *wildPtr;
						continue; // "*y" matches "xy"
					}
					else if (afterLastWild != null)
					{
						if (afterLastWild != wildPtr)
						{
							wildPtr = afterLastWild;
							w = *wildPtr;

							if (!Environment.IsFileSystemCaseSensitive)
								w = w.ToUpper;

							if (t == w)
							{
								wildPtr++;
							}
						}
						pathPtr++;
						continue; // "*sip*" matches "mississippi"
					}
					else
					{
						matches = false;
						break; // "x" doesn't match "y"
					}
				}
			}

			pathPtr++;
			wildPtr++;
		}

		return matches;
	}
}

extension Directory {
	public enum EnumerateFlags { Files = 1, Directories = 2 }

	// `searchStr` is a directory, a `/` and a pattern with `*`.
	public static FileEnumerator Enumerate(StringView searchStr, EnumerateFlags flags) {
		int at = searchStr.Length;
		while (at > 0 && !Path.IsSep(searchStr[at - 1])) { at--; }
		StringView dir = at == 0 ? StringView(".") : at == 1 ? searchStr.Substring(0, 1) : searchStr.Substring(0, at - 1);
		return Directory.Matching(dir, searchStr.Substring(at), (int)flags);
	}
	public static FileEnumerator Enumerate(StringView dirPath, StringView wildcard) { return Directory.Matching(dirPath, wildcard, 3); }
	public static FileEnumerator EnumerateFiles(StringView dirPath, StringView wildcard) { return Directory.Matching(dirPath, wildcard, 1); }
	public static FileEnumerator EnumerateDirectories(StringView dirPath, StringView wildcard) { return Directory.Matching(dirPath, wildcard, 2); }

	static FileEnumerator Matching(StringView dir, StringView wildcard, int want) {
		FileEnumerator e = FileEnumerator(dir, want);
		e.Keep(wildcard);
		return e;
	}
}

extension FileEnumerator {
	// (As upstream's: a name matches letter by letter, whatever the file
	// system; `*` is any letters and `?` any one.)
	static bool Fits(StringView name, StringView pattern) {
		int n = 0;
		int p = 0;
		int star = -1;
		int from = 0;
		while (n < name.Length) {
			if (p < pattern.Length && pattern[p] == '*') { star = p; p++; from = n; }
			else if (p < pattern.Length && (pattern[p] == '?' || pattern[p] == name[n])) { p++; n++; }
			else if (star >= 0) { p = star + 1; from++; n = from; }
			else { return false; }
		}
		while (p < pattern.Length && pattern[p] == '*') { p++; }
		return p == pattern.Length;
	}
	public void Keep(StringView pattern) {
		for (int i = this.mList.mNames.Count - 1; i >= 0; i--) {
			if (!FileEnumerator.Fits(this.mList.mNames[i], pattern)) {
				delete this.mList.mNames[i];
				this.mList.mNames.RemoveAt(i);
				this.mList.mIsDir.RemoveAt(i);
			}
		}
	}
}
