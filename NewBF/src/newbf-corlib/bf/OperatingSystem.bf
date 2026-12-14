// NewBF corlib: Environment.OSVersion (N44), with what upstream's has off
// Windows: a fixed version 5.0 and the kind of system.
enum PlatformID { Win32S = 0, Win32Windows = 1, Win32NT = 2, WinCE = 3, Unix = 4, Xbox = 5, MacOSX = 6 }

class OperatingSystem {
	public Version Version;
	public PlatformID Platform;
	public String Name = new .() ~ delete _;

	public this() {
		Version.Major = 5;
		Platform = Directory.Exists("/System/Library/CoreServices") ? .MacOSX : .Unix;
	}
	public override void ToString(String outVar) {
		outVar.AppendF("{} (Version {}.{}.{})", Name, Version.Major, Version.Minor, Version.Revision);
	}
}

extension Environment {
	static OperatingSystem sOSVersion ~ delete _;
	public static OperatingSystem OSVersion {
		get {
			if (sOSVersion == null) { sOSVersion = new OperatingSystem(); }
			return sOSVersion;
		}
	}
}
