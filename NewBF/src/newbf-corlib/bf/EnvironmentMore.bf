// NewBF corlib — System.Environment's variables (N42), after upstream's
// Environment.bf (Copyright (c) 2019 BeefyTech LLC, MIT). Left out of a program
// that names none of it. A program's command line is what `Main(String[] args)`
// gets, as upstream.
extension Environment {
	[LinkName("newbf_env_get")] static extern int32 GetText(char8* name, int32 len, char8* buf, int32 cap);
	[LinkName("newbf_env_set")] static extern int32 SetText(char8* name, int32 len, char8* value, int32 valueLen);
	[LinkName("newbf_env_entry")] static extern int32 Entry(int32 index, char8* buf, int32 cap);
	[LinkName("newbf_exit")] static extern void End(int32 code);

	// Appends its value; `.Err` where there is none of that name.
	public static Result<void> GetEnvironmentVariable(StringView varName, String outString) {
		int32 n = Environment.GetText(varName.Ptr, (int32)varName.Length, null, 0);
		if (n < 0) { return .Err; }
		int at = outString.Length;
		outString.Append('\0', n);
		Environment.GetText(varName.Ptr, (int32)varName.Length, outString.Ptr + at, n);
		return .Ok;
	}
	public static Result<void> SetEnvironmentVariable(StringView varName, StringView value) {
		if (Environment.SetText(varName.Ptr, (int32)varName.Length, value.Ptr, (int32)value.Length) < 0) { return .Err; }
		return .Ok;
	}
	// All of them; the caller owns the texts.
	public static void GetEnvironmentVariables(Dictionary<String, String> envVars) {
		int32 i = 0;
		while (true) {
			int32 n = Environment.Entry(i, null, 0);
			if (n < 0) { return; }
			String all = scope String();
			all.Append('\0', n);
			Environment.Entry(i, all.Ptr, n);
			int eq = all.IndexOf('=', 1);
			if (eq > 0) {
				String key = new String();
				key.Append(StringView(all.Ptr, eq));
				String value = new String();
				value.Append(StringView(all.Ptr + eq + 1, all.Length - eq - 1));
				if (!envVars.TryAdd(key, value)) { delete key; delete value; }
			}
			i++;
		}
	}
	public static void SetEnvironmentVariable(Dictionary<String, String> envVars, StringView key, StringView value) {
		String k = scope String();
		k.Append(key);
		String old = null;
		if (envVars.TryGetValue(k, out old)) {
			old.Clear();
			old.Append(value);
			return;
		}
		String name = new String();
		name.Append(key);
		String text = new String();
		text.Append(value);
		envVars.Add(name, text);
	}
	// Ends the program at once.
	public static void Exit(int exitCode) { Environment.End((int32)exitCode); }
}
