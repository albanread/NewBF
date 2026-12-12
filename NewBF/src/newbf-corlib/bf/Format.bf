// NewBF corlib — composite formatting (N7): `String.AppendF`, `String.Format`,
// `Console.Write/WriteLine(fmt, …)`. The format grammar is upstream Beef's
// (BeefLibs corlib String.AppendF, MIT, Copyright (c) 2019 BeefyTech LLC):
// `{index[,alignment][:format]}`, `{{` / `}}` for literal braces; a positive
// alignment right-aligns in that width, a negative one left-aligns. Numeric
// formats: `X`/`x` hex, `D` decimal, both with an optional minimum digit
// count (`X8`, `D3`); `F`/`f` fixed-point with a decimal count (default 2).
//
// Upstream takes `params Object[]` and boxes each argument; here the
// compiler wraps each `params FormatArg[]` argument in
// this variant instead (lower.rs `make_format_arg`): numbers, bools and chars
// by value, a String by reference, any other object rendered through its own
// `ToString(String)` into an owned String.
struct FormatArg {
	public int32 mKind;    // 0 signed, 1 unsigned, 2 float, 3 bool, 4 char8, 5 String, 6 none, 7 char8*, 8 char16/char32
	public int32 mBits;
	public int64 mInt;
	public double mFloat;
	public String mStr;
	public bool mOwned;
	public char8* mCStr;
}

class NumberFormat {
	[LinkName("newbf_f64_format")]
	static extern int32 F64Format(double v, int32 prec, char8* buf, int32 cap);
	[LinkName("newbf_f64_parse")]
	static extern int32 F64Parse(char8* p, int32 len, double* outV);
	[LinkName("newbf_f32_parse")]
	static extern int32 F32Parse(char8* p, int32 len, double* outV);

	public static void AppendUInt(String outStr, uint64 v, int minDigits) {
		char8* buf = Internal.Malloc(24);
		int n = 0;
		uint64 x = v;
		while (x != 0 || n == 0) {
			buf[n] = (char8)((int)(x % 10) + 48);
			x = x / 10;
			n = n + 1;
		}
		for (int i = n; i < minDigits; i++) { outStr.Append('0'); }
		while (n > 0) {
			n = n - 1;
			outStr.Append(buf[n]);
		}
		Internal.Free(buf);
	}

	public static void AppendInt(String outStr, int64 v, int minDigits) {
		if (v < 0) {
			outStr.Append('-');
			NumberFormat.AppendUInt(outStr, (uint64)(0 - v), minDigits);
		} else {
			NumberFormat.AppendUInt(outStr, (uint64)v, minDigits);
		}
	}

	public static void AppendHex(String outStr, uint64 v, int minDigits, bool upper) {
		char8* buf = Internal.Malloc(24);
		int n = 0;
		uint64 x = v;
		while (x != 0 || n == 0) {
			int d = (int)(x & 15);
			if (d < 10) {
				buf[n] = (char8)(d + 48);
			} else if (upper) {
				buf[n] = (char8)(d + 55);
			} else {
				buf[n] = (char8)(d + 87);
			}
			x = x >> 4;
			n = n + 1;
		}
		for (int i = n; i < minDigits; i++) { outStr.Append('0'); }
		while (n > 0) {
			n = n - 1;
			outStr.Append(buf[n]);
		}
		Internal.Free(buf);
	}

