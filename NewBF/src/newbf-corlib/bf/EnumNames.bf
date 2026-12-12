// NewBF corlib: `Enum.Parse<E>(text)` (N40). The checks write the call as
// `EnumNames.Read<E>(text, "Idle=0;Run=1;", ignoreCase)`, the names and the
// numbers of the enum's cases.
using System;

static class EnumNames {
	static Result<int64> Number(StringView s) {
		int i = s[0] == '-' ? 1 : 0;
		if (i == s.Length) { return .Err; }
		int64 n = 0;
		for (int k = i; k < s.Length; k++) {
			if (!s[k].IsDigit) { return .Err; }
			n = n * 10 + (int64)(s[k] - '0');
		}
		return i == 1 ? -n : n;
	}

	public static Result<T> Read<T>(StringView str, StringView cases, bool ignoreCase = false) {
		if (str.Length == 0) { return .Err; }
		if (str[0].IsDigit || str[0] == '-') {
			if (Number(str) case .Ok(let n)) { return .Ok((T)n); }
		}
		for (let c in StringSplitEnumerator(cases, ';')) {
			let eq = c.IndexOf('=');
			if (eq > 0 && StringView(c.Ptr, eq).Equals(str, ignoreCase)) {
				return .Ok((T)Number(StringView(c.Ptr + eq + 1, c.Length - eq - 1)).Value);
			}
		}
		return .Err;
	}
}
