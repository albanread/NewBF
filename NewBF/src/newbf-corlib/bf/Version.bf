// NewBF corlib: System.Version (N43), ported from upstream Beef (BeefLibs, MIT,
// Copyright (c) 2019 BeefyTech LLC), and System.BitConverter by its names.
struct Version {
	public uint32 Major;
	public uint32 Minor;
	public uint32 Build = 0;
	public uint32 Revision = 0;

	public this(uint32 major, uint32 minor) { Major = major; Minor = minor; }
	public this(uint32 major, uint32 minor, uint32 build) { Major = major; Minor = minor; Build = build; }
	public this(uint32 major, uint32 minor, uint32 build, uint32 revision) {
		Major = major;
		Minor = minor;
		Build = build;
		Revision = revision;
	}

	public static int operator <=>(Version a, Version b) {
		if (a.Major != b.Major) { return a.Major > b.Major ? 1 : -1; }
		if (a.Minor != b.Minor) { return a.Minor > b.Minor ? 1 : -1; }
		if (a.Build != b.Build) { return a.Build > b.Build ? 1 : -1; }
		if (a.Revision != b.Revision) { return a.Revision > b.Revision ? 1 : -1; }
		return 0;
	}

	public bool Check(uint32 major) { return Major == major; }
	public bool Check(uint32 major, uint32 minor) { return Major > major || Major == major && Minor >= minor; }
	public bool Check(uint32 major, uint32 minor, uint32 build) {
		return Major > major || Major == major && (Minor > minor || Minor == minor && Build >= build);
	}
	public bool Check(uint32 major, uint32 minor, uint32 build, uint32 revision) {
		return Major > major || Major == major && (Minor > minor || Minor == minor && (Build > build || Build == build && Revision >= revision));
	}

	/// Two to four numbers with dots between them.
	public static Result<Version> Parse(StringView version) {
		uint32[4] n = default;
		int at = 0;
		int digits = 0;
		for (int i = 0; i < version.mLength; i++) {
			char8 c = version.mPtr[i];
			if (c == '.') {
				if (digits == 0 || at == 3) { return .Err; }
				at++;
				digits = 0;
			} else if (c >= '0' && c <= '9' && digits < 9) {
				n[at] = n[at] * 10 + (uint32)(c - '0');
				digits++;
			} else {
				return .Err;
			}
		}
		if (digits == 0 || at == 0) { return .Err; }
		return .Ok(Version(n[0], n[1], n[2], n[3]));
	}
}