	// Decimal digits with an optional sign and surrounding spaces into `v`:
	// 0 ok, 1 no digits, 2 a bad character, 3 overflow.
	public static int32 ParseInt(StringView s, bool allowNeg, out int64 v) {
		v = 0;
		int i = 0;
		int n = s.Length;
		while (i < n && (s[i] == ' ' || s[i] == '\t')) { i = i + 1; }
		while (n > i && (s[n - 1] == ' ' || s[n - 1] == '\t' || s[n - 1] == '\r' || s[n - 1] == '\n')) { n = n - 1; }
		bool neg = false;
		if (i < n && (s[i] == '-' || s[i] == '+')) {
			neg = s[i] == '-';
			if (neg && !allowNeg) { return 2; }
			i = i + 1;
		}
		if (i >= n) { return 1; }
		int64 acc = 0;
		while (i < n) {
			char8 c = s[i];
			// `'` between digits is upstream's separator.
			if (c == '\'' && i + 1 < n && s[i + 1] != '\'') { i = i + 1; continue; }
			if (c < '0' || c > '9') { return 2; }
			int64 d = (int64)c - 48;
			if (acc > (9223372036854775807 - d) / 10) { return 3; }
			acc = acc * 10 + d;
			i = i + 1;
		}
		if (neg) { acc = 0 - acc; }
		v = acc;
		return 0;
	}

	// N31: an integer in `s` per `style` (hex with `.AllowHexSpecifier`,
	// an optional `0x`/`0X` after the sign). 0 ok, 1 no value, 2 a bad
	// character, 3 overflow; the magnitude in `v`, the sign in `neg`.
	public static int32 ParseStyled(StringView s, NumberStyles style, bool allowNeg, out uint64 v, out bool neg) {
		v = 0;
		neg = false;
		bool hex = ((int)style & 0x200) != 0;
		int i = 0;
		int n = s.Length;
		while (i < n && (s[i] == ' ' || s[i] == '\t')) { i = i + 1; }
		while (n > i && (s[n - 1] == ' ' || s[n - 1] == '\t' || s[n - 1] == '\r' || s[n - 1] == '\n')) { n = n - 1; }
		if (i < n && (s[i] == '-' || s[i] == '+')) {
			neg = s[i] == '-';
			if (neg && !allowNeg) { return 2; }
			i = i + 1;
		}
		if (hex && i + 1 < n && s[i] == '0' && (s[i + 1] == 'x' || s[i + 1] == 'X')) {
			i = i + 2;
		}
		if (i >= n) { return 1; }
		uint64 acc = 0;
		uint64 radix = hex ? 16 : 10;
		while (i < n) {
			char8 c = s[i];
			if (c == '\'' && i + 1 < n && s[i + 1] != '\'') { i = i + 1; continue; }
			uint64 d = 0;
			if (c >= '0' && c <= '9') { d = (uint64)c - 48; }
			else if (hex && c >= 'a' && c <= 'f') { d = (uint64)c - 87; }
			else if (hex && c >= 'A' && c <= 'F') { d = (uint64)c - 55; }
			else { return 2; }
			if (acc > (0xFFFFFFFFFFFFFFFF - d) / radix) { return 3; }
			acc = acc * radix + d;
			i = i + 1;
		}
		if (allowNeg) {
			if (neg && acc > 0x8000000000000000) { return 3; }
			if (!neg && acc > 0x7FFFFFFFFFFFFFFF) { return 3; }
		}
		v = acc;
		return 0;
	}

	// `prec < 0`: the shortest round-trip text (`-2` for a float32 value);
	// `-3` and `-4` (a float32) are the "R" format. 309 digits and 64 decimals
	// fit (the buffer was 64 bytes, which cut `1e70:F2` short).
	public static void AppendFloat(String outStr, double v, int32 prec) {
		int32 cap = 400;
		if (prec > 64) { cap = cap + prec; }
		char8* buf = Internal.Malloc((int)cap);
		int32 n = NumberFormat.F64Format(v, prec, buf, cap);
		for (int32 i = 0; i < n; i++) { outStr.Append(buf[i]); }
		Internal.Free(buf);
	}

	public static bool ParseFloat(char8* p, int len, int32 bits, out double v) {
		double* r = Internal.Malloc(8);
		bool ok = false;
		if (bits == 32) {
			ok = NumberFormat.F32Parse(p, (int32)len, r) != 0;
		} else {
			ok = NumberFormat.F64Parse(p, (int32)len, r) != 0;
		}
		v = 0;
		if (ok) { v = r[0]; }
		Internal.Free(r);
		return ok;
	}

