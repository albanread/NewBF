// NewBF corlib: the escapes of a text (N43), by upstream Beef's String.Escape
// and Unescape (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC). A program that
// names none of these is compiled without this file.
extension String {
	public static void Escape(char8* ptr, int length, String outString) {
		StringView digits = "0123456789ABCDEF";
		for (int i = 0; i < length; i++) {
			char8 c = ptr[i];
			switch (c) {
			case '\'': outString.Append("\\'");
			case '"': outString.Append("\\\"");
			case '\\': outString.Append("\\\\");
			case '\0': outString.Append("\\0");
			case '\a': outString.Append("\\a");
			case '\b': outString.Append("\\b");
			case '\f': outString.Append("\\f");
			case '\n': outString.Append("\\n");
			case '\r': outString.Append("\\r");
			case '\t': outString.Append("\\t");
			case '\v': outString.Append("\\v");
			default:
				if (c < ' ') {
					outString.Append("\\x");
					outString.Append(digits[((int)c >> 4) & 15]);
					outString.Append(digits[(int)c & 15]);
				} else {
					outString.Append(c);
				}
			}
		}
	}
	public void Escape(String outString) { Escape(this.mPtr, this.mLength, outString); }

	public static Result<void> Unescape(char8* ptr, int length, String outString) {
		int i = 0;
		while (i < length) {
			char8 c = ptr[i];
			i++;
			if (c != '\\') { outString.Append(c); continue; }
			if (i == length) { return .Err; }
			char8 e = ptr[i];
			i++;
			switch (e) {
			case '\'', '"', '\\': outString.Append(e);
			case '0': outString.Append('\0');
			case 'a': outString.Append('\a');
			case 'b': outString.Append('\b');
			case 'f': outString.Append('\f');
			case 'n': outString.Append('\n');
			case 'r': outString.Append('\r');
			case 't': outString.Append('\t');
			case 'v': outString.Append('\v');
			case 'x':
				int num = 0;
				for (int k = 0; k < 2; k++) {
					if (i == length) { return .Err; }
					char8 h = ptr[i];
					i++;
					if (h >= '0' && h <= '9') { num = num * 16 + (h - '0'); }
					else if (h >= 'A' && h <= 'F') { num = num * 16 + (h - 'A') + 10; }
					else if (h >= 'a' && h <= 'f') { num = num * 16 + (h - 'a') + 10; }
					else { return .Err; }
				}
				outString.Append((char8)num);
			default: return .Err;
			}
		}
		return .Ok;
	}
	public Result<void> Unescape(String outString) { return Unescape(this.mPtr, this.mLength, outString); }
}

extension StringView {
	public void Escape(String outString) { String.Escape(this.mPtr, this.mLength, outString); }
	public Result<void> Unescape(String outString) { return String.Unescape(this.mPtr, this.mLength, outString); }
}