	// The digit count after a format letter (`X8` → 8), or `dflt`.
	static int SpecDigits(String spec, int dflt) {
		if (spec.Length() < 2) { return dflt; }
		int n = 0;
		for (int i = 1; i < spec.Length(); i++) {
			char8 c = spec[i];
			if (c < '0' || c > '9') { return dflt; }
			n = n * 10 + (int)c - 48;
		}
		return n;
	}

	// The fixed-point decimal count of a `F`/`f` spec, or -1 (shortest).
	static int32 FloatPrec(String spec) {
		if (spec.Length() > 0 && (spec[0] == 'F' || spec[0] == 'f')) {
			return (int32)NumberFormat.SpecDigits(spec, 2);
		}
		return -1;
	}

	public static void FormatInt(String outStr, int64 v, bool unsigned, int32 bits, String spec) {
		char8 c = 'D';
		if (spec.Length() > 0) { c = spec[0]; }
		if (c == 'X' || c == 'x') {
			uint64 u = (uint64)v;
			if (bits < 64) { u = u & (((uint64)1 << (uint64)bits) - 1); }
			NumberFormat.AppendHex(outStr, u, NumberFormat.SpecDigits(spec, 0), c == 'X');
		} else if (c == 'F' || c == 'f') {
			if (unsigned) {
				NumberFormat.AppendFloat(outStr, (double)(uint64)v, NumberFormat.FloatPrec(spec));
			} else {
				NumberFormat.AppendFloat(outStr, (double)v, NumberFormat.FloatPrec(spec));
			}
		} else if (unsigned) {
			NumberFormat.AppendUInt(outStr, (uint64)v, NumberFormat.SpecDigits(spec, 0));
		} else {
			NumberFormat.AppendInt(outStr, v, NumberFormat.SpecDigits(spec, 0));
		}
	}

	public static void FormatFloat(String outStr, double v, int32 bits, String spec) {
		int32 prec = NumberFormat.FloatPrec(spec);
		if (prec < 0 && bits == 32) { prec = -2; }
		if (spec.Length() > 0 && spec[0] == 'R') {
			prec = -3;
			if (bits == 32) { prec = -4; }
		}
		NumberFormat.AppendFloat(outStr, v, prec);
	}

	/// N25: one `$"…{x}…"` hole of a type `String.Append` has no overload for
	/// (a float, a struct, an object): formatted as `{}` would.
	public static void AppendArg(String outStr, FormatArg a) {
		String spec = scope String();
		NumberFormat.FormatArgTo(outStr, a, spec);
		if (a.mOwned) { delete a.mStr; }
	}

	/// N34: one hole with a format, `{x:X4}` or `{x,-8:F2}`: `align` is the
	/// width, negative to pad on the right.
	public static void AppendArgFormat(String outStr, FormatArg a, char8* format, int align) {
		String spec = scope String();
		spec.Append(format);
		String item = scope String();
		NumberFormat.FormatArgTo(item, a, spec);
		if (a.mOwned) { delete a.mStr; }
		for (int p = item.Length(); p < align; p++) { outStr.Append(' '); }
		outStr.Append(item);
		for (int p = item.Length(); p < -align; p++) { outStr.Append(' '); }
	}

	public static void FormatArgTo(String outStr, FormatArg a, String spec) {
		if (a.mKind == 0) {
			NumberFormat.FormatInt(outStr, a.mInt, false, a.mBits, spec);
		} else if (a.mKind == 1) {
			NumberFormat.FormatInt(outStr, a.mInt, true, a.mBits, spec);
		} else if (a.mKind == 2) {
			NumberFormat.FormatFloat(outStr, a.mFloat, a.mBits, spec);
		} else if (a.mKind == 3) {
			outStr.Append(a.mInt != 0);
		} else if (a.mKind == 4) {
			outStr.Append((char8)a.mInt);
		} else if (a.mKind == 5) {
			if (a.mStr == null) {
				outStr.Append("null");
			} else {
				outStr.Append(a.mStr);
			}
		} else if (a.mKind == 7) {
			if (a.mCStr == null) { outStr.Append("null"); } else { outStr.Append(a.mCStr); }
		} else if (a.mKind == 8) {
			NumberFormat.AppendChar32(outStr, (uint32)a.mInt);
		}
	}

	/// N37: a `char16` or `char32`, as UTF-8.
	public static void AppendChar32(String outStr, uint32 c) {
		if (c < 0x80) {
			outStr.Append((char8)c);
		} else if (c < 0x800) {
			outStr.Append((char8)(0xC0 | (c >> 6)));
			outStr.Append((char8)(0x80 | (c & 0x3F)));
		} else if (c < 0x10000) {
			outStr.Append((char8)(0xE0 | (c >> 12)));
			outStr.Append((char8)(0x80 | ((c >> 6) & 0x3F)));
			outStr.Append((char8)(0x80 | (c & 0x3F)));
		} else {
			outStr.Append((char8)(0xF0 | (c >> 18)));
			outStr.Append((char8)(0x80 | ((c >> 12) & 0x3F)));
			outStr.Append((char8)(0x80 | ((c >> 6) & 0x3F)));
			outStr.Append((char8)(0x80 | (c & 0x3F)));
		}
	}

	/// N35: `AppendF(fmt, params args)` with the caller's own `Span<Object>` or
	/// `Object[]`. An `Object` here does not know its type, so only an empty
	/// one can be formatted.
	public static void CheckObjectArgs(int n) {
		if (n != 0) { Runtime.FatalError("formatting a span of Object is not supported"); }
	}

	// Upstream's AppendF grammar over `args`; frees the owned renderings.
	public static void AppendFormat(String outStr, String fmt, FormatArg[] args) {
		int i = 0;
		int n = fmt.Length();
		String spec = scope String();
		String item = scope String();
		// N25: `{}` (no index) takes the next argument, as upstream's
		// `autoArgIdx`; an explicit `{n}` does not move it.
		int autoIdx = 0;
		while (i < n) {
			char8 c = fmt[i];
			if (c == '{' && i + 1 < n && fmt[i + 1] == '{') {
				outStr.Append('{');
				i = i + 2;
			} else if (c == '}' && i + 1 < n && fmt[i + 1] == '}') {
				outStr.Append('}');
				i = i + 2;
			} else if (c == '{') {
				i = i + 1;
				int idx = 0;
				if (i < n && fmt[i] >= '0' && fmt[i] <= '9') {
					while (i < n && fmt[i] >= '0' && fmt[i] <= '9') {
						idx = idx * 10 + (int)fmt[i] - 48;
						i = i + 1;
					}
				} else {
					idx = autoIdx;
					autoIdx = autoIdx + 1;
				}
				int align = 0;
				bool left = false;
				if (i < n && fmt[i] == ',') {
					i = i + 1;
					while (i < n && fmt[i] == ' ') { i = i + 1; }
					if (i < n && fmt[i] == '-') { left = true; i = i + 1; }
					while (i < n && fmt[i] >= '0' && fmt[i] <= '9') {
						align = align * 10 + (int)fmt[i] - 48;
						i = i + 1;
					}
				}
				spec.Clear();
				if (i < n && fmt[i] == ':') {
					i = i + 1;
					while (i < n && fmt[i] != '}') {
						spec.Append(fmt[i]);
						i = i + 1;
					}
				}
				i = i + 1;   // the closing '}'
				item.Clear();
				if (idx < args.Count) {
					NumberFormat.FormatArgTo(item, args[idx], spec);
				}
				if (!left) {
					for (int p = item.Length(); p < align; p++) { outStr.Append(' '); }
				}
				outStr.Append(item);
				if (left) {
					for (int p = item.Length(); p < align; p++) { outStr.Append(' '); }
				}
			} else {
				outStr.Append(c);
				i = i + 1;
			}
		}
		for (int k = 0; k < args.Count; k++) {
			if (args[k].mOwned) { delete args[k].mStr; }
		}
	}
}
